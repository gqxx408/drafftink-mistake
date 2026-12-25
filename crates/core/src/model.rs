//! 领域模型：跨端唯一的业务数据结构。
//! 时间一律用 `DateTime<Utc>`；DB 与 FFI 边界的转换在各自适配层完成。

use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;

macro_rules! enum_text {
    ($ty:ty; $( $variant:ident => $wire:literal ),+ $(,)?) => {
        impl $ty {
            /// 稳定序列化值；DB 与跨端 JSON 都使用它。
            pub fn as_str(&self) -> &'static str {
                match self { $( Self::$variant => $wire ),+ }
            }
        }
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl FromStr for $ty {
            type Err = AppError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $wire => Ok(Self::$variant), )+
                    _ => Err(AppError::Validation(format!("无法识别的枚举值: {s}"))),
                }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Math,
    Chinese,
    English,
    Physics,
    Chemistry,
    Biology,
    Other,
}
enum_text!(Subject; Math => "math", Chinese => "chinese", English => "english", Physics => "physics", Chemistry => "chemistry", Biology => "biology", Other => "other");

impl Subject {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Math => "数学",
            Self::Chinese => "语文",
            Self::English => "英语",
            Self::Physics => "物理",
            Self::Chemistry => "化学",
            Self::Biology => "生物",
            Self::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Careless,
    ConceptGap,
    Calculation,
    Misread,
    Unknown,
}
enum_text!(ErrorKind; Careless => "careless", ConceptGap => "concept_gap", Calculation => "calculation", Misread => "misread", Unknown => "unknown");

impl ErrorKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Careless => "粗心",
            Self::ConceptGap => "概念不清",
            Self::Calculation => "计算错误",
            Self::Misread => "审题失误",
            Self::Unknown => "未分类",
        }
    }
}

/// 掌握状态机：New → Learning → Reviewing ⇄ Lapsed，稳定达标进入 Mastered。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    New,
    Learning,
    Reviewing,
    Mastered,
    Lapsed,
}
enum_text!(Phase; New => "new", Learning => "learning", Reviewing => "reviewing", Mastered => "mastered", Lapsed => "lapsed");

impl Phase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::New => "新题",
            Self::Learning => "学习中",
            Self::Reviewing => "复习中",
            Self::Mastered => "已掌握",
            Self::Lapsed => "已回退",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Again,
    Hard,
    Good,
    Easy,
}
enum_text!(Grade; Again => "again", Hard => "hard", Good => "good", Easy => "easy");

impl Grade {
    /// 统计口径：Good / Easy 记为答对，Hard / Again 记为未答对。
    pub fn is_correct(&self) -> bool {
        matches!(self, Self::Good | Self::Easy)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attachment {
    pub id: Uuid,
    /// 相对 data_dir 的路径，DB 中绝不保存绝对路径。
    pub rel_path: String,
    pub mime: String,
}

/// 附件写入请求：字节由宿主读入，core 不猜平台路径。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingImage {
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// 知识点树节点：parent_id 为空表示根节点。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgePoint {
    pub id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub sort_order: i32,
}

/// 知识点输入：由 core 归一化名称并检查父节点。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgePointInput {
    pub name: String,
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub sort_order: i32,
}

impl KnowledgePointInput {
    pub fn validate(mut self) -> crate::Result<Self> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return Err(AppError::Validation("知识点名称不能为空".into()));
        }
        if self.name.len() > 64 {
            return Err(AppError::Validation("知识点名称不能超过 64 字".into()));
        }
        Ok(self)
    }
}

