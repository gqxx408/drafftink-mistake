//! Port traits：core 定义契约，infra 实现；测试用内存替身替换。

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    error::Result,
    model::{Account, Attachment, Mistake, MistakeFilter, ReviewLog, ReviewState, Term, TermInput},
    ocr::OcrRun,
};

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

pub struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// 可注入固定时间，跨端 fixture 用同一时刻验证 due_at 一致。
#[derive(Debug, Clone)]
pub struct FakeClock {
    pub fixed: DateTime<Utc>,
}
impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        self.fixed
    }
}

/// 统计原始数据的 SQL 投影；最终口径（排序 / 百分比 / TopN）由 core 计算。
#[derive(Debug, Clone, Default)]
pub struct StatsRaw {
    pub total: u64,
    pub mastered: u64,
    pub by_subject: Vec<(String, u64)>,
    pub by_error_kind: Vec<(String, u64)>,
    pub tag_counts: Vec<(String, u64)>,
    pub tag_mastered: Vec<(String, u64)>,
    /// (周起始 RFC3339, 复习次数, 答对次数)
    pub weekly: Vec<(String, u64, u64)>,
}

pub trait MistakeRepo: Send + Sync {
    /// 单事务写入错题 + review_state + tags + 附件元数据。
    fn create(&self, mistake: &Mistake, state: &ReviewState) -> Result<()>;
    fn get(&self, id: Uuid) -> Result<Option<Mistake>>;
    fn list(&self, filter: &MistakeFilter) -> Result<Vec<Mistake>>;
    fn find_due_before(&self, at: DateTime<Utc>) -> Result<Vec<Mistake>>;
    fn count_due_before(&self, at: DateTime<Utc>) -> Result<u64>;
    fn update(&self, mistake: &Mistake) -> Result<()>;
    fn delete(&self, id: Uuid) -> Result<()>;
    fn set_starred(&self, id: Uuid, starred: bool, now: DateTime<Utc>) -> Result<()>;
    fn get_state(&self, id: Uuid) -> Result<Option<ReviewState>>;
    /// 单题重做历史，按时间倒序。
    fn logs_for(&self, id: Uuid) -> Result<Vec<ReviewLog>>;
    /// 当前作用域全部复习日志，按错题与时间排序，供影子模式历史回放。
    fn all_review_logs(&self) -> Result<Vec<ReviewLog>>;
    /// 单事务写入新 state 与复习日志。
    fn append_review(&self, state: &ReviewState, log: &ReviewLog) -> Result<()>;
    fn add_attachment(&self, mistake_id: Uuid, attachment: &Attachment) -> Result<()>;
    /// 按 id 取回附件元数据；不删除。
    fn get_attachment(&self, attachment_id: Uuid) -> Result<Option<Attachment>>;
    /// 按 id 取回并删除附件元数据，返回记录供 service 清理文件。
    fn remove_attachment(&self, mistake_id: Uuid, attachment_id: Uuid) -> Result<Attachment>;
    fn stats_raw(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<StatsRaw>;
    fn export_all(&self) -> Result<Vec<Mistake>>;

    /// 知识点树：节点 CRUD、错题关联与掌握统计。
    fn list_knowledge_points(&self) -> Result<Vec<crate::model::KnowledgePoint>>;
    fn create_knowledge_point(
        &self,
        input: &crate::model::KnowledgePointInput,
    ) -> Result<crate::model::KnowledgePoint>;
    fn update_knowledge_point(
        &self,
        id: Uuid,
        input: &crate::model::KnowledgePointInput,
    ) -> Result<crate::model::KnowledgePoint>;
    fn delete_knowledge_point(&self, id: Uuid) -> Result<()>;
    fn set_mistake_knowledge_points(&self, mistake_id: Uuid, point_ids: &[Uuid]) -> Result<()>;
    fn knowledge_point_stats(&self) -> Result<Vec<crate::model::KnowledgePointStat>>;
}

/// 账号与学期的持久化契约。当前上下文由 infra 实现保存在 meta 表，
/// 所有 MistakeRepo 查询自动限定在该作用域，避免 UI 层漏过滤导致串号。
pub trait AccountRepo: Send + Sync {
    fn list_accounts(&self) -> Result<Vec<Account>>;
    fn create_account(&self, display_name: &str, now: DateTime<Utc>) -> Result<Account>;
    fn rename_account(&self, id: Uuid, display_name: &str) -> Result<()>;
    fn delete_account(&self, id: Uuid) -> Result<Vec<String>>;
    fn list_terms(&self, account_id: Uuid) -> Result<Vec<Term>>;
    fn create_term(&self, account_id: Uuid, input: &TermInput, now: DateTime<Utc>) -> Result<Term>;
    fn update_term(&self, term: &Term) -> Result<()>;
    fn delete_term(&self, id: Uuid) -> Result<Vec<String>>;
    /// 切换当前账号 / 学期；写入 meta 表，重启后保持。
    fn set_active(&self, account_id: Uuid, term_id: Uuid) -> Result<()>;
    fn active_ids(&self) -> Result<(Uuid, Uuid)>;
}

/// OCR 运行记录：只追加、不覆盖；删除错题时由附件级联清理。
pub trait OcrRunRepo: Send + Sync {
    fn append(&self, run: &OcrRun) -> Result<()>;
    fn list_for_attachment(&self, attachment_id: Uuid) -> Result<Vec<OcrRun>>;
    fn export_all(&self) -> Result<Vec<OcrRun>>;
}

/// 附件目录由宿主给出（data_dir），core 只接收字节与相对路径。
pub trait AttachmentStore: Send + Sync {
    fn save(&self, mime: &str, bytes: &[u8]) -> Result<Attachment>;
    fn read(&self, rel_path: &str) -> Result<Vec<u8>>;
    fn remove(&self, rel_path: &str) -> Result<()>;
}
