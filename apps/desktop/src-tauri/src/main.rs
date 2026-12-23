#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod report_pdf;

use mistaka_bridge_tauri::AppState;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(AppState::open(&dir)?);
            Ok(())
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
            report_pdf::export_report_pdf,
            mistaka_bridge_tauri::read_attachment,
            mistaka_bridge_tauri::add_images,
            mistaka_bridge_tauri::backup_db,
            mistaka_bridge_tauri::normalize_latex,
        ])
        .run(tauri::generate_context!())
        .expect("Mistaka 启动失败");
}
