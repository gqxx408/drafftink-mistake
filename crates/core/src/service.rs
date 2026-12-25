//! 应用用例层：所有业务规则都落在这里，桥接层只做转换。

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::{
    error::{AppError, Result},
    export, fsrs,
    model::{
        Account, AccountContext, Attachment, Grade, KnowledgePoint, KnowledgePointInput,
        KnowledgePointStat, Mistake, MistakeFilter, MistakeInput, PendingImage, PersonalReport,
        ReviewLog, ReviewState, ShadowCompare, StatsDto, StatsRange, Term, TermInput,
    },
    ocr::{self, OcrRun},
    ports::{AccountRepo, AttachmentStore, Clock, MistakeRepo, OcrRunRepo},
    srs, stats,
};

use crate::import::{parse_csv, parse_json_snapshot};

pub struct AppCore {
    repo: Arc<dyn MistakeRepo>,
    accounts: Arc<dyn AccountRepo>,
    store: Arc<dyn AttachmentStore>,
    clock: Arc<dyn Clock>,
    ocr_runs: Arc<dyn OcrRunRepo>,
}

fn parse_import(content: &str, format: &str) -> Result<Vec<crate::model::MistakeInput>> {
    match format {
        "json" => parse_json_snapshot(content),
        "csv" => parse_csv(content),
        other => Err(AppError::Validation(format!("不支持的导入格式: {other}"))),
    }
}

