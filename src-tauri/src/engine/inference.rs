use std::path::Path;
use std::sync::{Arc, Mutex};

use image::imageops::FilterType;
use image::{DynamicImage, GrayImage, RgbaImage};
use ndarray::Array4;
use ort::environment::Environment;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;

use crate::error::AppError;
use crate::models::manager::{ModelSpec, NormalizationMode};
use crate::state::CachedSession;

static ORT_ENV: Mutex<Option<Environment>> = Mutex::new(None);

fn get_or_init_environment() -> Result<Environment, AppError> {
    let mut guard = ORT_ENV
        .lock()
        .map_err(|_| AppError::Inference("Verrou d'environnement ONNX corrompu.".to_string()))?;

    if let Some(env) = guard.as_ref() {
        return Ok(env.clone());
    }

    let env = ort::init()
        .with_name("kuto")
        .with_telemetry(false)
        .build()
        .map_err(|e| AppError::Inference(format!("Échec d'initialisation ONNX Runtime : {e}")))?;

    *guard = Some(env.clone());
    Ok(env)
}

fn preferred_cpu_threads() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get().clamp(1, 4))
        .unwrap_or(2)
}

fn load_session(model_path: &Path) -> Result<Session, AppError> {
    if !model_path.is_file() {
        return Err(AppError::ModelNotInstalled(
            model_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "modèle".to_string()),
        ));
    }

    let env = get_or_init_environment()?;
    let threads = preferred_cpu_threads();

    Session::builder(&env)
        .map_err(|e| AppError::Inference(format!("Création de session ONNX impossible : {e}")))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| AppError::Inference(format!("Option d'optimisation ONNX invalide : {e}")))?
        .with_intra_threads(threads)
        .map_err(|e| AppError::Inference(format!("Configuration des threads CPU impossible : {e}")))?
        .commit_from_file(model_path)
        .map_err(|e| AppError::Inference(format!("Chargement du modèle ONNX impossible : {e}")))
}

fn preprocess_to_tensor(img: &DynamicImage, spec: &ModelSpec) -> Array4<f32> {
    let target = spec.input_size;
    let resized = img.resize_exact(target, target, FilterType::Triangle);
    let rgb = resized.to_rgb8();

    let w = target as usize;
    let h = target as usize;
    let mut tensor = Array4::<f32>::zeros((1, 3, h, w));

    match spec.normalization {
        NormalizationMode::ImageNet => {
            const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
            const STD: [f32; 3] = [0.229, 0.224, 0.225];

            for (x, y, pixel) in rgb.enumerate_pixels() {
                let xi = x as usize;
                let yi = y as usize;
                tensor[[0, 0, yi, xi]] = (pixel[0] as f32 / 255.0 - MEAN[0]) / STD[0];
                tensor[[0, 1, yi, xi]] = (pixel[1] as f32 / 255.0 - MEAN[1]) / STD[1];
                tensor[[0, 2, yi, xi]] = (pixel[2] as f32 / 255.0 - MEAN[2]) / STD[2];
            }
        }
        NormalizationMode::CenteredUnit => {
            for (x, y, pixel) in rgb.enumerate_pixels() {
                let xi = x as usize;
                let yi = y as usize;
                tensor[[0, 0, yi, xi]] = pixel[0] as f32 / 255.0 - 0.5;
                tensor[[0, 1, yi, xi]] = pixel[1] as f32 / 255.0 - 0.5;
                tensor[[0, 2, yi, xi]] = pixel[2] as f32 / 255.0 - 0.5;
            }
        }
    }

    tensor
}

