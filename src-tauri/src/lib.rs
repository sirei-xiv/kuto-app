pub mod commands;
pub mod engine;
pub mod error;
pub mod models;
pub mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            commands::models_cmd::get_models_status,
            commands::models_cmd::download_model,
            commands::models_cmd::delete_model,
            commands::image_cmd::process_single_image,
            commands::image_cmd::export_image,
            commands::batch_cmd::run_batch,
            commands::batch_cmd::cancel_batch,
            commands::batch_cmd::scan_image_folder,
            commands::batch_cmd::open_output_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kuto application");
}
