//! 跨端一致性专项：与桌面端同一组 fixture，校验 FFI 边界不改写 core 的判分结果。

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use mistaka_ffi::{CoreError, Grade, MistakaCore};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("mistaka-ffi-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn db(&self) -> String {
        self.0.join("mistaka.db").to_string_lossy().into_owned()
    }
    fn dir(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[test]
fn ffi_preserves_core_due_at_and_error_codes() {
    let dir = Temp::new();
    let core = MistakaCore::open(dir.db(), dir.dir()).unwrap();

    let json = r#"{
        "subject":"math","title":"ffi fixture","stem":"2x+1=5",
        "my_answer":"x=3","correct_answer":"x=2","analysis":"移项",
        "error_kind":"calculation","difficulty":3,"tags":["方程","代数"]
    }"#;
    let m = core.create_mistake(json.to_string()).unwrap();
    let now = now_unix();
    assert_eq!(core.list_due(now + 1).unwrap().len(), 1);

    let next = core
        .submit_review(m.id.clone(), Grade::Good, 1500u32)
        .unwrap();
    assert_eq!(next.interval_days, 1);
    // 判分发生在创建之后，允许 1 秒的边界抖动；间隔必须是 24 小时。
    let elapsed = next.due_at_unix - m.created_at_unix;
    assert!(
        (86_400..=86_402).contains(&elapsed),
        "unexpected interval {elapsed}"
    );
    assert!(
        core.list_due(now + 1).unwrap().is_empty(),
        "判分后不应再出现在今日队列"
    );

    let stats: serde_json::Value =
        serde_json::from_str(&core.stats(now - 86_400, now + 86_400).unwrap()).unwrap();
    assert_eq!(stats["total"], 1);

    // 错误码跨 FFI 不被包装成泛化异常。
    let missing = core.review_state(uuid::Uuid::new_v4().to_string());
    assert!(matches!(missing, Err(CoreError::NotFound)));
}

#[test]
fn ffi_parse_ocr_draft_matches_core_byte_for_byte() {
    let dir = Temp::new();
    let core = MistakaCore::open(dir.db(), dir.dir()).unwrap();
    let payload = serde_json::json!({
        "attachment_id": uuid::Uuid::new_v4().to_string(),
        "engine": "mock",
        "lang": "chi_sim+eng",
        "raw_text": "1. 已知 x 满足 2x+1=5\n求 x 的值\n解析：移项即可",
        "blocks": [],
        "confidence": 0.92,
        "captured_at": "2026-11-28T00:00:00Z"
    })
    .to_string();

    let via_ffi = core.parse_ocr_draft(payload.clone()).unwrap();
    let via_core = mistaka_core::ocr::parse_json(&payload).unwrap();
    assert_eq!(via_ffi, via_core, "同一 payload 必须逐字节一致");

    let draft: serde_json::Value = serde_json::from_str(&via_ffi).unwrap();
    assert_eq!(draft["stem"]["source"], "ocr");
    assert_eq!(draft["my_answer"]["source"], "empty");
    assert_eq!(draft["correct_answer"]["source"], "empty");
}
