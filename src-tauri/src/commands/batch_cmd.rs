use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State, Window};

use crate::engine::inference::remove_background;
use crate::engine::processor::{
    add_padding, auto_trim, refine_ai_result, resize_max_width, save_encoded_image, OutputFormat,
    RemovalMode,
};
use crate::engine::solid_bg::{parse_optional_bg_color, remove_solid_background, SolidBgOptions};
use crate::error::AppError;
use crate::models::manager::{find_model_spec, model_file_path};
use crate::state::AppState;

pub const EVENT_BATCH_PROGRESS: &str = "batch-progress";

const SUPPORTED_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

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
pub struct BatchRequest {
    pub input_paths: Vec<String>,
    pub output_dir: String,
    pub suffix: String,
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
    pub format: OutputFormat,
    pub quality: u8,
    pub background_hex: String,
    pub max_width: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchProgress {
    pub current_file: String,
    pub index: usize,
    pub total: usize,
    pub success: bool,
    pub error: Option<String>,
    pub saved_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchFileError {
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchSummary {
    pub processed: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub total_saved_bytes: i64,
    pub errors: Vec<BatchFileError>,
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect_images_in_dir(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> Result<(), AppError> {
    let entries = std::fs::read_dir(dir)?;
    for entry_res in entries {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                let _ = collect_images_in_dir(&path, true, out);
            }
        } else if path.is_file() && is_supported_image(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn build_unique_output_path(
    input_path: &Path,
    output_dir: &Path,
    suffix: &str,
    format: OutputFormat,
    used_names: &mut HashSet<String>,
) -> PathBuf {
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("image");

    let ext = format.extension();
    let clean_suffix: String = suffix
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();

    let mut candidate_name = format!("{stem}{clean_suffix}.{ext}");
    let mut candidate_path = output_dir.join(&candidate_name);

    // Éviter d'écraser involontairement le fichier source si même dossier + même nom
    if candidate_path == input_path {
        candidate_name = format!("{stem}{clean_suffix}_kuto.{ext}");
        candidate_path = output_dir.join(&candidate_name);
    }

    let mut counter = 2usize;
    while !used_names.insert(candidate_name.to_ascii_lowercase()) {
        candidate_name = format!("{stem}{clean_suffix}_{counter}.{ext}");
        candidate_path = output_dir.join(&candidate_name);
        counter += 1;
    }

    candidate_path
}

#[tauri::command]
pub async fn scan_image_folder(dir_path: String, recursive: bool) -> Result<Vec<String>, AppError> {
    let root = PathBuf::from(&dir_path);
    if !root.is_dir() {
        return Err(AppError::InvalidInput(format!(
            "Dossier introuvable : {dir_path}"
        )));
    }

    tokio::task::spawn_blocking(move || {
        let mut found = Vec::new();
        collect_images_in_dir(&root, recursive, &mut found)?;
        found.sort();
        Ok(found
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|e| AppError::Tauri(format!("Erreur lors du scan du dossier : {e}")))?
}

#[tauri::command]
pub async fn open_output_folder(path: String) -> Result<(), AppError> {
    let target = PathBuf::from(&path);
    if !target.is_dir() {
        return Err(AppError::InvalidInput(format!(
            "Dossier de sortie introuvable : {path}"
        )));
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(AppError::Io)?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(AppError::Io)?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(AppError::Io)?;
    }

    Ok(())
}

#[tauri::command]
pub async fn cancel_batch(state: State<'_, AppState>) -> Result<(), AppError> {
    state.batch_cancel_flag.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn run_batch(
    request: BatchRequest,
    app: AppHandle,
    window: Window,
    state: State<'_, AppState>,
) -> Result<BatchSummary, AppError> {
    if request.input_paths.is_empty() {
        return Err(AppError::InvalidInput(
            "Aucun fichier sélectionné pour le traitement par lots.".to_string(),
        ));
    }

    if request.output_dir.trim().is_empty() {
        return Err(AppError::InvalidInput(
            "Veuillez choisir un dossier de destination.".to_string(),
        ));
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

    let output_dir = PathBuf::from(&request.output_dir);
    std::fs::create_dir_all(&output_dir)?;

    // Réinitialiser le drapeau d'annulation avant le démarrage du lot
    state.batch_cancel_flag.store(false, Ordering::SeqCst);
    let cancel_flag = Arc::clone(&state.batch_cancel_flag);
    let cached_session = Arc::clone(&state.cached_session);

    tokio::task::spawn_blocking(move || {
        let total = request.input_paths.len();
        let mut processed = 0usize;
        let mut failed = 0usize;
        let mut cancelled = false;
        let mut total_saved_bytes: i64 = 0;
        let mut errors: Vec<BatchFileError> = Vec::new();
        let mut used_names: HashSet<String> = HashSet::new();

        for (idx, raw_path) in request.input_paths.iter().enumerate() {
            if cancel_flag.load(Ordering::SeqCst) {
                cancelled = true;
                break;
            }

            let input_path = PathBuf::from(raw_path);
            let display_name = input_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| raw_path.clone());

            let step_result: Result<i64, AppError> = (|| {
                if !input_path.is_file() {
                    return Err(AppError::InvalidInput(format!(
                        "Fichier introuvable : {display_name}"
                    )));
                }

                let original_bytes = std::fs::metadata(&input_path)?.len();
                let img = image::open(&input_path).map_err(|e| {
                    AppError::Image(format!("Image illisible ({e})"))
                })?;

                let mut rgba = if request.remove_background {
                    match request.removal_mode {
                        RemovalMode::Ai => {
                            let (spec, model_path) = model_info
                                .as_ref()
                                .expect("modèle ONNX vérifié avant le lot");
                            let raw = remove_background(&cached_session, spec, model_path, &img)?;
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

                let out_path = build_unique_output_path(
                    &input_path,
                    &output_dir,
                    &request.suffix,
                    request.format,
                    &mut used_names,
                );

                let out_bytes = save_encoded_image(
                    &rgba,
                    &out_path,
                    request.format,
                    request.quality,
                    &request.background_hex,
                )?;

                Ok((original_bytes as i64) - (out_bytes as i64))
            })();

            match step_result {
                Ok(saved_bytes) => {
                    processed += 1;
                    total_saved_bytes += saved_bytes;
                    let _ = window.emit(
                        EVENT_BATCH_PROGRESS,
                        BatchProgress {
                            current_file: raw_path.clone(),
                            index: idx + 1,
                            total,
                            success: true,
                            error: None,
                            saved_bytes,
                        },
                    );
                }
                Err(err) => {
                    let msg = err.to_string();
                    failed += 1;
                    errors.push(BatchFileError {
                        file: display_name,
                        message: msg.clone(),
                    });
                    let _ = window.emit(
                        EVENT_BATCH_PROGRESS,
                        BatchProgress {
                            current_file: raw_path.clone(),
                            index: idx + 1,
                            total,
                            success: false,
                            error: Some(msg),
                            saved_bytes: 0,
                        },
                    );
                }
            }
        }

        Ok(BatchSummary {
            processed,
            failed,
            cancelled,
            total_saved_bytes,
            errors,
        })
    })
    .await
    .map_err(|e| AppError::Tauri(format!("Erreur interne du pipeline Batch : {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_unique_output_path_avoids_overwrite_and_collisions() {
        let mut used = HashSet::new();
        let out_dir = Path::new("/tmp/out");

        let p1 = build_unique_output_path(
            Path::new("/tmp/in/logo.png"),
            out_dir,
            "_clean",
            OutputFormat::Webp,
            &mut used,
        );
        assert_eq!(p1, out_dir.join("logo_clean.webp"));

        // Deuxième fichier portant le même nom dans un autre dossier
        let p2 = build_unique_output_path(
            Path::new("/tmp/other/logo.jpg"),
            out_dir,
            "_clean",
            OutputFormat::Webp,
            &mut used,
        );
        assert_eq!(p2, out_dir.join("logo_clean_2.webp"));

        // Même dossier + suffixe vide + même extension => ne doit jamais écraser la source
        let same_dir_src = out_dir.join("icon.png");
        let p3 = build_unique_output_path(
            &same_dir_src,
            out_dir,
            "",
            OutputFormat::Png,
            &mut used,
        );
        assert_ne!(p3, same_dir_src);
        assert_eq!(p3, out_dir.join("icon_kuto.png"));
    }
}
