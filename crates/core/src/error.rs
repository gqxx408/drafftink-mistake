//! 统一错误模型：Tauri 与 UniFFI 共享同一套 code。

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "code", content = "message", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    #[error("未找到该错题")]
    NotFound,
    #[error("字段校验失败: {0}")]
    Validation(String),
    #[error("数据库错误: {0}")]
    Database(String),
    #[error("文件错误: {0}")]
    Io(String),
}

impl AppError {
    /// 稳定错误码，供前端 / Kotlin 分支处理。
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "NOT_FOUND",
            Self::Validation(_) => "VALIDATION",
            Self::Database(_) => "DATABASE",
            Self::Io(_) => "IO",
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
