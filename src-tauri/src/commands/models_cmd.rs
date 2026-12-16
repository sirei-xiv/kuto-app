use tauri::{AppHandle, State, Window};

use crate::error::AppError;
use crate::models::manager::{
    delete_model_file, download_model_stream, list_models_status, ModelInfo,
};
use crate::state::AppState;

#[tauri::command]
pub async fn get_models_status(app: AppHandle) -> Result<Vec<ModelInfo>, AppError> {
    list_models_status(&app)
}

#[tauri::command]
pub async fn download_model(
    model_id: String,
    app: AppHandle,
    window: Window,
    state: State<'_, AppState>,
) -> Result<ModelInfo, AppError> {
    download_model_stream(&app, &window, &state, &model_id).await
}

#[tauri::command]
pub async fn delete_model(
    model_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    delete_model_file(&app, &state, &model_id).await
}
