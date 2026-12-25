//! mistaka-core：纯 Rust 业务逻辑，不依赖任何 UI / 平台 SDK / 数据库驱动。
//! 与桥接层的契约见 docs/architecture.md。

pub mod error;
pub mod export;
pub mod fsrs;
pub mod import;
pub mod model;
pub mod ocr;
pub mod ports;
pub mod report;
pub mod service;
pub mod srs;
pub mod stats;

pub use drafftink_contracts::answer_judge as answer;
pub use drafftink_contracts::{
    infer_answer_kind, judge_answer, AnswerKind, AnswerVerdict, GradeSource,
};
pub use error::{AppError, Result};
pub use model::PersonalReport;
pub use service::AppCore;
