use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::engine::inference::remove_background;
use crate::engine::processor::{
    add_padding, auto_trim, refine_ai_result, resize_max_width, save_encoded_image, OutputFormat,
    RemovalMode,
};
use crate::engine::solid_bg::{parse_optional_bg_color, remove_solid_background, SolidBgOptions};
use crate::error::AppError;
use crate::models::manager::{find_model_spec, model_file_path};
use crate::state::AppState;

fn default_model_id() -> String {
    "silueta".to_string()
}

fn default_mask_sharpness() -> u8 {
    35
}

fn default_tolerance() -> u8 {
    22
}

fn default_smoothness() -> u8 {
    12
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProcessImageRequest {
    pub input_path: String,
    pub remove_background: bool,
    #[serde(default)]
    pub removal_mode: RemovalMode,
    #[serde(default = "default_model_id")]
    pub model_id: String,
    #[serde(default = "default_mask_sharpness")]
    pub mask_sharpness: u8,
    #[serde(default)]
    pub edge_erode: u8,
    #[serde(default)]
    pub bg_color: Option<String>,
    #[serde(default = "default_tolerance")]
    pub tolerance: u8,
    #[serde(default = "default_smoothness")]
    pub smoothness: u8,
    #[serde(default = "default_true")]
    pub remove_inner_holes: bool,
    #[serde(default = "default_true")]
    pub decontaminate_edges: bool,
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

    let model_info = if request.remove_background && request.removal_mode == RemovalMode::Ai {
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

        let mut rgba = if request.remove_background {
            match request.removal_mode {
                RemovalMode::Ai => {
                    let (spec, model_path) =
                        model_info.expect("modèle ONNX vérifié avant le lancement");
                    let raw = remove_background(&cached_session, spec, &model_path, &img)?;
                    refine_ai_result(
                        raw,
                        request.mask_sharpness,
                        request.edge_erode,
                        request.decontaminate_edges,
                    )
                }
                RemovalMode::SolidBg => {
                    let options = SolidBgOptions {
                        bg_color: parse_optional_bg_color(request.bg_color.as_deref()),
                        tolerance: request.tolerance,
                        smoothness: request.smoothness,
                        remove_inner_holes: request.remove_inner_holes,
                        decontaminate_edges: request.decontaminate_edges,
                    };
                    remove_solid_background(&img.to_rgba8(), &options)
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_image_request_serde_defaults_backward_compatible() {
        let legacy_json = r#"{
            "input_path": "logo.png",
            "remove_background": true,
            "model_id": "silueta",
            "auto_trim": false,
            "alpha_threshold": 10,
            "padding": 0,
            "max_width": null
        }"#;
        let req: ProcessImageRequest = serde_json::from_str(legacy_json).expect("valid legacy JSON");
        assert_eq!(req.removal_mode, RemovalMode::Ai);
        assert_eq!(req.mask_sharpness, 35);
        assert_eq!(req.edge_erode, 0);
        assert_eq!(req.bg_color, None);
        assert_eq!(req.tolerance, 22);
        assert_eq!(req.smoothness, 12);
        assert!(req.remove_inner_holes);
        assert!(req.decontaminate_edges);

        let solid_json = r##"{
            "input_path": "logo.png",
            "remove_background": true,
            "removal_mode": "solid_bg",
            "bg_color": "#FFFFFF",
            "tolerance": 18,
            "smoothness": 8,
            "remove_inner_holes": false,
            "decontaminate_edges": true,
            "auto_trim": true,
            "alpha_threshold": 10,
            "padding": 16,
            "max_width": null
        }"##;
        let solid_req: ProcessImageRequest =
            serde_json::from_str(solid_json).expect("valid solid_bg JSON");
        assert_eq!(solid_req.removal_mode, RemovalMode::SolidBg);
        assert_eq!(solid_req.bg_color.as_deref(), Some("#FFFFFF"));
        assert_eq!(solid_req.tolerance, 18);
        assert_eq!(solid_req.smoothness, 8);
        assert!(!solid_req.remove_inner_holes);
        assert!(solid_req.decontaminate_edges);
    }
}