/// 知识点掌握统计：聚焦"薄弱点"，而不是平铺 tag 计数。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgePointStat {
    pub point: KnowledgePoint,
    pub count: u64,
    pub mastered: u64,
    pub rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mistake {
    pub id: Uuid,
    pub subject: Subject,
    pub title: String,
    pub stem: String,
    pub my_answer: String,
    pub correct_answer: String,
    pub analysis: String,
    pub error_kind: ErrorKind,
    pub difficulty: u8,
    pub tags: Vec<String>,
    /// 结构化知识点树节点 id；与旧 tags 并存，旧 tag 会迁移为根知识点。
    #[serde(default)]
    pub knowledge_point_ids: Vec<Uuid>,
    pub attachments: Vec<Attachment>,
    pub starred: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewLog {
    pub id: Uuid,
    pub mistake_id: Uuid,
    pub graded_at: DateTime<Utc>,
    pub grade: Grade,
    pub correct: bool,
    pub elapsed_ms: u32,
    /// 判分来源：历史记录默认 self，新记录可为 objective / overridden。
    #[serde(default)]
    pub grade_source: drafftink_contracts::GradeSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewState {
    pub mistake_id: Uuid,
    pub phase: Phase,
    pub ease_factor: f32,
    pub interval_days: u32,
    pub repetitions: u32,
    pub lapses: u32,
    pub due_at: DateTime<Utc>,
    pub last_reviewed_at: Option<DateTime<Utc>>,
    /// FSRS 影子状态：默认排期仍由 SM-2 决定。
    #[serde(default)]
    pub fsrs_stability: f64,
    #[serde(default = "default_fsrs_difficulty")]
    pub fsrs_difficulty: f64,
    #[serde(default)]
    pub fsrs_retrievability: f64,
    #[serde(default)]
    pub fsrs_interval_days: u32,
    #[serde(default)]
    pub fsrs_repetitions: u32,
    #[serde(default)]
    pub fsrs_lapses: u32,
}

fn default_fsrs_difficulty() -> f64 {
    5.0
}

impl ReviewState {
    /// 新建错题时由 core 在事务内同步插入；due_at = now 使新题立即可复习。
    pub fn new(mistake_id: Uuid, now: DateTime<Utc>) -> Self {
        Self {
            mistake_id,
            phase: Phase::New,
            ease_factor: 2.5,
            interval_days: 0,
            repetitions: 0,
            lapses: 0,
            due_at: now,
            last_reviewed_at: None,
            fsrs_stability: 0.0,
            fsrs_difficulty: default_fsrs_difficulty(),
            fsrs_retrievability: 0.0,
            fsrs_interval_days: 0,
            fsrs_repetitions: 0,
            fsrs_lapses: 0,
        }
    }
}

/// 录入 / 编辑的输入 DTO。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MistakeInput {
    pub subject: Subject,
    pub title: String,
    pub stem: String,
    #[serde(default)]
    pub my_answer: String,
    #[serde(default)]
    pub correct_answer: String,
    #[serde(default)]
    pub analysis: String,
    pub error_kind: ErrorKind,
    pub difficulty: u8,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub knowledge_point_ids: Vec<Uuid>,
}

impl MistakeInput {
    /// 归一化并校验：去空白、标签去重、难度 1..=5、标题题干非空。
    pub fn validate(mut self) -> Result<Self, AppError> {
        self.title = self.title.trim().to_string();
        self.stem = self.stem.trim().to_string();
        if self.title.is_empty() {
            return Err(AppError::Validation("标题不能为空".into()));
        }
        if self.stem.is_empty() {
            return Err(AppError::Validation("题干不能为空".into()));
        }
        if !(1..=5).contains(&self.difficulty) {
            return Err(AppError::Validation("难度必须是 1 到 5".into()));
        }
        let mut seen = std::collections::BTreeSet::new();
        self.tags = self
            .tags
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .filter(|t| seen.insert(t.clone()))
            .collect();
        Ok(self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MistakeFilter {
    pub subject: Option<Subject>,
    pub tag: Option<String>,
    #[serde(default)]
    pub knowledge_point_id: Option<Uuid>,
    pub starred_only: bool,
    pub keyword: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct StatsRange {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CountItem {
    pub key: String,
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagStat {
    pub tag: String,
    pub count: u64,
    /// 当前已掌握的同标签错题数。
    pub mastered: u64,
    pub rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MasteryPoint {
    /// 周起始日，UTC RFC3339。
    pub week: String,
    pub reviews: u64,
    pub correct: u64,
    pub rate: f64,
}

/// 本地账号档案。无网络认证：一台设备上多个学生各自的数据空间。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
}

/// 学期：归属某个账号，可增删改切；切换学期即切换错题本范围。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Term {
    pub id: Uuid,
    pub account_id: Uuid,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountContext {
    pub account: Account,
    pub term: Term,
    /// 该账号下的其他学期，供顶栏切换。
    pub terms: Vec<Term>,
    /// 设备上的其他账号。
    pub accounts: Vec<Account>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermInput {
    pub name: String,
    pub start_date: String,
    pub end_date: String,
}

impl TermInput {
    pub fn validate(mut self) -> std::result::Result<Self, AppError> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return Err(AppError::Validation("学期名称不能为空".into()));
        }
        // ISO 日期 YYYY-MM-DD 的简单校验，避免把非法字符串写进 DB。
        for (key, value) in [("开始日期", &self.start_date), ("结束日期", &self.end_date)] {
            if value.len() != 10
                || value.as_bytes()[4] != b'-'
                || value.as_bytes()[7] != b'-'
                || !value.chars().all(|c| c.is_ascii_digit() || c == '-')
            {
                return Err(AppError::Validation(format!("{key}格式应为 YYYY-MM-DD")));
            }
        }
        if self.start_date > self.end_date {
            return Err(AppError::Validation("开始日期不能晚于结束日期".into()));
        }
        Ok(self)
    }
}

/// 错题本列表项：带上复习状态，避免前端逐条请求。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MistakeBrief {
    pub mistake: Mistake,
    pub state: ReviewState,
}

/// 错题 + 复习状态 + 重做历史，供错题本详情抽屉一次取齐。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MistakeDetail {
    pub mistake: Mistake,
    pub state: ReviewState,
    pub history: Vec<ReviewLog>,
}

/// FSRS-like 影子模式历史回放对比：默认排期仍是 SM-2。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShadowCompare {
    pub reviews: u64,
    pub calibrated_reviews: u64,
    pub fsrs_brier: f64,
    pub fsrs_calibrated_accuracy: f64,
    pub actual_accuracy: f64,
    pub target_retention: f64,
    pub recommendation: String,
}

/// 纯个人学期报告：不包含班级对比、百分位或任何跨用户数据。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersonalReport {
    pub account_name: String,
    pub term_name: String,
    pub generated_at: DateTime<Utc>,
    pub total_mistakes: u64,
    pub new_mistakes: u64,
    pub mastered: u64,
    pub due_today: u64,
    pub review_count: u64,
    pub correct_count: u64,
    pub accuracy: f64,
    pub by_subject: Vec<CountItem>,
    pub by_error_kind: Vec<CountItem>,
    pub weak_knowledge_points: Vec<KnowledgePointStat>,
    pub weekly: Vec<MasteryPoint>,
    pub suggestions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsDto {
    pub total: u64,
    pub due_today: u64,
    pub mastered: u64,
    pub by_subject: Vec<CountItem>,
    pub by_error_kind: Vec<CountItem>,
    pub weak_tags_top10: Vec<TagStat>,
    pub mastery_series: Vec<MasteryPoint>,
}
