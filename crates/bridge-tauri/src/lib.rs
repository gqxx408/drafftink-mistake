//! Tauri 翻译层：只做 DTO 透传、错误映射与阻塞调度，不写业务规则。
//! 命令放在子模块中：Tauri 2 的 #[tauri::command] 会 #[macro_export]，
//! 若直接定义在 crate 根，Rust 1.99 会把同名宏视为重复定义。

pub mod commands;
pub mod ocr_engine_pc;

pub use commands::*;
