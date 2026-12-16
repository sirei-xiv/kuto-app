use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Window};
use tokio::io::AsyncWriteExt;

use crate::error::AppError;
use crate::state::AppState;

pub const EVENT_MODEL_DOWNLOAD_PROGRESS: &str = "model-download-progress";

#[derive(Debug, Clone, Copy)]
pub enum NormalizationMode {
    ImageNet,
    CenteredUnit,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub expected_size_mb: f64,
    pub input_size: u32,
    pub normalization: NormalizationMode,
    pub recommended: bool,
}

pub const MODEL_REGISTRY: &[ModelSpec] = &[
    ModelSpec {
        id: "silueta",
        name: "Silueta",
        description: "Modèle rapide et léger, idéal pour logos, icônes, produits et objets nets sur CPU.",
        filename: "silueta.onnx",
        url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/silueta.onnx",
        expected_size_mb: 43.0,
        input_size: 320,
        normalization: NormalizationMode::ImageNet,
        recommended: true,
    },
    ModelSpec {
        id: "isnet-general-use",
        name: "ISNet General Use",
        description: "Haute précision (1024 px) pour photos complexes, portraits, cheveux et contours fins.",
        filename: "isnet-general-use.onnx",
        url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx",
        expected_size_mb: 170.0,
        input_size: 1024,
        normalization: NormalizationMode::CenteredUnit,
        recommended: false,
    },
];

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub size_mb: f64,
    pub installed: bool,
    pub file_path: Option<String>,
    pub input_size: u32,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelDownloadProgress {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
}

pub fn find_model_spec(model_id: &str) -> Result<&'static ModelSpec, AppError> {
    MODEL_REGISTRY
        .iter()
        .find(|spec| spec.id == model_id)
        .ok_or_else(|| AppError::ModelNotFound(model_id.to_string()))
}

pub fn models_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::Tauri(format!("Impossible de localiser app_data_dir : {e}")))?;
    Ok(base.join("models"))
}

pub fn model_file_path(app: &AppHandle, spec: &ModelSpec) -> Result<PathBuf, AppError> {
    Ok(models_dir(app)?.join(spec.filename))
}

fn build_model_info(app: &AppHandle, spec: &ModelSpec) -> Result<ModelInfo, AppError> {
    let path = model_file_path(app, spec)?;
    let metadata = std::fs::metadata(&path).ok();
    let installed = metadata
        .as_ref()
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false);

    let size_mb = if installed {
        let bytes = metadata.map(|m| m.len()).unwrap_or(0);
        ((bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0
    } else {
        spec.expected_size_mb
    };

    Ok(ModelInfo {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        description: spec.description.to_string(),
        size_mb,
        installed,
        file_path: if installed {
            Some(path.to_string_lossy().to_string())
        } else {
            None
        },
        input_size: spec.input_size,
        recommended: spec.recommended,
    })
}

pub fn list_models_status(app: &AppHandle) -> Result<Vec<ModelInfo>, AppError> {
    let dir = models_dir(app)?;
    if !dir.exists() {
        std::fs::create_dir_all(&dir)?;
    }

    MODEL_REGISTRY
        .iter()
        .map(|spec| build_model_info(app, spec))
        .collect()
}

struct DownloadLockGuard<'a> {
    state: &'a AppState,
    model_id: String,
}

impl<'a> DownloadLockGuard<'a> {
    fn acquire(state: &'a AppState, model_id: &str) -> Result<Self, AppError> {
        let mut set = state
            .downloading_models
            .lock()
            .map_err(|_| AppError::Tauri("Verrou interne de téléchargement corrompu".to_string()))?;

        if !set.insert(model_id.to_string()) {
            return Err(AppError::DownloadInProgress(model_id.to_string()));
        }

        Ok(Self {
            state,
            model_id: model_id.to_string(),
        })
    }
}

impl Drop for DownloadLockGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut set) = self.state.downloading_models.lock() {
            set.remove(&self.model_id);
        }
    }
}

pub async fn download_model_stream(
    app: &AppHandle,
    window: &Window,
    state: &AppState,
    model_id: &str,
) -> Result<ModelInfo, AppError> {
    let spec = find_model_spec(model_id)?;
    let _guard = DownloadLockGuard::acquire(state, model_id)?;

    let dir = models_dir(app)?;
    tokio::fs::create_dir_all(&dir).await?;

    let final_path = dir.join(spec.filename);
    let part_path = dir.join(format!("{}.part", spec.filename));

    let client = reqwest::Client::builder()
        .user_agent("Kuto/0.1.0 (Katorz Lab)")
        .connect_timeout(Duration::from_secs(20))
        .build()?;

    let response = client.get(spec.url).send().await?.error_for_status()?;

    let total_bytes = response
        .content_length()
        .unwrap_or((spec.expected_size_mb * 1024.0 * 1024.0) as u64);

    let _ = window.emit(
        EVENT_MODEL_DOWNLOAD_PROGRESS,
        ModelDownloadProgress {
            model_id: spec.id.to_string(),
            downloaded_bytes: 0,
            total_bytes,
            percent: 0.0,
        },
    );

    let mut file = tokio::fs::File::create(&part_path).await?;
    let mut stream = response.bytes_stream();
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = Instant::now();

    let write_result: Result<(), AppError> = async {
        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res?;
            file.write_all(&chunk).await?;
            downloaded_bytes += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(75) {
                let percent = if total_bytes > 0 {
                    ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(99.9)
                } else {
                    0.0
                };
                let _ = window.emit(
                    EVENT_MODEL_DOWNLOAD_PROGRESS,
                    ModelDownloadProgress {
                        model_id: spec.id.to_string(),
                        downloaded_bytes,
                        total_bytes,
                        percent,
                    },
                );
                last_emit = Instant::now();
            }
        }

        file.flush().await?;
        file.sync_all().await?;
        Ok(())
    }
    .await;

    // Fermer explicitement le descripteur de fichier avant le renommage atomique (requis sous Windows)
    drop(file);

    if let Err(err) = write_result {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(err);
    }

    // Invalider une éventuelle session en cache si le modèle existait déjà
    state.invalidate_session(spec.id);

    if final_path.exists() {
        let _ = tokio::fs::remove_file(&final_path).await;
    }
    tokio::fs::rename(&part_path, &final_path).await?;

    let _ = window.emit(
        EVENT_MODEL_DOWNLOAD_PROGRESS,
        ModelDownloadProgress {
            model_id: spec.id.to_string(),
            downloaded_bytes,
            total_bytes: downloaded_bytes.max(total_bytes),
            percent: 100.0,
        },
    );

    build_model_info(app, spec)
}

pub async fn delete_model_file(
    app: &AppHandle,
    state: &AppState,
    model_id: &str,
) -> Result<(), AppError> {
    let spec = find_model_spec(model_id)?;

    // Libérer la session ONNX en cache si ce modèle est actuellement chargé
    state.invalidate_session(spec.id);

    let dir = models_dir(app)?;
    let final_path = dir.join(spec.filename);
    let part_path = dir.join(format!("{}.part", spec.filename));

    if final_path.exists() {
        tokio::fs::remove_file(&final_path).await?;
    }
    if part_path.exists() {
        let _ = tokio::fs::remove_file(&part_path).await;
    }

    Ok(())
}