fn merge_unique<T: Clone + PartialEq>(a: &[T], b: &[T]) -> Vec<T> {
    let mut out = a.to_vec();
    for x in b {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

impl AppCore {
    pub fn new(
        repo: Arc<dyn MistakeRepo>,
        accounts: Arc<dyn AccountRepo>,
        store: Arc<dyn AttachmentStore>,
        clock: Arc<dyn Clock>,
        ocr_runs: Arc<dyn OcrRunRepo>,
    ) -> Self {
        Self {
            repo,
            accounts,
            store,
            clock,
            ocr_runs,
        }
    }

    // ---- 账号与学期 ----

    pub fn current_context(&self) -> Result<AccountContext> {
        let (account_id, term_id) = self.accounts.active_ids()?;
        let accounts = self.accounts.list_accounts()?;
        let account = accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or(AppError::NotFound)?;
        let terms = self.accounts.list_terms(account_id)?;
        let term = terms
            .iter()
            .find(|t| t.id == term_id)
            .cloned()
            .ok_or(AppError::NotFound)?;
        Ok(AccountContext {
            account,
            term,
            terms,
            accounts,
        })
    }

    pub fn create_account(&self, display_name: String) -> Result<Account> {
        let name = display_name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::Validation("账号名称不能为空".into()));
        }
        self.accounts.create_account(&name, self.clock.now())
    }

    pub fn rename_account(&self, id: Uuid, display_name: String) -> Result<()> {
        let name = display_name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::Validation("账号名称不能为空".into()));
        }
        self.accounts.rename_account(id, &name)
    }

    pub fn delete_account(&self, id: Uuid) -> Result<()> {
        let (active, _) = self.accounts.active_ids()?;
        if active == id {
            return Err(AppError::Validation("不能删除当前正在使用的账号".into()));
        }
        for rel in self.accounts.delete_account(id)? {
            if let Err(e) = self.store.remove(&rel) {
                tracing::warn!(rel_path = %rel, error = %e, "删除账号附件失败");
            }
        }
        Ok(())
    }

    /// 指定账号的学期列表，供跨账号切换时选择目标学期。
    pub fn terms_of(&self, account_id: Uuid) -> Result<Vec<Term>> {
        self.accounts.list_terms(account_id)
    }

    pub fn create_term(&self, input: TermInput) -> Result<Term> {
        let (account_id, _) = self.accounts.active_ids()?;
        self.accounts
            .create_term(account_id, &input.validate()?, self.clock.now())
    }

    pub fn update_term(&self, id: Uuid, input: TermInput) -> Result<Term> {
        let input = input.validate()?;
        let (account_id, _) = self.accounts.active_ids()?;
        let mut term = self
            .accounts
            .list_terms(account_id)?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or(AppError::NotFound)?;
        term.name = input.name;
        term.start_date = input.start_date;
        term.end_date = input.end_date;
        self.accounts.update_term(&term)?;
        Ok(term)
    }

    /// 切换账号 / 学期；同时切换 repo 作用域，后续查询都落在新数据空间。
    pub fn switch_context(&self, account_id: Uuid, term_id: Uuid) -> Result<AccountContext> {
        let term = self
            .accounts
            .list_terms(account_id)?
            .into_iter()
            .find(|t| t.id == term_id)
            .ok_or(AppError::NotFound)?;
        if term.account_id != account_id {
            return Err(AppError::Validation("学期不属于该账号".into()));
        }
        self.accounts.set_active(account_id, term_id)?;
        self.current_context()
    }

    pub fn delete_term(&self, id: Uuid) -> Result<()> {
        let (_, active_term) = self.accounts.active_ids()?;
        if active_term == id {
            return Err(AppError::Validation("不能删除当前正在使用的学期".into()));
        }
        for rel in self.accounts.delete_term(id)? {
            if let Err(e) = self.store.remove(&rel) {
                tracing::warn!(rel_path = %rel, error = %e, "删除学期附件失败");
            }
        }
        Ok(())
    }

    pub fn create(&self, input: MistakeInput, images: Vec<PendingImage>) -> Result<Mistake> {
        let input = input.validate()?;
        let now = self.clock.now();
        let attachments = self.save_images(&images)?;
        let mistake = Mistake {
            id: Uuid::new_v4(),
            subject: input.subject,
            title: input.title,
            stem: input.stem,
            my_answer: input.my_answer,
            correct_answer: input.correct_answer,
            analysis: input.analysis,
            error_kind: input.error_kind,
            difficulty: input.difficulty,
            tags: input.tags,
            knowledge_point_ids: input.knowledge_point_ids,
            attachments,
            starred: false,
            created_at: now,
            updated_at: now,
        };
        let state = ReviewState::new(mistake.id, now);
        if let Err(e) = self.repo.create(&mistake, &state) {
            self.cleanup_files(&mistake.attachments);
            return Err(e);
        }
        Ok(mistake)
    }

    pub fn list_due(&self) -> Result<Vec<Mistake>> {
        self.list_due_at(self.clock.now())
    }

    /// FFI 边界只传 Unix 秒：由宿主决定「今天」的时刻，core 不读平台时区。
    pub fn list_due_at(&self, at: chrono::DateTime<chrono::Utc>) -> Result<Vec<Mistake>> {
        self.repo.find_due_before(at)
    }

    pub fn list(&self, filter: &MistakeFilter) -> Result<Vec<Mistake>> {
        self.repo.list(filter)
    }

    pub fn get(&self, id: Uuid) -> Result<Mistake> {
        self.repo.get(id)?.ok_or(AppError::NotFound)
    }

    pub fn review_state(&self, id: Uuid) -> Result<ReviewState> {
        self.repo.get_state(id)?.ok_or(AppError::NotFound)
    }

    /// 错题本列表：在 core 内一次性拼好状态，前端不做 N+1 请求。
    pub fn briefs(&self, filter: &MistakeFilter) -> Result<Vec<crate::model::MistakeBrief>> {
        self.repo
            .list(filter)?
            .into_iter()
            .map(|mistake| {
                let state = self.review_state(mistake.id)?;
                Ok(crate::model::MistakeBrief { mistake, state })
            })
            .collect()
    }

    /// 详情抽屉：一次取齐错题、当前复习状态与重做历史。
    pub fn detail(&self, id: Uuid) -> Result<crate::model::MistakeDetail> {
        Ok(crate::model::MistakeDetail {
            mistake: self.get(id)?,
            state: self.review_state(id)?,
            history: self.repo.logs_for(id)?,
        })
    }

    pub fn update(&self, id: Uuid, input: MistakeInput) -> Result<Mistake> {
        let mut m = self.get(id)?;
        let input = input.validate()?;
        m.subject = input.subject;
        m.title = input.title;
        m.stem = input.stem;
        m.my_answer = input.my_answer;
        m.correct_answer = input.correct_answer;
        m.analysis = input.analysis;
        m.error_kind = input.error_kind;
        m.difficulty = input.difficulty;
        m.tags = input.tags;
        m.knowledge_point_ids = input.knowledge_point_ids;
        m.updated_at = self.clock.now();
        self.repo.update(&m)?;
        Ok(m)
    }

    pub fn delete(&self, id: Uuid) -> Result<()> {
        let m = self.get(id)?;
        self.repo.delete(id)?;
        // DB 已删成功则尽力清理文件；文件删不掉只记日志，绝不让孤儿行复活。
        for a in &m.attachments {
            if let Err(e) = self.store.remove(&a.rel_path) {
                tracing::warn!(rel_path = %a.rel_path, error = %e, "附件文件清理失败");
            }
        }
        Ok(())
    }

    pub fn set_starred(&self, id: Uuid, starred: bool) -> Result<()> {
        self.get(id)?;
        self.repo.set_starred(id, starred, self.clock.now())
    }

    /// 客观判分建议：纯函数，不读库、不写库；UI 可据此提示但仍由用户确认。
    pub fn judge_answer(&self, expected: &str, actual: &str) -> Result<String> {
        serde_json::to_string(&drafftink_contracts::judge_answer(
            expected,
            actual,
            drafftink_contracts::AnswerKind::Auto,
        ))
        .map_err(|e| AppError::Io(format!("判分结果序列化失败: {e}")))
    }

    /// 提交重做：调度 + 写日志由 infra 放在一个事务内完成。
    pub fn submit_review(&self, id: Uuid, grade: Grade, elapsed_ms: u32) -> Result<ReviewState> {
        self.submit_review_with_source(
            id,
            grade,
            elapsed_ms,
            drafftink_contracts::GradeSource::SelfGrade,
        )
    }

    /// 带判分来源的提交：objective=客观判定，overridden=用户覆盖客观判定。
    pub fn submit_review_with_source(
        &self,
        id: Uuid,
        grade: Grade,
        elapsed_ms: u32,
        grade_source: drafftink_contracts::GradeSource,
    ) -> Result<ReviewState> {
        let current = self.repo.get_state(id)?.ok_or(AppError::NotFound)?;
        let config = fsrs::FsrsConfig::default();
        let shadow = fsrs::schedule_shadow(current.clone(), grade, self.clock.as_ref(), &config);
        let mut next = srs::schedule(current, grade, self.clock.as_ref());
        next.fsrs_stability = shadow.fsrs_stability;
        next.fsrs_difficulty = shadow.fsrs_difficulty;
        next.fsrs_retrievability = shadow.fsrs_retrievability;
        next.fsrs_interval_days = shadow.fsrs_interval_days;
        next.fsrs_repetitions = shadow.fsrs_repetitions;
        next.fsrs_lapses = shadow.fsrs_lapses;
        let log = ReviewLog {
            id: Uuid::new_v4(),
            mistake_id: id,
            graded_at: self.clock.now(),
            grade,
            correct: grade.is_correct(),
            elapsed_ms,
            grade_source,
        };
        self.repo.append_review(&next, &log)?;
        tracing::info!(mistake_id = %id, grade = grade.as_str(), due_at = %next.due_at.to_rfc3339(), "review submitted");
        Ok(next)
    }

    pub fn add_images(&self, id: Uuid, images: Vec<PendingImage>) -> Result<Mistake> {
        let mut m = self.get(id)?;
        let added = self.save_images(&images)?;
        for a in &added {
            if let Err(e) = self.repo.add_attachment(id, a) {
                self.cleanup_files(&added);
                return Err(e);
            }
        }
        m.attachments.extend(added);
        m.updated_at = self.clock.now();
        Ok(m)
    }

    pub fn remove_attachment(&self, id: Uuid, attachment_id: Uuid) -> Result<Mistake> {
        let a = self.repo.remove_attachment(id, attachment_id)?;
        self.store.remove(&a.rel_path)?;
        self.get(id)
    }

    /// 按 id 取附件元数据；图片路径只由 DB 的 rel_path 决定。
    pub fn attachment(&self, id: Uuid) -> Result<Attachment> {
        self.repo.get_attachment(id)?.ok_or(AppError::NotFound)
    }

    pub fn read_attachment(&self, rel_path: &str) -> Result<Vec<u8>> {
        self.store.read(rel_path)
    }

    pub fn stats(&self, range: StatsRange) -> Result<StatsDto> {
        self.stats_at(range, self.clock.now())
    }

    // ---------------- 知识点树 ----------------

    pub fn list_knowledge_points(&self) -> Result<Vec<KnowledgePoint>> {
        self.repo.list_knowledge_points()
    }

    pub fn create_knowledge_point(&self, input: KnowledgePointInput) -> Result<KnowledgePoint> {
        self.repo.create_knowledge_point(&input.validate()?)
    }

    pub fn update_knowledge_point(
        &self,
        id: Uuid,
        input: KnowledgePointInput,
    ) -> Result<KnowledgePoint> {
        self.repo.update_knowledge_point(id, &input.validate()?)
    }

    pub fn delete_knowledge_point(&self, id: Uuid) -> Result<()> {
        self.repo.delete_knowledge_point(id)
    }

    pub fn set_mistake_knowledge_points(&self, id: Uuid, point_ids: Vec<Uuid>) -> Result<()> {
        self.get(id)?;
        self.repo.set_mistake_knowledge_points(id, &point_ids)
    }

    pub fn knowledge_point_stats(&self) -> Result<Vec<KnowledgePointStat>> {
        self.repo.knowledge_point_stats()
    }

    pub fn stats_at(
        &self,
        range: StatsRange,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<StatsDto> {
        let raw = self.repo.stats_raw(range.from, range.to)?;
        let due_today = self.repo.count_due_before(now)?;
        Ok(stats::aggregate(raw, due_today))
    }

    /// 纯个人学期报告：只统计当前账号+学期自己的数据，不引入班级或跨用户比较。
    pub fn personal_report(&self) -> Result<PersonalReport> {
        let now = self.clock.now();
        let ctx = self.current_context()?;
        let start =
            chrono::DateTime::parse_from_rfc3339(&format!("{}T00:00:00Z", ctx.term.start_date))
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or(now - chrono::Duration::days(365));
        let end = chrono::DateTime::parse_from_rfc3339(&format!("{}T23:59:59Z", ctx.term.end_date))
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(now);
        let dto = self.stats_at(
            StatsRange {
                from: start,
                to: end,
            },
            now,
        )?;
        let mistakes = self.repo.export_all()?;
        let mut new_mistakes = 0;
        for m in &mistakes {
            if let Some(state) = self.repo.get_state(m.id)? {
                if state.phase == crate::model::Phase::New {
                    new_mistakes += 1;
                }
            }
        }
        let weak_knowledge_points = self
            .repo
            .knowledge_point_stats()?
            .into_iter()
            .filter(|s| s.count > 0)
            .take(10)
            .collect();
        Ok(crate::report::build(crate::report::PersonalReportInput {
            account_name: ctx.account.display_name,
            term_name: ctx.term.name,
            generated_at: now,
            total_mistakes: dto.total,
            new_mistakes,
            mastered: dto.mastered,
            due_today: dto.due_today,
            by_subject: dto.by_subject,
            by_error_kind: dto.by_error_kind,
            weak_knowledge_points,
            weekly: dto.mastery_series,
        }))
    }

    /// 历史日志回放：比较 FSRS 影子预测与实际结果；默认排期仍为 SM-2。
    pub fn shadow_compare(&self) -> Result<ShadowCompare> {
        let config = fsrs::FsrsConfig::default();
        let logs = self.repo.all_review_logs()?;
        let mut by_mistake = std::collections::HashMap::<Uuid, Vec<ReviewLog>>::new();
        for log in logs {
            by_mistake.entry(log.mistake_id).or_default().push(log);
        }
        let mut reviews = 0u64;
        let mut calibrated = 0u64;
        let mut correct_count = 0u64;
        let mut brier_sum = 0.0f64;
        let mut high_correct = 0u64;

        for (mid, mut group) in by_mistake {
            group.sort_by(|a, b| a.graded_at.cmp(&b.graded_at).then_with(|| a.id.cmp(&b.id)));
            let mut state = ReviewState::new(mid, group[0].graded_at);
            for log in group {
                let clock = crate::ports::FakeClock {
                    fixed: log.graded_at,
                };
                let elapsed_days = state
                    .last_reviewed_at
                    .map(|last| (log.graded_at - last).num_seconds().max(0) as f64 / 86400.0)
                    .unwrap_or(0.0);
                if state.fsrs_repetitions > 0 && state.fsrs_stability > 0.0 {
                    let predicted = fsrs::retrievability(state.fsrs_stability, elapsed_days);
                    let actual = if log.correct { 1.0 } else { 0.0 };
                    brier_sum += (predicted - actual).powi(2);
                    calibrated += 1;
                    if predicted >= config.target_retention {
                        high_correct += u64::from(log.correct);
                    }
                }
                state = srs::schedule(state, log.grade, &clock);
                let shadow = fsrs::schedule_shadow(state.clone(), log.grade, &clock, &config);
                state.fsrs_stability = shadow.fsrs_stability;
                state.fsrs_difficulty = shadow.fsrs_difficulty;
                state.fsrs_retrievability = shadow.fsrs_retrievability;
                state.fsrs_interval_days = shadow.fsrs_interval_days;
                state.fsrs_repetitions = shadow.fsrs_repetitions;
                state.fsrs_lapses = shadow.fsrs_lapses;
                reviews += 1;
                correct_count += u64::from(log.correct);
            }
        }

        let fsrs_brier = if calibrated == 0 {
            0.0
        } else {
            (brier_sum / calibrated as f64 * 10000.0).round() / 10000.0
        };
        let fsrs_calibrated_accuracy = if calibrated == 0 {
            0.0
        } else {
            (high_correct as f64 / calibrated as f64 * 10000.0).round() / 100.0
        };
        let actual_accuracy = if reviews == 0 {
            0.0
        } else {
            (correct_count as f64 / reviews as f64 * 10000.0).round() / 100.0
        };
        let recommendation = if calibrated < 30 {
            "样本不足，继续以 SM-2 默认排期积累复习日志".to_string()
        } else if fsrs_brier <= 0.15 && fsrs_calibrated_accuracy >= 85.0 {
            "影子模型校准良好，可评估切换 FSRS-like 排期".to_string()
        } else {
            "影子模型尚未稳定优于当前体验，保留 SM-2 默认排期".to_string()
        };
        Ok(ShadowCompare {
            reviews,
            calibrated_reviews: calibrated,
            fsrs_brier,
            fsrs_calibrated_accuracy,
            actual_accuracy,
            target_retention: config.target_retention,
            recommendation,
        })
    }

    // ---- OCR：平台只给数据，解析口径在 core ----

    /// 解析平台 OCR 输出；不写库、不调用引擎。
    pub fn parse_ocr_draft(&self, payload_json: &str) -> Result<String> {
        ocr::parse_json(payload_json)
    }

    /// 追加一次识别记录；重跑生成新记录，不覆盖旧记录。
    pub fn append_ocr_run(&self, run_json: &str) -> Result<()> {
        let run = ocr::parse_run_json(run_json)?;
        if run.id.is_nil() || run.attachment_id.is_nil() {
            return Err(AppError::Validation("OCR 运行记录 id 不能为空".into()));
        }
        self.ocr_runs.append(&run)
    }

    pub fn ocr_runs_for_attachment(&self, attachment_id: Uuid) -> Result<Vec<OcrRun>> {
        self.ocr_runs.list_for_attachment(attachment_id)
    }

    pub fn export_json(&self) -> Result<String> {
        export::to_json(
            &self.repo.export_all()?,
            &self.ocr_runs.export_all()?,
            &self.repo.list_knowledge_points()?,
        )
    }

    pub fn export_csv(&self) -> Result<String> {
        Ok(export::to_csv(&self.repo.export_all()?))
    }

    /// 解析导入内容并返回重复候选，不写库。
    pub fn import_preview(&self, content: &str, format: &str) -> Result<String> {
        let incoming = parse_import(content, format)?;
        let existing = self.repo.export_all()?;
        serde_json::to_string(&crate::import::build_preview(&existing, &incoming))
            .map_err(|e| AppError::Io(format!("导入预览序列化失败: {e}")))
    }

    /// 应用导入：按 skip / merge / replace 处理重复，并保留知识点树关联。
    pub fn apply_import(&self, content: &str, format: &str, policy: &str) -> Result<String> {
        let policy = match policy {
            "skip" => crate::import::ImportPolicy::Skip,
            "merge" => crate::import::ImportPolicy::Merge,
            "replace" => crate::import::ImportPolicy::Replace,
            other => return Err(AppError::Validation(format!("未知冲突策略: {other}"))),
        };
        let incoming = parse_import(content, format)?;
        let existing = self.repo.export_all()?;
        let points_before = self.repo.list_knowledge_points()?.len();
        let point_map = self.import_knowledge_points(content)?;
        let points_after = self.repo.list_knowledge_points()?.len();
        let preview = crate::import::build_preview(&existing, &incoming);
        let mut result = crate::import::ImportResult {
            duplicates: preview.candidates.clone(),
            knowledge_points_added: (points_after - points_before) as u32,
            ..Default::default()
        };

        let mut current = self.repo.export_all()?;
        for mut item in incoming {
            item.knowledge_point_ids = item
                .knowledge_point_ids
                .iter()
                .filter_map(|id| point_map.get(id).copied())
                .collect();
            let dup = current
                .iter()
                .enumerate()
                .filter_map(|(i, old)| {
                    crate::import::duplicate_kind(old, &item).map(|(kind, sim)| (i, kind, sim))
                })
                .max_by(|a, b| {
                    (a.1 == crate::import::DuplicateKind::Exact)
                        .cmp(&(b.1 == crate::import::DuplicateKind::Exact))
                        .then_with(|| a.2.total_cmp(&b.2))
                });
            if let Some((idx, _, _)) = dup {
                match policy {
                    crate::import::ImportPolicy::Skip => result.skipped += 1,
                    crate::import::ImportPolicy::Merge => {
                        let old = &current[idx];
                        let mut merged = crate::model::MistakeInput {
                            subject: old.subject,
                            title: old.title.clone(),
                            stem: old.stem.clone(),
                            my_answer: if old.my_answer.is_empty() {
                                item.my_answer.clone()
                            } else {
                                old.my_answer.clone()
                            },
                            correct_answer: if old.correct_answer.is_empty() {
                                item.correct_answer.clone()
                            } else {
                                old.correct_answer.clone()
                            },
                            analysis: if old.analysis.is_empty() {
                                item.analysis.clone()
                            } else {
                                old.analysis.clone()
                            },
                            error_kind: old.error_kind,
                            difficulty: old.difficulty,
                            tags: merge_unique(&old.tags, &item.tags),
                            knowledge_point_ids: merge_unique(
                                &old.knowledge_point_ids,
                                &item.knowledge_point_ids,
                            ),
                        };
                        if old.error_kind == crate::model::ErrorKind::Unknown {
                            merged.error_kind = item.error_kind;
                        }
                        if item.difficulty > old.difficulty {
                            merged.difficulty = item.difficulty;
                        }
                        self.update(old.id, merged)?;
                        current = self.repo.export_all()?;
                        result.updated += 1;
                    }
                    crate::import::ImportPolicy::Replace => {
                        let old = current[idx].clone();
                        self.update(old.id, item)?;
                        current = self.repo.export_all()?;
                        result.updated += 1;
                    }
                }
            } else {
                let created = self.create(item, vec![])?;
                current.push(created);
                result.inserted += 1;
            }
        }
        serde_json::to_string(&result).map_err(|e| AppError::Io(format!("导入结果序列化失败: {e}")))
    }

    /// 按名称/父节点把快照中的知识点映射到当前作用域；已存在则复用。
    fn import_knowledge_points(
        &self,
        content: &str,
    ) -> Result<std::collections::HashMap<Uuid, Uuid>> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(content) else {
            return Ok(std::collections::HashMap::new());
        };
        let Some(points) = value.get("knowledge_points").and_then(|v| v.as_array()) else {
            return Ok(std::collections::HashMap::new());
        };
        let mut map = std::collections::HashMap::new();
        let mut pending: Vec<(Uuid, String, Option<Uuid>, i32)> = Vec::new();
        for p in points {
            let Some(id) = p
                .get("id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            let Some(name) = p.get("name").and_then(|v| v.as_str()).map(str::to_string) else {
                continue;
            };
            let parent_id = p
                .get("parent_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            let sort_order = p.get("sort_order").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            pending.push((id, name, parent_id, sort_order));
        }
        let mut existing = self.repo.list_knowledge_points()?;
        for _ in 0..pending.len() {
            let mut progressed = false;
            let mut next = Vec::new();
            for (old_id, name, old_parent, sort_order) in pending {
                let parent_id = match old_parent {
                    None => None,
                    Some(pid) => match map.get(&pid) {
                        Some(mapped) => Some(*mapped),
                        None => {
                            next.push((old_id, name, old_parent, sort_order));
                            continue;
                        }
                    },
                };
                if let Some(found) = existing
                    .iter()
                    .find(|p| p.name == name && p.parent_id == parent_id)
                {
                    map.insert(old_id, found.id);
                } else {
                    let created =
                        self.repo
                            .create_knowledge_point(&crate::model::KnowledgePointInput {
                                name: name.clone(),
                                parent_id,
                                sort_order,
                            })?;
                    map.insert(old_id, created.id);
                    existing.push(created);
                }
                progressed = true;
            }
            pending = next;
            if !progressed {
                break;
            }
        }
        Ok(map)
    }

    fn save_images(&self, images: &[PendingImage]) -> Result<Vec<Attachment>> {
        let mut out = Vec::new();
        for img in images {
            match self.store.save(&img.mime, &img.bytes) {
                Ok(a) => out.push(a),
                Err(e) => {
                    self.cleanup_files(&out);
                    return Err(e);
                }
            }
        }
        Ok(out)
    }

    fn cleanup_files(&self, attachments: &[Attachment]) {
        for a in attachments {
            if let Err(e) = self.store.remove(&a.rel_path) {
                tracing::warn!(rel_path = %a.rel_path, error = %e, "回滚附件文件失败");
            }
        }
    }
}
