//! Tauri 翻译层：只做 DTO 透传、错误映射与阻塞调度，不写业务规则。

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use tauri::{async_runtime::spawn_blocking, State};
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
