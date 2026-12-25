//! Tauri 翻译层：只做 DTO 透传、错误映射与阻塞调度，不写业务规则。

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use tauri::{async_runtime::spawn_blocking, AppHandle, Manager, State};
use uuid::Uuid;

use mistaka_core::{
    model::{
        Account, AccountContext, Grade, Mistake, MistakeBrief, MistakeDetail, MistakeFilter,
        MistakeInput, PendingImage, ReviewState, StatsDto, StatsRange, Term, TermInput,
    },
    AppCore, AppError, Result,
};

pub struct AppState {
    pub core: Arc<AppCore>,
    pub db_path: PathBuf,
}

impl AppState {
    /// 路径由宿主给出；core 永远不猜 app_data_dir。
    pub fn open(app_data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| AppError::Io(format!("创建数据目录失败: {e}")))?;
        let db_path = app_data_dir.join("mistaka.db");
        let core = mistaka_infra_sqlite::open_core(&db_path, app_data_dir)?;
        Ok(Self {
            core: Arc::new(core),
            db_path,
        })
    }
}

async fn run<F, T>(f: F) -> Result<T>
where
    F: FnOnce() -> Result<T> + Send + 'static,
    T: Send + 'static,
{
    spawn_blocking(f)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

// ---- 账号与学期 ----

#[tauri::command(rename_all = "camelCase")]
pub async fn get_context(state: State<'_, AppState>) -> Result<AccountContext> {
    let core = state.core.clone();
    run(move || core.current_context()).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_account(state: State<'_, AppState>, name: String) -> Result<Account> {
    let core = state.core.clone();
    run(move || core.create_account(name)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn rename_account(state: State<'_, AppState>, id: String, name: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        core.rename_account(
            Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?,
            name,
        )
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_account(state: State<'_, AppState>, id: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        core.delete_account(Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_account_terms(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<Vec<Term>> {
    let core = state.core.clone();
    run(move || {
        core.terms_of(
            Uuid::parse_str(&account_id).map_err(|e| AppError::Validation(e.to_string()))?,
        )
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_term(state: State<'_, AppState>, input: TermInput) -> Result<Term> {
    let core = state.core.clone();
    run(move || core.create_term(input)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn update_term(state: State<'_, AppState>, id: String, input: TermInput) -> Result<Term> {
    let core = state.core.clone();
    run(move || {
        core.update_term(
            Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?,
            input,
        )
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_term(state: State<'_, AppState>, id: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        core.delete_term(Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn switch_context(
    state: State<'_, AppState>,
    account_id: String,
    term_id: String,
) -> Result<AccountContext> {
    let core = state.core.clone();
    run(move || {
        let account =
            Uuid::parse_str(&account_id).map_err(|e| AppError::Validation(e.to_string()))?;
        let term = Uuid::parse_str(&term_id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.switch_context(account, term)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_due(state: State<'_, AppState>) -> Result<Vec<Mistake>> {
    let core = state.core.clone();
    run(move || core.list_due()).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_mistakes(
    state: State<'_, AppState>,
    filter: MistakeFilter,
) -> Result<Vec<Mistake>> {
    let core = state.core.clone();
    run(move || core.list(&filter)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_briefs(
    state: State<'_, AppState>,
    filter: MistakeFilter,
) -> Result<Vec<MistakeBrief>> {
    let core = state.core.clone();
    run(move || core.briefs(&filter)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_mistake(
    state: State<'_, AppState>,
    input: MistakeInput,
    images: Vec<PendingImage>,
) -> Result<Mistake> {
    let core = state.core.clone();
    run(move || core.create(input, images)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn update_mistake(
    state: State<'_, AppState>,
    id: String,
    input: MistakeInput,
) -> Result<Mistake> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.update(id, input)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_mistake(state: State<'_, AppState>, id: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.delete(id)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_starred(state: State<'_, AppState>, id: String, starred: bool) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.set_starred(id, starred)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_review_state(state: State<'_, AppState>, id: String) -> Result<ReviewState> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.review_state(id)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_detail(state: State<'_, AppState>, id: String) -> Result<MistakeDetail> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.detail(id)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn submit_review(
    state: State<'_, AppState>,
    mistake_id: String,
    grade: Grade,
    elapsed_ms: u32,
) -> Result<ReviewState> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&mistake_id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.submit_review(id, grade, elapsed_ms)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_stats(state: State<'_, AppState>, range: StatsRange) -> Result<StatsDto> {
    let core = state.core.clone();
    run(move || core.stats(range)).await
}

// ---- OCR：识别在宿主做，core 只解析与记录 ----

/// OCR 自检：返回宿主是否具备可用引擎与模型。UI 在识别前调用，避免用"超时"掩盖配置问题。
#[tauri::command(rename_all = "camelCase")]
pub async fn ocr_self_check(app: AppHandle) -> Result<()> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::Io(format!("资源目录不可用: {e}")))?;
    run(move || crate::ocr_engine_pc::self_check(&resource_dir, "chi_sim+eng")).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn list_knowledge_points(state: State<'_, AppState>) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        serde_json::to_string(&core.list_knowledge_points()?)
            .map_err(|e| AppError::Io(format!("知识点序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_knowledge_point(
    state: State<'_, AppState>,
    input_json: String,
) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        let input: mistaka_core::model::KnowledgePointInput = serde_json::from_str(&input_json)
            .map_err(|e| AppError::Validation(format!("知识点输入无效: {e}")))?;
        serde_json::to_string(&core.create_knowledge_point(input)?)
            .map_err(|e| AppError::Io(format!("知识点序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn update_knowledge_point(
    state: State<'_, AppState>,
    id: String,
    input_json: String,
) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id)
            .map_err(|e| AppError::Validation(format!("知识点 id 无效: {e}")))?;
        let input: mistaka_core::model::KnowledgePointInput = serde_json::from_str(&input_json)
            .map_err(|e| AppError::Validation(format!("知识点输入无效: {e}")))?;
        serde_json::to_string(&core.update_knowledge_point(id, input)?)
            .map_err(|e| AppError::Io(format!("知识点序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_knowledge_point(state: State<'_, AppState>, id: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id)
            .map_err(|e| AppError::Validation(format!("知识点 id 无效: {e}")))?;
        core.delete_knowledge_point(id)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_mistake_knowledge_points(
    state: State<'_, AppState>,
    id: String,
    point_ids: Vec<String>,
) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        let id =
            Uuid::parse_str(&id).map_err(|e| AppError::Validation(format!("错题 id 无效: {e}")))?;
        let ids = point_ids
            .iter()
            .map(|s| {
                Uuid::parse_str(s).map_err(|e| AppError::Validation(format!("知识点 id 无效: {e}")))
            })
            .collect::<Result<Vec<_>>>()?;
        core.set_mistake_knowledge_points(id, ids)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn knowledge_point_stats(state: State<'_, AppState>) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        serde_json::to_string(&core.knowledge_point_stats()?)
            .map_err(|e| AppError::Io(format!("知识点统计序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn import_preview(
    state: State<'_, AppState>,
    content: String,
    format: String,
) -> Result<String> {
    let core = state.core.clone();
    run(move || core.import_preview(&content, &format)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn apply_import(
    state: State<'_, AppState>,
    content: String,
    format: String,
    policy: String,
) -> Result<String> {
    let core = state.core.clone();
    run(move || core.apply_import(&content, &format, &policy)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn personal_report(state: State<'_, AppState>) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        serde_json::to_string(&core.personal_report()?)
            .map_err(|e| AppError::Io(format!("个人报告序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn shadow_compare(state: State<'_, AppState>) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        serde_json::to_string(&core.shadow_compare()?)
            .map_err(|e| AppError::Io(format!("影子对比序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub fn judge_answer(expected: String, actual: String) -> Result<String> {
    serde_json::to_string(&mistaka_core::judge_answer(
        &expected,
        &actual,
        mistaka_core::AnswerKind::Auto,
    ))
    .map_err(|e| AppError::Io(format!("判分结果序列化失败: {e}")))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn submit_review_with_source(
    state: State<'_, AppState>,
    id: String,
    grade: String,
    elapsed_ms: u32,
    source: String,
) -> Result<mistaka_core::model::ReviewState> {
    let core = state.core.clone();
    run(move || {
        let id =
            Uuid::parse_str(&id).map_err(|e| AppError::Validation(format!("错题 id 无效: {e}")))?;
        let grade = grade
            .parse::<mistaka_core::model::Grade>()
            .map_err(|e| AppError::Validation(e.to_string()))?;
        let source = source
            .parse::<mistaka_core::GradeSource>()
            .map_err(AppError::Validation)?;
        core.submit_review_with_source(id, grade, elapsed_ms, source)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn parse_ocr_draft(payload_json: String) -> Result<String> {
    run(move || mistaka_core::ocr::parse_json(&payload_json)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn append_ocr_run(state: State<'_, AppState>, run_json: String) -> Result<()> {
    let core = state.core.clone();
    run(move || core.append_ocr_run(&run_json)).await
}

/// 识别已落盘的附件原图。只返回 OcrPayload JSON，不写任何库表。
#[tauri::command(rename_all = "camelCase")]
pub async fn ocr_image(
    app: AppHandle,
    state: State<'_, AppState>,
    attachment_id: String,
    lang: Option<String>,
) -> Result<String> {
    let core = state.core.clone();
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::Io(format!("资源目录不可用: {e}")))?;
    run(move || {
        let id = Uuid::parse_str(&attachment_id)
            .map_err(|e| AppError::Validation(format!("附件 id 无效: {e}")))?;
        let attachment = core.attachment(id)?;
        let bytes = core.read_attachment(&attachment.rel_path)?;
        let prepared = crate::ocr_engine_pc::decode_and_downscale(&bytes)?;
        let lang = lang.unwrap_or_else(|| "chi_sim+eng".into());
        let recognized = crate::ocr_engine_pc::recognize(&prepared, &lang, &resource_dir)?;
        let payload = mistaka_core::ocr::OcrPayload {
            attachment_id: id,
            engine: mistaka_core::ocr::OcrEngineKind::Ocrs,
            lang,
            raw_text: recognized.raw_text,
            blocks: vec![],
            confidence: recognized.confidence,
            captured_at: chrono::Utc::now(),
        };
        serde_json::to_string(&payload)
            .map_err(|e| AppError::Io(format!("OCR payload 序列化失败: {e}")))
    })
    .await
}

/// 重跑识别：生成新的 ocr_runs 记录，不覆盖旧记录。
/// 识别尚未保存的图片：只在宿主解码与识别，生成一个临时 attachment_id 组装 payload，
/// 不写任何库表；保存错题时仍走 create 的附件落盘流程。
#[tauri::command(rename_all = "camelCase")]
pub async fn ocr_pending_image(
    app: AppHandle,
    image: PendingImage,
    lang: Option<String>,
) -> Result<String> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::Io(format!("资源目录不可用: {e}")))?;
    run(move || {
        let prepared = crate::ocr_engine_pc::decode_and_downscale(&image.bytes)?;
        let lang = lang.unwrap_or_else(|| "chi_sim+eng".into());
        let recognized = crate::ocr_engine_pc::recognize(&prepared, &lang, &resource_dir)?;
        let payload = mistaka_core::ocr::OcrPayload {
            attachment_id: Uuid::new_v4(),
            engine: mistaka_core::ocr::OcrEngineKind::Ocrs,
            lang,
            raw_text: recognized.raw_text,
            blocks: vec![],
            confidence: recognized.confidence,
            captured_at: chrono::Utc::now(),
        };
        serde_json::to_string(&payload)
            .map_err(|e| AppError::Io(format!("OCR payload 序列化失败: {e}")))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn rerun_ocr(
    app: AppHandle,
    state: State<'_, AppState>,
    attachment_id: String,
    lang: Option<String>,
) -> Result<String> {
    let core_for_run = state.core.clone();
    let payload_json = ocr_image(app, state, attachment_id, lang).await?;
    run(move || {
        let payload: mistaka_core::ocr::OcrPayload = serde_json::from_str(&payload_json)
            .map_err(|e| AppError::Validation(format!("OCR payload 解析失败: {e}")))?;
        let draft_json = core_for_run.parse_ocr_draft(&payload_json)?;
        let run = mistaka_core::ocr::OcrRun {
            id: Uuid::new_v4(),
            attachment_id: payload.attachment_id,
            engine: payload.engine,
            lang: payload.lang,
            raw_text: payload.raw_text,
            blocks: payload.blocks,
            confidence: payload.confidence,
            draft_json: Some(draft_json),
            created_at: payload.captured_at,
        };
        core_for_run.append_ocr_run(
            &serde_json::to_string(&run)
                .map_err(|e| AppError::Io(format!("OCR run 序列化失败: {e}")))?,
        )?;
        Ok(payload_json)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn export_data(state: State<'_, AppState>, format: String) -> Result<String> {
    let core = state.core.clone();
    run(move || {
        if format == "csv" {
            core.export_csv()
        } else {
            core.export_json()
        }
    })
    .await
}

/// 用户已显式选择路径后，由 Rust 侧写文件；前端不持有任何文件系统权限。
#[tauri::command(rename_all = "camelCase")]
pub async fn export_to(state: State<'_, AppState>, format: String, target: String) -> Result<()> {
    let core = state.core.clone();
    run(move || {
        let content = if format == "csv" {
            core.export_csv()?
        } else {
            core.export_json()?
        };
        std::fs::write(&target, content).map_err(|e| AppError::Io(e.to_string()))
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn read_attachment(state: State<'_, AppState>, rel_path: String) -> Result<Vec<u8>> {
    let core = state.core.clone();
    run(move || core.read_attachment(&rel_path)).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn add_images(
    state: State<'_, AppState>,
    id: String,
    images: Vec<PendingImage>,
) -> Result<Mistake> {
    let core = state.core.clone();
    run(move || {
        let id = Uuid::parse_str(&id).map_err(|e| AppError::Validation(e.to_string()))?;
        core.add_images(id, images)
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn backup_db(state: State<'_, AppState>, target: String) -> Result<()> {
    let db_path = state.db_path.clone();
    run(move || {
        let repo = mistaka_infra_sqlite::SqliteRepo::open(&db_path)?;
        repo.backup_to(std::path::Path::new(&target))
    })
    .await
}

/// LaTeX 归一化：纯函数契约，无需 AppState，也不访问 IO。
#[tauri::command]
pub fn normalize_latex(latex: String) -> String {
    drafftink_contracts::latex_norm::norm_latex(&latex)
}
