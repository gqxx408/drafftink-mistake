#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod report_pdf;

use mistaka_bridge_tauri::AppState;
use tauri::Manager;

fn default_log_path() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("com.mistaka.app");
        if dir.is_dir() {
            return dir.join("startup.log");
        }
    }
    std::env::temp_dir().join("mistaka-startup.log")
}

fn append_log(path: &std::path::Path, message: &str) {
    use std::io::Write;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "[{secs}] {message}");
    }
}

fn main() {
    let panic_log = default_log_path();
    std::panic::set_hook(Box::new(move |info| {
        append_log(&panic_log, &format!("PANIC: {info}"));
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let log = dir.join("startup.log");
            append_log(&log, "startup begin");
            match AppState::open(&dir) {
                Ok(state) => {
                    append_log(&log, "startup ok");
                    app.manage(state);
                    Ok(())
                }
                Err(err) => {
                    append_log(&log, &format!("startup failed: {err}"));
                    Err(err.into())
                }
            }
        })
        // 用完整路径：Tauri 2 的 command 宏被导出到 bridge crate 根部，
        // generate_handler! 会把函数名替换为同路径下的 __cmd__* 宏。
        .invoke_handler(tauri::generate_handler![
            mistaka_bridge_tauri::get_context,
            mistaka_bridge_tauri::create_account,
            mistaka_bridge_tauri::rename_account,
            mistaka_bridge_tauri::delete_account,
            mistaka_bridge_tauri::list_account_terms,
            mistaka_bridge_tauri::create_term,
            mistaka_bridge_tauri::update_term,
            mistaka_bridge_tauri::delete_term,
            mistaka_bridge_tauri::switch_context,
            mistaka_bridge_tauri::list_due,
            mistaka_bridge_tauri::list_mistakes,
            mistaka_bridge_tauri::list_briefs,
            mistaka_bridge_tauri::create_mistake,
            mistaka_bridge_tauri::update_mistake,
            mistaka_bridge_tauri::delete_mistake,
            mistaka_bridge_tauri::set_starred,
            mistaka_bridge_tauri::get_review_state,
            mistaka_bridge_tauri::get_detail,
            mistaka_bridge_tauri::submit_review,
            mistaka_bridge_tauri::submit_review_with_source,
            mistaka_bridge_tauri::judge_answer,
            mistaka_bridge_tauri::list_knowledge_points,
            mistaka_bridge_tauri::create_knowledge_point,
            mistaka_bridge_tauri::update_knowledge_point,
            mistaka_bridge_tauri::delete_knowledge_point,
            mistaka_bridge_tauri::set_mistake_knowledge_points,
            mistaka_bridge_tauri::knowledge_point_stats,
            mistaka_bridge_tauri::get_stats,
            mistaka_bridge_tauri::ocr_self_check,
            mistaka_bridge_tauri::parse_ocr_draft,
            mistaka_bridge_tauri::append_ocr_run,
            mistaka_bridge_tauri::ocr_image,
            mistaka_bridge_tauri::ocr_pending_image,
            mistaka_bridge_tauri::rerun_ocr,
            mistaka_bridge_tauri::export_data,
            mistaka_bridge_tauri::export_to,
            mistaka_bridge_tauri::import_preview,
            mistaka_bridge_tauri::apply_import,
            mistaka_bridge_tauri::personal_report,
            mistaka_bridge_tauri::shadow_compare,
            report_pdf::export_report_pdf,
            mistaka_bridge_tauri::read_attachment,
            mistaka_bridge_tauri::add_images,
            mistaka_bridge_tauri::backup_db,
            mistaka_bridge_tauri::normalize_latex,
        ])
        .run(tauri::generate_context!())
        .expect("Mistaka 启动失败");
}
