//! M0 验收测试：真实 SQLite 文件 + FakeClock，覆盖迁移 / 事务 / SRS / 统计 / 备份。

use std::{path::PathBuf, sync::Arc};

use chrono::{TimeZone, Utc};
use mistaka_core::{
    model::{
        ErrorKind, Grade, KnowledgePointInput, MistakeFilter, MistakeInput, Phase, StatsRange,
        Subject,
    },
    ports::{FakeClock, SystemClock},
    AppCore,
};
use mistaka_infra_sqlite::{db, FsAttachmentStore, SqliteRepo};
use uuid::Uuid;

struct Sandbox {
    dir: PathBuf,
}
impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("mistaka-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }
    fn db(&self) -> PathBuf {
        self.dir.join("mistaka.db")
    }
    fn core_with_fixed_time(&self, fixed: chrono::DateTime<Utc>) -> AppCore {
        let repo = Arc::new(SqliteRepo::open(&self.db()).unwrap());
        let store = Arc::new(FsAttachmentStore::new(&self.dir).unwrap());
        let accounts = repo.clone();
        let ocr_runs = repo.clone();
        AppCore::new(
            repo,
            accounts,
            store,
            Arc::new(FakeClock { fixed }),
            ocr_runs,
        )
    }
    fn core(&self) -> AppCore {
        let repo = Arc::new(SqliteRepo::open(&self.db()).unwrap());
        let accounts = repo.clone();
        let store = Arc::new(FsAttachmentStore::new(&self.dir).unwrap());
        let ocr_runs = repo.clone();
        AppCore::new(repo, accounts, store, Arc::new(SystemClock), ocr_runs)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn input() -> MistakeInput {
    MistakeInput {
        subject: Subject::Math,
        title: "解方程".into(),
        stem: "求 x: 2x + 1 = 5".into(),
        my_answer: "x=3".into(),
        correct_answer: "x=2".into(),
        analysis: "移项错误".into(),
        error_kind: ErrorKind::Calculation,
        difficulty: 3,
        tags: vec!["一元一次方程".into(), "代数".into(), "一元一次方程".into()],
        knowledge_point_ids: vec![],
    }
}

#[test]
fn migration_is_idempotent() {
    let sb = Sandbox::new();
    for _ in 0..3 {
        let conn = db::open_connection(&sb.db()).unwrap();
        db::migrate(&conn).unwrap();
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            6
        );
    }
}

#[test]
fn full_loop_create_due_review_stats_export() {
    let sb = Sandbox::new();
    let t0 = Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap();
    let core = sb.core_with_fixed_time(t0);

    let m = core.create(input(), vec![]).unwrap();
    assert_eq!(m.tags.len(), 2, "标签应去重");
    assert_eq!(core.review_state(m.id).unwrap().phase, Phase::New);
    assert_eq!(core.list_due().unwrap().len(), 1, "新题应立即进入待复习");

    let images = vec![mistaka_core::model::PendingImage {
        mime: "image/png".into(),
        bytes: vec![1, 2, 3, 4],
    }];
    let m = core.add_images(m.id, images).unwrap();
    assert_eq!(m.attachments.len(), 1);
    let bytes = core.read_attachment(&m.attachments[0].rel_path).unwrap();
    assert_eq!(bytes, vec![1, 2, 3, 4]);

    let state = core.submit_review(m.id, Grade::Good, 1500).unwrap();
    assert_eq!(state.interval_days, 1);
    assert_eq!(state.due_at, t0 + chrono::Duration::days(1));
    assert!(core.list_due().unwrap().is_empty(), "复习后今日队列应清空");
    assert_eq!(
        core.review_state(m.id).unwrap().due_at,
        state.due_at,
        "状态应已落库"
    );

    let stats = core
        .stats(StatsRange {
            from: t0 - chrono::Duration::days(1),
            to: t0 + chrono::Duration::days(1),
        })
        .unwrap();
    assert_eq!(stats.total, 1);
    assert_eq!(stats.due_today, 0);
    assert_eq!(stats.by_subject[0].label, "数学");
    assert_eq!(stats.weak_tags_top10[0].rate, 0.0);
    assert_eq!(stats.mastery_series[0].rate, 100.0);

    assert!(core.export_json().unwrap().contains("一元一次方程"));
    assert!(core.export_csv().unwrap().contains("数学"));

    let removed = core.remove_attachment(m.id, m.attachments[0].id).unwrap();
    assert_eq!(removed.attachments.len(), 0);
    assert!(!std::fs::read(sb.dir.join("blobs").join(m.attachments[0].rel_path.clone())).is_ok());
}

#[test]
fn star_filter_and_cascade_delete() {
    let sb = Sandbox::new();
    let core = sb.core();
    let a = core.create(input(), vec![]).unwrap();
    let b = core.create(input(), vec![]).unwrap();
    core.set_starred(a.id, true).unwrap();
    assert_eq!(
        core.list(&MistakeFilter {
            starred_only: true,
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        core.list(&MistakeFilter {
            tag: Some("代数".into()),
            ..Default::default()
        })
        .unwrap()
        .len(),
        2
    );
    assert_eq!(
        core.list(&MistakeFilter {
            keyword: Some("移项".into()),
            ..Default::default()
        })
        .unwrap()
        .len(),
        2
    );

    core.delete(a.id).unwrap();
    assert!(matches!(
        core.get(a.id),
        Err(mistaka_core::AppError::NotFound)
    ));
    assert!(core.get(b.id).is_ok(), "删除 A 不应级联影响 B");

    let conn = db::open_connection(&sb.db()).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM review_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1, "级联删除 review_state");
}

#[test]
fn attachment_read_rejects_path_traversal() {
    use mistaka_core::ports::AttachmentStore;

    let sb = Sandbox::new();
    let store = FsAttachmentStore::new(&sb.dir).unwrap();
    // 正常相对路径可用。
    let a = store.save("image/png", b"abc").unwrap();
    assert_eq!(store.read(&a.rel_path).unwrap(), b"abc");

    // 文件名中带连续点是合法的，不应被误杀（旧实现用 contains("..") 会拒绝）。
    let dotted = store.save("image/png", b"dotted").unwrap();
    assert!(store.read(&dotted.rel_path).is_ok());

    // 越界路径必须全部拒绝：旧实现只查 / 与 ..，Windows 盘符路径会穿出去。
    for bad in [
        "/etc/passwd",
        r"..\secret.txt",
        "a/b.png",
        "C:/Windows/win.ini",
        "C:secret.txt",
        r"\\server\share\x",
        "",
        ".",
        "..",
    ] {
        assert!(store.read(bad).is_err(), "路径穿越未被拒绝: {bad}");
        assert!(store.remove(bad).is_err(), "删除越界路径未被拒绝: {bad}");
    }
}

#[test]
fn backup_creates_readable_copy() {
    let sb = Sandbox::new();
    let core = sb.core();
    core.create(input(), vec![]).unwrap();
    let target = sb.dir.join("backup.db");
    let repo = SqliteRepo::open(&sb.db()).unwrap();
    repo.backup_to(&target).unwrap();
    let conn = db::open_connection(&target).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM mistakes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    assert!(repo.backup_to(&target).is_err(), "拒绝覆盖已有备份");
}

#[test]
fn accounts_and_terms_isolate_data() {
    use mistaka_core::{model::TermInput, ports::AccountRepo};

    let sb = Sandbox::new();
    let core = sb.core();

    // 默认账号与默认学期由迁移建立，历史数据都能看到。
    let ctx = core.current_context().unwrap();
    assert_eq!(ctx.account.display_name, "我的错题本");
    assert_eq!(ctx.terms.len(), 1);
    core.create(input(), vec![]).unwrap();
    assert_eq!(core.briefs(&Default::default()).unwrap().len(), 1);

    // 新账号自动带一个默认学期；切换后看不到原账号的数据。
    let alice = core.create_account("Alice".into()).unwrap();
    let alice_terms = {
        let repo = SqliteRepo::open(&sb.db()).unwrap();
        repo.list_terms(alice.id).unwrap()
    };
    assert_eq!(alice_terms.len(), 1);
    core.switch_context(alice.id, alice_terms[0].id).unwrap();
    assert_eq!(
        core.briefs(&Default::default()).unwrap().len(),
        0,
        "账号之间必须隔离"
    );
    assert_eq!(
        core.current_context().unwrap().account.display_name,
        "Alice"
    );

    // 新账号内建题，再切回默认账号：各自只看到自己的题。
    core.create(input(), vec![]).unwrap();
    assert_eq!(core.briefs(&Default::default()).unwrap().len(), 1);
    core.switch_context(ctx.account.id, ctx.term.id).unwrap();
    assert_eq!(
        core.briefs(&Default::default()).unwrap().len(),
        1,
        "原账号数据保持独立"
    );

    // 学期 CRUD：新学期是新的数据空间。
    let term = core
        .create_term(TermInput {
            name: "2027 春季学期".into(),
            start_date: "2027-02-01".into(),
            end_date: "2027-06-30".into(),
        })
        .unwrap();
    let renamed = core
        .update_term(
            term.id,
            TermInput {
                name: "2027 春季".into(),
                start_date: "2027-02-01".into(),
                end_date: "2027-06-30".into(),
            },
        )
        .unwrap();
    assert_eq!(renamed.name, "2027 春季");
    core.switch_context(ctx.account.id, term.id).unwrap();
    assert_eq!(core.briefs(&Default::default()).unwrap().len(), 0);
    assert!(core.delete_term(term.id).is_err(), "不能删除当前学期");

    // 非法输入被 core 拒绝。
    assert!(core
        .create_term(TermInput {
            name: "".into(),
            start_date: "2027-02-01".into(),
            end_date: "2027-06-30".into(),
        })
        .is_err());
}

#[test]
fn ocr_runs_append_is_additive_and_cascades() {
    use mistaka_core::{
        model::PendingImage,
        ocr::{OcrEngineKind, OcrPayload, OcrRun},
    };

    let sb = Sandbox::new();
    let core = sb.core();
    let m = core.create(input(), vec![]).unwrap();
    let with_image = core
        .add_images(
            m.id,
            vec![PendingImage {
                mime: "image/jpeg".into(),
                bytes: vec![1, 2, 3],
            }],
        )
        .unwrap();
    let attachment_id = with_image.attachments[0].id;

    let payload = OcrPayload {
        attachment_id,
        engine: OcrEngineKind::Mock,
        lang: "chi_sim+eng".into(),
        raw_text: "1. 求 x: 2x+1=5".into(),
        blocks: vec![],
        confidence: 0.91,
        captured_at: Utc.with_ymd_and_hms(2026, 11, 28, 0, 0, 0).unwrap(),
    };
    let payload_json = serde_json::to_string(&payload).unwrap();
    let draft_json = core.parse_ocr_draft(&payload_json).unwrap();
    for id in [Uuid::new_v4(), Uuid::new_v4()] {
        let run = OcrRun {
            id,
            attachment_id,
            engine: OcrEngineKind::Mock,
            lang: "chi_sim+eng".into(),
            raw_text: payload.raw_text.clone(),
            blocks: vec![],
            confidence: 0.91,
            draft_json: Some(draft_json.clone()),
            created_at: Utc.with_ymd_and_hms(2026, 11, 28, 0, 0, 0).unwrap(),
        };
        core.append_ocr_run(&serde_json::to_string(&run).unwrap())
            .unwrap();
    }
    assert_eq!(
        core.ocr_runs_for_attachment(attachment_id).unwrap().len(),
        2
    );
    let exported: serde_json::Value = serde_json::from_str(&core.export_json().unwrap()).unwrap();
    assert_eq!(exported["ocr_runs"].as_array().unwrap().len(), 2);

    core.delete(m.id).unwrap();
    assert!(core
        .ocr_runs_for_attachment(attachment_id)
        .unwrap()
        .is_empty());
}

#[test]
fn knowledge_point_tree_migrates_tags_and_filters() {
    let sb = Sandbox::new();
    let core = sb.core();
    let created = core.create(input(), vec![]).unwrap();

    // 旧 tag 自动迁移为根知识点，并关联原错题。
    let roots = core.list_knowledge_points().unwrap();
    assert_eq!(roots.len(), 2);
    let algebra = roots.iter().find(|p| p.name == "代数").unwrap();
    assert_eq!(algebra.parent_id, None);
    let child = core
        .create_knowledge_point(KnowledgePointInput {
            name: "一元一次方程".into(),
            parent_id: Some(algebra.id),
            sort_order: 1,
        })
        .unwrap();
    assert_eq!(child.parent_id, Some(algebra.id));

    // 循环父节点应被拒绝。
    assert!(core
        .update_knowledge_point(
            algebra.id,
            KnowledgePointInput {
                name: "代数".into(),
                parent_id: Some(child.id),
                sort_order: 0,
            },
        )
        .is_err());

    core.set_mistake_knowledge_points(created.id, vec![child.id])
        .unwrap();
    let loaded = core.get(created.id).unwrap();
    assert_eq!(loaded.knowledge_point_ids, vec![child.id]);
    assert_eq!(
        core.list(&MistakeFilter {
            knowledge_point_id: Some(child.id),
            ..Default::default()
        })
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        core.list(&MistakeFilter {
            knowledge_point_id: Some(algebra.id),
            ..Default::default()
        })
        .unwrap()
        .len(),
        0
    );

    let stats = core.knowledge_point_stats().unwrap();
    assert_eq!(stats.len(), 3);
    assert_eq!(
        stats.iter().find(|s| s.point.id == child.id).unwrap().count,
        1
    );
    assert_eq!(
        stats
            .iter()
            .find(|s| s.point.id == algebra.id)
            .unwrap()
            .count,
        0
    );

    core.delete_knowledge_point(child.id).unwrap();
    assert_eq!(core.list_knowledge_points().unwrap().len(), 2);
    assert!(core.get(created.id).unwrap().knowledge_point_ids.is_empty());
}

#[test]
fn migration_survives_column_version_mismatch() {
    let sb = Sandbox::new();
    let _ = sb.core(); // 先建立完整 v5 库

    let conn = rusqlite::Connection::open(sb.db()).unwrap();
    conn.execute_batch(
        "DROP TABLE IF EXISTS mistake_knowledge_points;
         DROP TABLE IF EXISTS knowledge_points;
         PRAGMA user_version = 3;",
    )
    .unwrap();
    // 模拟 user_version=3 但 grade_source 已存在的异常旧库。
    let has_col: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('review_logs') WHERE name='grade_source'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(has_col, 1);
    db::migrate(&conn).unwrap();
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        6
    );
    let has_kp: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='knowledge_points'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(has_kp, 1);
}

#[test]
fn import_preview_and_dedupe_policies() {
    let sb = Sandbox::new();
    let core = sb.core();
    let created = core.create(input(), vec![]).unwrap();

    let snapshot = core.export_json().unwrap();
    let doc: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(doc["schema_version"], 1);
    assert!(doc["knowledge_points"].as_array().unwrap().len() >= 2);

    let preview: serde_json::Value =
        serde_json::from_str(&core.import_preview(&snapshot, "json").unwrap()).unwrap();
    assert_eq!(preview["total"], 1);
    assert_eq!(preview["exact_count"], 1);
    assert_eq!(preview["new_count"], 0);

    let skipped: serde_json::Value =
        serde_json::from_str(&core.apply_import(&snapshot, "json", "skip").unwrap()).unwrap();
    assert_eq!(skipped["skipped"], 1);
    assert_eq!(skipped["inserted"], 0);

    let mut changed: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    changed["mistakes"][0]["analysis"] = serde_json::json!("导入补充解析");
    changed["mistakes"][0]["tags"] = serde_json::json!(["代数", "新知识点"]);
    let merged: serde_json::Value = serde_json::from_str(
        &core
            .apply_import(&changed.to_string(), "json", "merge")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(merged["updated"], 1);
    let loaded = core.get(created.id).unwrap();
    assert_eq!(loaded.analysis, "移项错误"); // merge 只补空字段，不覆盖已有内容
    assert!(loaded.tags.contains(&"新知识点".to_string()));
    assert!(loaded.tags.contains(&"一元一次方程".to_string()));

    let replaced: serde_json::Value = serde_json::from_str(
        &core
            .apply_import(&changed.to_string(), "json", "replace")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(replaced["updated"], 1);
    assert_eq!(core.get(created.id).unwrap().analysis, "导入补充解析");

    let csv = "\u{feff}subject,title,stem,my_answer,correct_answer,analysis,error_kind,difficulty,tags\n数学,\"=新题\",\"x^2=9\",,,\"\",计算错误,4,方程|代数\n";
    let added: serde_json::Value =
        serde_json::from_str(&core.apply_import(csv, "csv", "skip").unwrap()).unwrap();
    assert_eq!(added["inserted"], 1);
    assert_eq!(core.list(&MistakeFilter::default()).unwrap().len(), 2);
}

struct StepClock(std::sync::Mutex<chrono::DateTime<Utc>>);
impl mistaka_core::ports::Clock for StepClock {
    fn now(&self) -> chrono::DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

#[test]
fn fsrs_shadow_persists_without_changing_default_schedule() {
    let sb = Sandbox::new();
    let start = Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap();
    let clock = std::sync::Arc::new(StepClock(std::sync::Mutex::new(start)));
    let repo = std::sync::Arc::new(SqliteRepo::open(&sb.db()).unwrap());
    let accounts = repo.clone();
    let store = std::sync::Arc::new(FsAttachmentStore::new(&sb.dir).unwrap());
    let ocr_runs = repo.clone();
    let core = AppCore::new(repo, accounts, store, clock.clone(), ocr_runs);

    let created = core.create(input(), vec![]).unwrap();
    let first = core.submit_review(created.id, Grade::Good, 1000).unwrap();
    assert_eq!(first.interval_days, 1); // 默认仍是 SM-2: 1 天
    assert_eq!(first.due_at, start + chrono::Duration::days(1));
    assert!(first.fsrs_stability > 0.0);
    assert!(first.fsrs_interval_days >= 1);

    *clock.0.lock().unwrap() = start + chrono::Duration::days(1);
    let second = core.submit_review(created.id, Grade::Good, 1000).unwrap();
    assert_eq!(second.interval_days, 3); // SM-2 阶梯未被影子模型改写
    assert_eq!(second.fsrs_repetitions, 2);
    assert!(second.fsrs_retrievability > 0.0);

    *clock.0.lock().unwrap() = start + chrono::Duration::days(4);
    core.submit_review(created.id, Grade::Again, 1000).unwrap();
    let compare = core.shadow_compare().unwrap();
    assert_eq!(compare.reviews, 3);
    assert_eq!(compare.calibrated_reviews, 2);
    assert!(compare.fsrs_brier >= 0.0 && compare.fsrs_brier <= 1.0);
    assert!(compare.recommendation.contains("SM-2"));
}
