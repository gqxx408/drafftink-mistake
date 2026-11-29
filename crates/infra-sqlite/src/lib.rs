//! mistaka-infra-sqlite：迁移 / Repository / 附件目录。
//! 只读 core 定义的 Port，不反向污染 core。

pub mod account_repo;
pub mod attachment;
pub mod db;
pub mod repo;

use std::{path::Path, sync::Arc};

use mistaka_core::{ports::SystemClock, AppCore, Result};

pub use attachment::FsAttachmentStore;
pub use repo::SqliteRepo;

/// 唯一允许的组装入口：路径一律由宿主传入。
pub fn open_core(db_path: &Path, data_dir: &Path) -> Result<AppCore> {
    let repo = Arc::new(SqliteRepo::open(db_path)?);
    let accounts = repo.clone();
    let store = Arc::new(FsAttachmentStore::new(data_dir)?);
    let ocr_runs = repo.clone();
    Ok(AppCore::new(
        repo,
        accounts,
        store,
        Arc::new(SystemClock),
        ocr_runs,
    ))
}