fn postprocess_mask(
    shape: &[i64],
    data: &[f32],
    orig_w: u32,
    orig_h: u32,
) -> Result<GrayImage, AppError> {
    if shape.len() < 2 {
        return Err(AppError::Inference(format!(
            "Forme de tenseur de sortie inattendue : {shape:?}"
        )));
    }

    let mask_h = shape[shape.len() - 2];
    let mask_w = shape[shape.len() - 1];
    if mask_h <= 0 || mask_w <= 0 {
        return Err(AppError::Inference(format!(
            "Dimensions de masque ONNX invalides : {mask_w}x{mask_h}"
        )));
    }

    let mask_w_u32 = mask_w as u32;
    let mask_h_u32 = mask_h as u32;
    let plane_len = (mask_w as usize).saturating_mul(mask_h as usize);
    if data.len() < plane_len {
        return Err(AppError::Inference(
            "Le tenseur de sortie ONNX contient moins de valeurs qu'attendu.".to_string(),
        ));
    }

    let plane = &data[..plane_len];

    let mut min_val = f32::INFINITY;
    let mut max_val = f32::NEG_INFINITY;
    for &v in plane {
        if v.is_finite() {
            if v < min_val {
                min_val = v;
            }
            if v > max_val {
                max_val = v;
            }
        }
    }

    let range = max_val - min_val;
    let mut mask_bytes = Vec::with_capacity(plane_len);
    if range > 1e-6 && range.is_finite() {
        for &v in plane {
            let norm = if v.is_finite() {
                ((v - min_val) / range).clamp(0.0, 1.0)
            } else {
                0.0
            };
            mask_bytes.push((norm * 255.0).round() as u8);
        }
    } else {
        mask_bytes.resize(plane_len, 0);
    }

    let small_mask = GrayImage::from_raw(mask_w_u32, mask_h_u32, mask_bytes).ok_or_else(|| {
        AppError::Inference("Impossible de construire l'image de masque alpha.".to_string())
    })?;

    if mask_w_u32 == orig_w && mask_h_u32 == orig_h {
        Ok(small_mask)
    } else {
        Ok(image::imageops::resize(
            &small_mask,
            orig_w,
            orig_h,
            FilterType::CatmullRom,
        ))
    }
}

fn apply_mask_to_rgba(original: &RgbaImage, mask: &GrayImage) -> RgbaImage {
    let mut output = original.clone();
    for (x, y, pixel) in output.enumerate_pixels_mut() {
        let mask_alpha = mask.get_pixel(x, y)[0] as u16;
        let orig_alpha = pixel[3] as u16;
        let alpha = ((orig_alpha * mask_alpha + 127) / 255) as u8;
        if alpha == 0 {
            *pixel = image::Rgba([0, 0, 0, 0]);
        } else {
            pixel[3] = alpha;
        }
    }
    output
}

pub fn remove_background(
    cached_session: &Arc<Mutex<Option<CachedSession>>>,
    spec: &ModelSpec,
    model_path: &Path,
    img: &DynamicImage,
) -> Result<RgbaImage, AppError> {
    let orig_rgba = img.to_rgba8();
    let (orig_w, orig_h) = orig_rgba.dimensions();
    let input_tensor = preprocess_to_tensor(img, spec);

    // Exécution de la session ONNX (mise en cache par model_id)
    let (out_shape, out_data) = {
        let mut guard = cached_session.lock().map_err(|_| {
            AppError::Inference("Verrou du cache de session ONNX corrompu.".to_string())
        })?;

        let needs_reload = match guard.as_ref() {
            Some(cached) => cached.model_id != spec.id,
            None => true,
        };

        if needs_reload {
            // Libérer d'abord l'ancienne session pour limiter l'empreinte RAM (cible 16 Go)
            *guard = None;
            let session = load_session(model_path)?;
            *guard = Some(CachedSession {
                model_id: spec.id.to_string(),
                session,
            });
        }

        let session = &mut guard
            .as_mut()
            .expect("session ONNX nouvellement chargée")
            .session;

        let input_ref = TensorRef::from_array_view(&input_tensor).map_err(|e| {
            AppError::Inference(format!("Création du tenseur d'entrée impossible : {e}"))
        })?;

        let outputs = session
            .run(ort::inputs![input_ref])
            .map_err(|e| AppError::Inference(format!("Échec de l'inférence ONNX : {e}")))?;

        if outputs.len() == 0 {
            return Err(AppError::Inference(
                "Le modèle ONNX n'a retourné aucune sortie.".to_string(),
            ));
        }

        let (shape, slice) = outputs[0].try_extract_tensor::<f32>().map_err(|e| {
            AppError::Inference(format!("Extraction du tenseur de sortie impossible : {e}"))
        })?;

        (shape.to_vec(), slice.to_vec())
    };

    let mask = postprocess_mask(&out_shape, &out_data, orig_w, orig_h)?;
    Ok(apply_mask_to_rgba(&orig_rgba, &mask))
}
