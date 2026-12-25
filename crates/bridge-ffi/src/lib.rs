//! UniFFI 翻译层：同一份 AppCore 的第二种入口。
//! 时间跨边界用 i64 秒；复杂 DTO 用 serde JSON 字符串，避免绑定膨胀。

use std::{path::PathBuf, sync::Arc};

use chrono::{DateTime, TimeZone, Utc};
use mistaka_core::{
    model::{
        ErrorKind as CoreErrorKind, Grade as CoreGrade, Phase as CorePhase, Subject as CoreSubject,
    },
    AppCore, AppError,
};

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, uniffi::Enum)]
pub enum Subject {
    Math,
    Chinese,
    English,
    Physics,
    Chemistry,
    Biology,
    Other,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum ErrorKind {
    Careless,
    ConceptGap,
    Calculation,
    Misread,
    Unknown,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum Phase {
    New,
    Learning,
    Reviewing,
    Mastered,
    Lapsed,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum Grade {
    Again,
    Hard,
    Good,
    Easy,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AttachmentRecord {
    pub id: String,
    pub rel_path: String,
    pub mime: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MistakeRecord {
    pub id: String,
    pub subject: Subject,
    pub title: String,
    pub stem: String,
    pub my_answer: String,
    pub correct_answer: String,
    pub analysis: String,
    pub error_kind: ErrorKind,
    pub difficulty: u8,
    pub tags: Vec<String>,
    pub attachments: Vec<AttachmentRecord>,
    pub starred: bool,
    pub created_at_unix: i64,
    pub updated_at_unix: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ReviewStateRecord {
    pub mistake_id: String,
    pub phase: Phase,
    pub ease_factor: f64,
    pub interval_days: u32,
    pub repetitions: u32,
    pub lapses: u32,
    pub due_at_unix: i64,
    pub last_reviewed_at_unix: Option<i64>,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("未找到该错题")]
    NotFound,
    #[error("字段校验失败: {0}")]
    Validation(String),
    #[error("数据库错误: {0}")]
    Database(String),
    #[error("文件错误: {0}")]
    Io(String),
    #[error("OCR 引擎不可用")]
    OcrEngineUnavailable,
    #[error("图片解码失败: {0}")]
    ImageDecodeFailed(String),
    #[error("识别置信度过低: {0}")]
    OcrLowConfidence(f32),
    #[error("语言模型未随包分发: {0}")]
    OcrModelNotPacked(String),
    #[error("识别已取消")]
    OcrCancelled,
}

impl From<AppError> for CoreError {
    fn from(e: AppError) -> Self {
        match e {
            AppError::NotFound => Self::NotFound,
            AppError::Validation(s) => Self::Validation(s),
            AppError::Database(s) => Self::Database(s),
            AppError::Io(s) => Self::Io(s),
            AppError::OcrEngineUnavailable => Self::OcrEngineUnavailable,
            AppError::ImageDecodeFailed(s) => Self::ImageDecodeFailed(s),
            AppError::OcrLowConfidence(v) => Self::OcrLowConfidence(v),
            AppError::OcrModelNotPacked(s) => Self::OcrModelNotPacked(s),
            AppError::OcrCancelled => Self::OcrCancelled,
        }
    }
}

#[derive(uniffi::Object)]
pub struct MistakaCore {
    inner: AppCore,
    db_path: PathBuf,
}

#[uniffi::export]
impl MistakaCore {
    #[uniffi::constructor]
    pub fn open(db_path: String, data_dir: String) -> Result<Arc<Self>, CoreError> {
        let db_path = PathBuf::from(&db_path);
        let data_dir = PathBuf::from(&data_dir);
        let inner = mistaka_infra_sqlite::open_core(&db_path, &data_dir)?;
        Ok(Arc::new(Self { inner, db_path }))
    }

    // ---- 账号与学期（DTO 用 JSON 字符串跨边界）----

    pub fn context(&self) -> Result<String, CoreError> {
        serde_json::to_string(&self.inner.current_context())
            .map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn create_account(&self, name: String) -> Result<String, CoreError> {
        let account = self.inner.create_account(name)?;
        serde_json::to_string(&account).map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn rename_account(&self, id: String, name: String) -> Result<(), CoreError> {
        Ok(self.inner.rename_account(parse_id(&id)?, name)?)
    }

    pub fn delete_account(&self, id: String) -> Result<(), CoreError> {
        Ok(self.inner.delete_account(parse_id(&id)?)?)
    }

    pub fn list_account_terms(&self, account_id: String) -> Result<String, CoreError> {
        let terms = self.inner.terms_of(parse_id(&account_id)?)?;
        serde_json::to_string(&terms).map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn create_term(&self, input_json: String) -> Result<String, CoreError> {
        let input: mistaka_core::model::TermInput =
            serde_json::from_str(&input_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        let term = self.inner.create_term(input)?;
        serde_json::to_string(&term).map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn update_term(&self, id: String, input_json: String) -> Result<String, CoreError> {
        let input: mistaka_core::model::TermInput =
            serde_json::from_str(&input_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        let term = self.inner.update_term(parse_id(&id)?, input)?;
        serde_json::to_string(&term).map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn delete_term(&self, id: String) -> Result<(), CoreError> {
        Ok(self.inner.delete_term(parse_id(&id)?)?)
    }

    pub fn switch_context(&self, account_id: String, term_id: String) -> Result<String, CoreError> {
        let ctx = self
            .inner
            .switch_context(parse_id(&account_id)?, parse_id(&term_id)?)?;
        serde_json::to_string(&ctx).map_err(|e| CoreError::Io(e.to_string()))
    }

    /// now_unix: 宿主传入的当前 Unix 秒；core 不做时区推断。
    pub fn list_due(&self, now_unix: i64) -> Result<Vec<MistakeRecord>, CoreError> {
        let now = from_unix(now_unix)?;
        Ok(self.inner.list_due_at(now)?.iter().map(to_record).collect())
    }

    pub fn list_mistakes(&self, filter_json: String) -> Result<Vec<MistakeRecord>, CoreError> {
        let filter: mistaka_core::model::MistakeFilter =
            serde_json::from_str(&filter_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        Ok(self.inner.list(&filter)?.iter().map(to_record).collect())
    }

    pub fn create_mistake(&self, json: String) -> Result<MistakeRecord, CoreError> {
        let input: mistaka_core::model::MistakeInput =
            serde_json::from_str(&json).map_err(|e| CoreError::Validation(e.to_string()))?;
        Ok(to_record(&self.inner.create(input, vec![])?))
    }

    pub fn update_mistake(&self, id: String, json: String) -> Result<MistakeRecord, CoreError> {
        let id = parse_id(&id)?;
        let input: mistaka_core::model::MistakeInput =
            serde_json::from_str(&json).map_err(|e| CoreError::Validation(e.to_string()))?;
        Ok(to_record(&self.inner.update(id, input)?))
    }

    pub fn delete_mistake(&self, id: String) -> Result<(), CoreError> {
        Ok(self.inner.delete(parse_id(&id)?)?)
    }

    pub fn set_starred(&self, id: String, starred: bool) -> Result<(), CoreError> {
        Ok(self.inner.set_starred(parse_id(&id)?, starred)?)
    }

    pub fn submit_review(
        &self,
        id: String,
        grade: Grade,
        elapsed_ms: u32,
    ) -> Result<ReviewStateRecord, CoreError> {
        let core_grade = match grade {
            Grade::Again => CoreGrade::Again,
            Grade::Hard => CoreGrade::Hard,
            Grade::Good => CoreGrade::Good,
            Grade::Easy => CoreGrade::Easy,
        };
        Ok(to_state_record(&self.inner.submit_review(
            parse_id(&id)?,
            core_grade,
            elapsed_ms,
        )?))
    }

    // ---------------- 知识点树（复杂 DTO 用 JSON 字符串跨边界） ----------------

    pub fn list_knowledge_points(&self) -> Result<String, CoreError> {
        serde_json::to_string(&self.inner.list_knowledge_points()?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    pub fn create_knowledge_point(&self, input_json: String) -> Result<String, CoreError> {
        let input: mistaka_core::model::KnowledgePointInput =
            serde_json::from_str(&input_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        serde_json::to_string(&self.inner.create_knowledge_point(input)?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    pub fn update_knowledge_point(
        &self,
        id: String,
        input_json: String,
    ) -> Result<String, CoreError> {
        let input: mistaka_core::model::KnowledgePointInput =
            serde_json::from_str(&input_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        serde_json::to_string(&self.inner.update_knowledge_point(parse_id(&id)?, input)?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    pub fn delete_knowledge_point(&self, id: String) -> Result<(), CoreError> {
        Ok(self.inner.delete_knowledge_point(parse_id(&id)?)?)
    }

    pub fn set_mistake_knowledge_points(
        &self,
        id: String,
        point_ids_json: String,
    ) -> Result<(), CoreError> {
        let ids: Vec<String> = serde_json::from_str(&point_ids_json)
            .map_err(|e| CoreError::Validation(e.to_string()))?;
        let ids = ids
            .iter()
            .map(|s| parse_id(s))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self
            .inner
            .set_mistake_knowledge_points(parse_id(&id)?, ids)?)
    }

    pub fn knowledge_point_stats(&self) -> Result<String, CoreError> {
        serde_json::to_string(&self.inner.knowledge_point_stats()?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    /// 导入预览：返回 ImportPreview JSON，不写库。
    pub fn import_preview(&self, content: String, format: String) -> Result<String, CoreError> {
        Ok(self.inner.import_preview(&content, &format)?)
    }

    /// 应用导入：policy 取 skip / merge / replace。
    pub fn apply_import(
        &self,
        content: String,
        format: String,
        policy: String,
    ) -> Result<String, CoreError> {
        Ok(self.inner.apply_import(&content, &format, &policy)?)
    }

    /// 纯个人学期报告 JSON：只统计当前账号+学期，不含班级对比。
    pub fn personal_report(&self) -> Result<String, CoreError> {
        serde_json::to_string(&self.inner.personal_report()?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    /// FSRS-like 影子模式历史回放对比 JSON；默认排期仍为 SM-2。
    pub fn shadow_compare(&self) -> Result<String, CoreError> {
        serde_json::to_string(&self.inner.shadow_compare()?)
            .map_err(|e| CoreError::Validation(e.to_string()))
    }

    /// 客观判分建议：返回 AnswerVerdict JSON，UI 仍需用户确认。
    pub fn judge_answer(&self, expected: String, actual: String) -> Result<String, CoreError> {
        Ok(self.inner.judge_answer(&expected, &actual)?)
    }

    /// 带判分来源的提交：source 取 self / objective / overridden。
    pub fn submit_review_with_source(
        &self,
        id: String,
        grade: Grade,
        elapsed_ms: u32,
        source: String,
    ) -> Result<ReviewStateRecord, CoreError> {
        let core_grade = match grade {
            Grade::Again => CoreGrade::Again,
            Grade::Hard => CoreGrade::Hard,
            Grade::Good => CoreGrade::Good,
            Grade::Easy => CoreGrade::Easy,
        };
        let source = source
            .parse::<mistaka_core::GradeSource>()
            .map_err(CoreError::Validation)?;
        Ok(to_state_record(&self.inner.submit_review_with_source(
            parse_id(&id)?,
            core_grade,
            elapsed_ms,
            source,
        )?))
    }

    pub fn review_state(&self, id: String) -> Result<ReviewStateRecord, CoreError> {
        Ok(to_state_record(&self.inner.review_state(parse_id(&id)?)?))
    }

    /// 错题本列表（含复习状态）用 JSON 字符串跨边界。
    pub fn list_briefs(&self, filter_json: String) -> Result<String, CoreError> {
        let filter: mistaka_core::model::MistakeFilter =
            serde_json::from_str(&filter_json).map_err(|e| CoreError::Validation(e.to_string()))?;
        serde_json::to_string(&self.inner.briefs(&filter)?)
            .map_err(|e| CoreError::Io(e.to_string()))
    }

    /// 详情数据用 JSON 字符串跨边界，避免为嵌套 DTO 生成额外 Record。
    pub fn detail(&self, id: String) -> Result<String, CoreError> {
        let detail = self.inner.detail(parse_id(&id)?)?;
        serde_json::to_string(&detail).map_err(|e| CoreError::Io(e.to_string()))
    }

    /// OCR 解析：输入 OcrPayload JSON，输出 MistakeDraft JSON。平台引擎不跨 FFI。
    pub fn parse_ocr_draft(&self, payload_json: String) -> Result<String, CoreError> {
        Ok(self.inner.parse_ocr_draft(&payload_json)?)
    }

    /// 追加一条 OCR 运行记录；重跑生成新记录，不覆盖旧记录。
    pub fn append_ocr_run(&self, run_json: String) -> Result<(), CoreError> {
        Ok(self.inner.append_ocr_run(&run_json)?)
    }

    /// 返回 StatsDto 的 JSON 字符串，Kotlin 用 kotlinx.serialization 解析。
    pub fn stats(&self, from_unix: i64, to_unix: i64) -> Result<String, CoreError> {
        let range = mistaka_core::model::StatsRange {
            from: from_unix_at(from_unix)?,
            to: from_unix_at(to_unix)?,
        };
        let dto = self.inner.stats_at(range, Utc::now())?;
        serde_json::to_string(&dto).map_err(|e| CoreError::Io(e.to_string()))
    }

    pub fn export_json(&self) -> Result<String, CoreError> {
        Ok(self.inner.export_json()?)
    }

    pub fn export_csv(&self) -> Result<String, CoreError> {
        Ok(self.inner.export_csv()?)
    }

    pub fn backup(&self, target: String) -> Result<(), CoreError> {
        let repo = mistaka_infra_sqlite::SqliteRepo::open(&self.db_path)?;
        repo.backup_to(std::path::Path::new(&target))?;
        Ok(())
    }

    pub fn add_image(
        &self,
        id: String,
        mime: String,
        bytes: Vec<u8>,
    ) -> Result<MistakeRecord, CoreError> {
        let images = vec![mistaka_core::model::PendingImage { mime, bytes }];
        Ok(to_record(&self.inner.add_images(parse_id(&id)?, images)?))
    }

    pub fn remove_attachment(
        &self,
        id: String,
        attachment_id: String,
    ) -> Result<MistakeRecord, CoreError> {
        let m = self
            .inner
            .remove_attachment(parse_id(&id)?, parse_id(&attachment_id)?)?;
        Ok(to_record(&m))
    }

    pub fn read_attachment(&self, rel_path: String) -> Result<Vec<u8>, CoreError> {
        Ok(self.inner.read_attachment(&rel_path)?)
    }
}

fn from_unix(secs: i64) -> Result<DateTime<Utc>, CoreError> {
    Utc.timestamp_opt(secs, 0)
        .single()
        .ok_or_else(|| CoreError::Validation(format!("非法 Unix 秒: {secs}")))
}

fn from_unix_at(secs: i64) -> Result<DateTime<Utc>, CoreError> {
    from_unix(secs)
}

fn parse_id(s: &str) -> Result<uuid::Uuid, CoreError> {
    uuid::Uuid::parse_str(s).map_err(|e| CoreError::Validation(e.to_string()))
}

fn to_record(m: &mistaka_core::model::Mistake) -> MistakeRecord {
    let subject = match m.subject {
        CoreSubject::Math => Subject::Math,
        CoreSubject::Chinese => Subject::Chinese,
        CoreSubject::English => Subject::English,
        CoreSubject::Physics => Subject::Physics,
        CoreSubject::Chemistry => Subject::Chemistry,
        CoreSubject::Biology => Subject::Biology,
        CoreSubject::Other => Subject::Other,
    };
    let error_kind = match m.error_kind {
        CoreErrorKind::Careless => ErrorKind::Careless,
        CoreErrorKind::ConceptGap => ErrorKind::ConceptGap,
        CoreErrorKind::Calculation => ErrorKind::Calculation,
        CoreErrorKind::Misread => ErrorKind::Misread,
        CoreErrorKind::Unknown => ErrorKind::Unknown,
    };
    MistakeRecord {
        id: m.id.to_string(),
        subject,
        title: m.title.clone(),
        stem: m.stem.clone(),
        my_answer: m.my_answer.clone(),
        correct_answer: m.correct_answer.clone(),
        analysis: m.analysis.clone(),
        error_kind,
        difficulty: m.difficulty,
        tags: m.tags.clone(),
        attachments: m
            .attachments
            .iter()
            .map(|a| AttachmentRecord {
                id: a.id.to_string(),
                rel_path: a.rel_path.clone(),
                mime: a.mime.clone(),
            })
            .collect(),
        starred: m.starred,
        created_at_unix: m.created_at.timestamp(),
        updated_at_unix: m.updated_at.timestamp(),
    }
}

fn to_state_record(s: &mistaka_core::model::ReviewState) -> ReviewStateRecord {
    let phase = match s.phase {
        CorePhase::New => Phase::New,
        CorePhase::Learning => Phase::Learning,
        CorePhase::Reviewing => Phase::Reviewing,
        CorePhase::Mastered => Phase::Mastered,
        CorePhase::Lapsed => Phase::Lapsed,
    };
    ReviewStateRecord {
        mistake_id: s.mistake_id.to_string(),
        phase,
        ease_factor: s.ease_factor as f64,
        interval_days: s.interval_days,
        repetitions: s.repetitions,
        lapses: s.lapses,
        due_at_unix: s.due_at.timestamp(),
        last_reviewed_at_unix: s.last_reviewed_at.map(|d| d.timestamp()),
    }
}
