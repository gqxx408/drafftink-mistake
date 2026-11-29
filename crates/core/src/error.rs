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

impl AppError {
    /// 稳定错误码，供前端 / Kotlin 分支处理。
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "NOT_FOUND",
            Self::Validation(_) => "VALIDATION",
            Self::Database(_) => "DATABASE",
            Self::Io(_) => "IO",
            Self::OcrEngineUnavailable => "OCR_ENGINE_UNAVAILABLE",
            Self::ImageDecodeFailed(_) => "IMAGE_DECODE_FAILED",
            Self::OcrLowConfidence(_) => "OCR_LOW_CONFIDENCE",
            Self::OcrModelNotPacked(_) => "OCR_MODEL_NOT_PACKED",
            Self::OcrCancelled => "OCR_CANCELLED",
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
