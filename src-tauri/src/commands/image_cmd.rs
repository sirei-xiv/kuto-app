use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::engine::inference::remove_background;
use crate::engine::processor::{
    add_padding, auto_trim, resize_max_width, save_encoded_image, OutputFormat,
};
use crate::error::AppError;
use crate::models::manager::{find_model_spec, model_file_path};
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct ProcessImageRequest {
    pub input_path: String,
    pub remove_background: bool,
    pub model_id: String,
    pub auto_trim: bool,
    pub alpha_threshold: u8,
    pub padding: u32,
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessImageResult {
    pub preview_path: String,
    pub width: u32,
    pub height: u32,
    pub original_width: u32,
    pub original_height: u32,
    pub original_bytes: u64,
    pub estimated_bytes: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExportImageRequest {
    pub source_path: String,
    pub output_path: String,
    pub format: OutputFormat,
    pub quality: u8,
    pub background_hex: String,
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportResult {
    pub output_path: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
}

fn previews_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let base = app
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::Tauri(format!("Impossible de localiser app_cache_dir : {e}")))?;
    Ok(base.join("previews"))
}

fn prune_old_previews(dir: &Path, max_keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(UNIX_EPOCH);
            Some((modified, path))
        })
        .collect();

    if files.len() <= max_keep {
        return;
    }

    files.sort_by_key(|(modified, _)| *modified);
    let to_remove = files.len().saturating_sub(max_keep);
    for (_, path) in files.into_iter().take(to_remove) {
        let _ = std::fs::remove_file(path);
    }
}

#[tauri::command]
pub async fn process_single_image(
    request: ProcessImageRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProcessImageResult, AppError> {
    let input_path = PathBuf::from(&request.input_path);
    if !input_path.is_file() {
        return Err(AppError::InvalidInput(format!(
            "Fichier source introuvable : {}",
            request.input_path
        )));
    }

    let model_info = if request.remove_background {
        let spec = find_model_spec(&request.model_id)?;
        let path = model_file_path(&app, spec)?;
        if !path.is_file() {
            return Err(AppError::ModelNotInstalled(spec.id.to_string()));
        }
        Some((spec, path))
    } else {
        None
    };

    let preview_dir = previews_dir(&app)?;
    let cached_session = Arc::clone(&state.cached_session);

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let original_bytes = std::fs::metadata(&input_path)?.len();

        let img = image::open(&input_path).map_err(|e| {
            AppError::Image(format!(
                "Format d'image invalide ou fichier corrompu ({e}). Formats acceptés : PNG, JPG, WebP."
            ))
        })?;

        let (original_width, original_height) = (img.width(), img.height());

        let mut rgba = if let Some((spec, model_path)) = model_info {
            remove_background(&cached_session, spec, &model_path, &img)?
        } else {
            img.to_rgba8()
        };

        if request.auto_trim {
            rgba = auto_trim(&rgba, request.alpha_threshold);
        }

        if request.padding > 0 {
            rgba = add_padding(&rgba, request.padding);
        }

        if request.max_width.is_some() {
            rgba = resize_max_width(&rgba, request.max_width);
        }

        std::fs::create_dir_all(&preview_dir)?;
        prune_old_previews(&preview_dir, 12);

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let preview_path = preview_dir.join(format!("kuto_preview_{stamp}.png"));

        let estimated_bytes =
            save_encoded_image(&rgba, &preview_path, OutputFormat::Png, 100, "#FFFFFF")?;

        let (width, height) = rgba.dimensions();
        let duration_ms = started.elapsed().as_millis() as u64;

        Ok(ProcessImageResult {
            preview_path: preview_path.to_string_lossy().to_string(),
            width,
            height,
            original_width,
            original_height,
            original_bytes,
            estimated_bytes,
            duration_ms,
        })
    })
    .await
    .map_err(|e| AppError::Tauri(format!("Erreur interne du thread de traitement : {e}")))?
}

#[tauri::command]
pub async fn export_image(request: ExportImageRequest) -> Result<ExportResult, AppError> {
    let source_path = PathBuf::from(&request.source_path);
    if !source_path.is_file() {
        return Err(AppError::InvalidInput(format!(
            "Image à exporter introuvable : {}",
            request.source_path
        )));
    }

    if request.output_path.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "Le chemin de destination est vide.".to_string(),
        ));
    }

    let output_path = PathBuf::from(&request.output_path);

    tokio::task::spawn_blocking(move || {
        let img = image::open(&source_path).map_err(|e| {
            AppError::Image(format!("Impossible de lire l'image à exporter : {e}"))
        })?;

        let mut rgba = img.to_rgba8();
        if request.max_width.is_some() {
            rgba = resize_max_width(&rgba, request.max_width);
        }

        let size_bytes = save_encoded_image(
            &rgba,
            &output_path,
            request.format,
            request.quality,
            &request.background_hex,
        )?;
        let (width, height) = rgba.dimensions();

        Ok(ExportResult {
            output_path: output_path.to_string_lossy().to_string(),
            size_bytes,
            width,
            height,
        })
    })
    .await
    .map_err(|e| AppError::Tauri(format!("Erreur interne du thread d'export : {e}")))?
}
