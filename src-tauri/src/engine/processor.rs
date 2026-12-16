use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, GenericImage, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalMode {
    #[default]
    Ai,
    SolidBg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Png,
    Webp,
    Jpg,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Jpg => "jpg",
        }
    }
}

/// Resserre progressivement la courbe alpha (clipping doux des basses valeurs vers 0
/// et des hautes valeurs vers 255) pour supprimer le voile gris/semi-transparent autour du sujet.
pub fn sharpen_alpha_mask(img: &mut RgbaImage, mask_sharpness: u8) {
    let sharpness = mask_sharpness.min(100);
    if sharpness == 0 {
        return;
    }

    let s = sharpness as f32 / 100.0;
    let low = s * 0.42;
    let high = 1.0 - s * 0.42;
    let span = (high - low).max(1e-4);

    let mut lut = [0u8; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        let af = i as f32 / 255.0;
        let remapped = ((af - low) / span).clamp(0.0, 1.0);
        *slot = (remapped * 255.0).round() as u8;
    }

    for pixel in img.pixels_mut() {
        let new_a = lut[pixel[3] as usize];
        if new_a == 0 {
            *pixel = Rgba([0, 0, 0, 0]);
        } else {
            pixel[3] = new_a;
        }
    }
}

/// Érosion morphologique séparable (filtre minimum horizontal puis vertical) sur le canal alpha
/// avec rayon `edge_erode` (`0..=3` px) pour grignoter une éventuelle frange résiduelle.
pub fn erode_alpha(img: &mut RgbaImage, edge_erode: u8) {
    let radius = edge_erode.min(3) as usize;
    let (width, height) = img.dimensions();
    if radius == 0 || width == 0 || height == 0 {
        return;
    }

    let w = width as usize;
    let h = height as usize;
    let raw = img.as_raw();

    // Passe 1 : minimum horizontal
    let mut horiz = vec![0u8; w * h];
    for y in 0..h {
        let row_px = y * w;
        for x in 0..w {
            let x_start = x.saturating_sub(radius);
            let x_end = (x + radius).min(w - 1);
            let mut min_a = 255u8;
            for kx in x_start..=x_end {
                let a = raw[(row_px + kx) * 4 + 3];
                if a < min_a {
                    min_a = a;
                    if min_a == 0 {
                        break;
                    }
                }
            }
            horiz[row_px + x] = min_a;
        }
    }

    // Passe 2 : minimum vertical + nettoyage RGB sur alpha == 0
    let out_raw = img.as_mut();
    for y in 0..h {
        let y_start = y.saturating_sub(radius);
        let y_end = (y + radius).min(h - 1);
        let row_px = y * w;
        for x in 0..w {
            let mut min_a = 255u8;
            for ky in y_start..=y_end {
                let a = horiz[ky * w + x];
                if a < min_a {
                    min_a = a;
                    if min_a == 0 {
                        break;
                    }
                }
            }
            let base = (row_px + x) * 4;
            if min_a == 0 {
                out_raw[base] = 0;
                out_raw[base + 1] = 0;
                out_raw[base + 2] = 0;
                out_raw[base + 3] = 0;
            } else {
                out_raw[base + 3] = min_a;
            }
        }
    }
}

/// Décontamination rapide des couleurs de bordure après inférence IA ONNX :
/// - Met RGB à `(0, 0, 0)` sur tous les pixels totalement transparents (`alpha == 0`).
/// - Si `enabled`, remplace/mélange le RGB des pixels semi-transparents (`1 <= alpha < 245`)
///   vers la couleur moyenne pondérée des pixels opaques (`alpha >= 245`) dans un rayon de 4 px.
pub fn decontaminate_ai_edges(img: &mut RgbaImage, enabled: bool) {
    const RADIUS: usize = 4;
    const OPAQUE_THRESHOLD: u8 = 245;
    const FULL_REPLACE_UNTIL: f32 = 180.0;

    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return;
    }

    if !enabled {
        for pixel in img.pixels_mut() {
            if pixel[3] == 0 {
                *pixel = Rgba([0, 0, 0, 0]);
            }
        }
        return;
    }

    let w = width as usize;
    let h = height as usize;
    let mut updates: Vec<(usize, [u8; 3])> = Vec::new();

    {
        let raw = img.as_raw();
        for y in 0..h {
            let y_min = y.saturating_sub(RADIUS);
            let y_max = (y + RADIUS).min(h - 1);
            let row_px = y * w;

            for x in 0..w {
                let base = (row_px + x) * 4;
                let alpha = raw[base + 3];
                if alpha == 0 || alpha >= OPAQUE_THRESHOLD {
                    continue;
                }

                let x_min = x.saturating_sub(RADIUS);
                let x_max = (x + RADIUS).min(w - 1);

                let mut sum_r = 0u32;
                let mut sum_g = 0u32;
                let mut sum_b = 0u32;
                let mut weight_sum = 0u32;

                for ny in y_min..=y_max {
                    let dy = ny.abs_diff(y);
                    let n_row = ny * w;
                    for nx in x_min..=x_max {
                        let nbase = (n_row + nx) * 4;
                        if raw[nbase + 3] >= OPAQUE_THRESHOLD {
                            let dx = nx.abs_diff(x);
                            let weight = (RADIUS + 1 - dx.max(dy)) as u32;
                            sum_r += raw[nbase] as u32 * weight;
                            sum_g += raw[nbase + 1] as u32 * weight;
                            sum_b += raw[nbase + 2] as u32 * weight;
                            weight_sum += weight;
                        }
                    }
                }

                if weight_sum > 0 {
                    let clean_r = (sum_r + weight_sum / 2) / weight_sum;
                    let clean_g = (sum_g + weight_sum / 2) / weight_sum;
                    let clean_b = (sum_b + weight_sum / 2) / weight_sum;

                    let af = alpha as f32;
                    let blend = if af <= FULL_REPLACE_UNTIL {
                        1.0
                    } else {
                        ((OPAQUE_THRESHOLD as f32 - af)
                            / (OPAQUE_THRESHOLD as f32 - FULL_REPLACE_UNTIL))
                            .clamp(0.0, 1.0)
                    };
                    let inv = 1.0 - blend;

                    let new_r = (raw[base] as f32 * inv + clean_r as f32 * blend)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let new_g = (raw[base + 1] as f32 * inv + clean_g as f32 * blend)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let new_b = (raw[base + 2] as f32 * inv + clean_b as f32 * blend)
                        .round()
                        .clamp(0.0, 255.0) as u8;

                    updates.push((base, [new_r, new_g, new_b]));
                }
            }
        }
    }

    let out_raw = img.as_mut();
    for chunk in out_raw.chunks_exact_mut(4) {
        if chunk[3] == 0 {
            chunk[0] = 0;
            chunk[1] = 0;
            chunk[2] = 0;
        }
    }
    for (base, rgb) in updates {
        out_raw[base] = rgb[0];
        out_raw[base + 1] = rgb[1];
        out_raw[base + 2] = rgb[2];
    }
}

/// Chaîne le post-traitement complet après inférence IA ONNX :
/// Netteté du masque -> Érosion fine des bords -> Décontamination anti-halo.
pub fn refine_ai_result(
    mut img: RgbaImage,
    mask_sharpness: u8,
    edge_erode: u8,
    decontaminate_edges: bool,
) -> RgbaImage {
    sharpen_alpha_mask(&mut img, mask_sharpness);
    erode_alpha(&mut img, edge_erode);
    decontaminate_ai_edges(&mut img, decontaminate_edges);
    img
}

/// Rognage automatique autour de la boîte englobante des pixels dont `alpha > alpha_threshold`.
/// Si aucun pixel ne dépasse le seuil, retourne une copie inchangée pour éviter une image vide.
pub fn auto_trim(img: &RgbaImage, alpha_threshold: u8) -> RgbaImage {
    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return img.clone();
    }

    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for (x, y, pixel) in img.enumerate_pixels() {
        if pixel[3] > alpha_threshold {
            found = true;
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }

    if !found {
        return img.clone();
    }

    let crop_w = max_x - min_x + 1;
    let crop_h = max_y - min_y + 1;
    image::imageops::crop_imm(img, min_x, min_y, crop_w, crop_h).to_image()
}

/// Ajoute une marge transparente uniforme (`padding` px de chaque côté) autour de l'image.
pub fn add_padding(img: &RgbaImage, padding: u32) -> RgbaImage {
    if padding == 0 {
        return img.clone();
    }

    let pad = padding.min(512);
    let (width, height) = img.dimensions();
    let new_w = width.saturating_add(pad.saturating_mul(2));
    let new_h = height.saturating_add(pad.saturating_mul(2));

    let mut canvas = RgbaImage::from_pixel(new_w, new_h, Rgba([0, 0, 0, 0]));
    let _ = canvas.copy_from(img, pad, pad);
    canvas
}

/// Redimensionne l'image vers `max_width` en conservant strictement le ratio d'aspect,
/// sans jamais agrandir une image déjà plus petite.
pub fn resize_max_width(img: &RgbaImage, max_width: Option<u32>) -> RgbaImage {
    let Some(target_w) = max_width else {
        return img.clone();
    };

    let (orig_w, orig_h) = img.dimensions();
    if target_w == 0 || orig_w == 0 || orig_h == 0 || orig_w <= target_w {
        return img.clone();
    }

    let ratio = target_w as f64 / orig_w as f64;
    let target_h = ((orig_h as f64) * ratio).round().max(1.0) as u32;
    image::imageops::resize(img, target_w, target_h, FilterType::Lanczos3)
}

/// Tente de parser une couleur hexadécimale `#RRGGBB` ou `#RGB`.
pub fn try_parse_hex_rgb(hex: &str) -> Option<[u8; 3]> {
    let clean = hex.trim().trim_start_matches('#');
    match clean.len() {
        6 => {
            let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
            let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
            let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
            Some([r, g, b])
        }
        3 => {
            let chars: Vec<char> = clean.chars().collect();
            let r = u8::from_str_radix(&format!("{0}{0}", chars[0]), 16).ok()?;
            let g = u8::from_str_radix(&format!("{0}{0}", chars[1]), 16).ok()?;
            let b = u8::from_str_radix(&format!("{0}{0}", chars[2]), 16).ok()?;
            Some([r, g, b])
        }
        _ => None,
    }
}

/// Parse une couleur hexadécimale `#RRGGBB` ou `#RGB`. Retourne blanc par défaut si invalide.
pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    try_parse_hex_rgb(hex).unwrap_or([255, 255, 255])
}

/// Aplatit une image RGBA sur un fond opaque RGB (utile pour l'export JPEG).
pub fn flatten_rgba_to_rgb(img: &RgbaImage, bg: [u8; 3]) -> RgbImage {
    let (width, height) = img.dimensions();
    let mut rgb = RgbImage::new(width, height);

    for (x, y, pixel) in img.enumerate_pixels() {
        let a = pixel[3] as u16;
        let inv_a = 255 - a;
        let r = ((pixel[0] as u16 * a + bg[0] as u16 * inv_a + 127) / 255) as u8;
        let g = ((pixel[1] as u16 * a + bg[1] as u16 * inv_a + 127) / 255) as u8;
        let b = ((pixel[2] as u16 * a + bg[2] as u16 * inv_a + 127) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([r, g, b]));
    }

    rgb
}

/// Quantifie doucement les canaux couleur lorsque la qualité WebP est inférieure à 98
/// afin de réduire efficacement le poids avec l'encodeur VP8L pur Rust tout en conservant la transparence.
fn quantize_rgba_for_webp(img: &RgbaImage, quality: u8) -> RgbaImage {
    let q = quality.clamp(1, 100);
    if q >= 98 {
        return img.clone();
    }

    // Pas de quantification progressif entre 2 (haute qualité) et 48 (compression forte)
    let step = (((100 - q) as f32 / 100.0).powf(1.45) * 48.0).round().max(2.0) as u16;
    let alpha_step = (step / 2).max(1);

    let mut out = img.clone();
    for pixel in out.pixels_mut() {
        let a = pixel[3];
        if a == 0 {
            // Mettre RGB à zéro sur les pixels totalement transparents améliore fortement la compression
            *pixel = Rgba([0, 0, 0, 0]);
            continue;
        }

        for ch in 0..3 {
            let v = pixel[ch] as u16;
            let snapped = ((v + step / 2) / step) * step;
            pixel[ch] = snapped.min(255) as u8;
        }

        if a < 255 {
            let av = a as u16;
            let snapped_a = ((av + alpha_step / 2) / alpha_step) * alpha_step;
            pixel[3] = snapped_a.clamp(1, 254) as u8;
        }
    }

    out
}

pub fn encode_image(
    img: &RgbaImage,
    format: OutputFormat,
    quality: u8,
    background_hex: &str,
) -> Result<Vec<u8>, AppError> {
    let (width, height) = img.dimensions();
    let mut buffer = Vec::new();

    match format {
        OutputFormat::Png => {
            let encoder = PngEncoder::new_with_quality(
                &mut buffer,
                CompressionType::Default,
                PngFilterType::Adaptive,
            );
            encoder
                .write_image(img.as_raw(), width, height, ExtendedColorType::Rgba8)
                .map_err(|e| AppError::Image(format!("Encodage PNG impossible : {e}")))?;
        }
        OutputFormat::Webp => {
            let prepared = quantize_rgba_for_webp(img, quality);
            let encoder = WebPEncoder::new_lossless(&mut buffer);
            encoder
                .encode(prepared.as_raw(), width, height, ExtendedColorType::Rgba8)
                .map_err(|e| AppError::Image(format!("Encodage WebP impossible : {e}")))?;
        }
        OutputFormat::Jpg => {
            let bg = parse_hex_rgb(background_hex);
            let rgb = flatten_rgba_to_rgb(img, bg);
            let mut cursor = Cursor::new(&mut buffer);
            let encoder = JpegEncoder::new_with_quality(&mut cursor, quality.clamp(1, 100));
            encoder
                .write_image(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
                .map_err(|e| AppError::Image(format!("Encodage JPEG impossible : {e}")))?;
        }
    }

    Ok(buffer)
}

pub fn save_encoded_image(
    img: &RgbaImage,
    output_path: &Path,
    format: OutputFormat,
    quality: u8,
    background_hex: &str,
) -> Result<u64, AppError> {
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let bytes = encode_image(img, format, quality, background_hex)?;
    std::fs::write(output_path, &bytes)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_trim_crops_transparent_margins_with_threshold() {
        // Canvas 10x10 transparent avec un sujet opaque de (2,3) à (6,7)
        // et un bruit quasi transparent (alpha = 5 <= seuil 10) en (0,0)
        let mut img = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 0]));
        img.put_pixel(0, 0, Rgba([255, 255, 255, 5]));
        for y in 3..=7 {
            for x in 2..=6 {
                img.put_pixel(x, y, Rgba([0, 209, 178, 255]));
            }
        }

        let trimmed = auto_trim(&img, 10);
        assert_eq!(trimmed.dimensions(), (5, 5));
        assert_eq!(*trimmed.get_pixel(0, 0), Rgba([0, 209, 178, 255]));
        assert_eq!(*trimmed.get_pixel(4, 4), Rgba([0, 209, 178, 255]));
    }

    #[test]
    fn test_auto_trim_keeps_fully_transparent_image_valid() {
        let img = RgbaImage::from_pixel(8, 6, Rgba([0, 0, 0, 0]));
        let trimmed = auto_trim(&img, 10);
        assert_eq!(trimmed.dimensions(), (8, 6));
    }

    #[test]
    fn test_add_padding_adds_uniform_transparent_margin() {
        let subject = RgbaImage::from_pixel(4, 3, Rgba([0, 216, 255, 255]));
        let padded = add_padding(&subject, 6);

        assert_eq!(padded.dimensions(), (16, 15));
        // Coins totalement transparents
        assert_eq!(*padded.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
        assert_eq!(*padded.get_pixel(15, 14), Rgba([0, 0, 0, 0]));
        // Sujet centré exactement à (6, 6)
        assert_eq!(*padded.get_pixel(6, 6), Rgba([0, 216, 255, 255]));
        assert_eq!(*padded.get_pixel(9, 8), Rgba([0, 216, 255, 255]));
        // Pixel juste en dehors du sujet reste transparent
        assert_eq!(*padded.get_pixel(5, 6), Rgba([0, 0, 0, 0]));

        // Padding 0 retourne les mêmes dimensions
        let no_pad = add_padding(&subject, 0);
        assert_eq!(no_pad.dimensions(), (4, 3));
    }

    #[test]
    fn test_resize_max_width_never_upscales_and_keeps_ratio() {
        let small = RgbaImage::from_pixel(200, 100, Rgba([255, 0, 0, 255]));
        let kept = resize_max_width(&small, Some(500));
        assert_eq!(kept.dimensions(), (200, 100));

        let large = RgbaImage::from_pixel(1000, 500, Rgba([255, 0, 0, 255]));
        let shrunk = resize_max_width(&large, Some(250));
        assert_eq!(shrunk.dimensions(), (250, 125));
    }

    #[test]
    fn test_parse_hex_and_flatten_rgba() {
        assert_eq!(parse_hex_rgb("#09090B"), [9, 9, 11]);
        assert_eq!(parse_hex_rgb("invalid"), [255, 255, 255]);

        let mut img = RgbaImage::from_pixel(2, 1, Rgba([0, 0, 0, 0]));
        img.put_pixel(1, 0, Rgba([0, 0, 0, 255]));
        let flat = flatten_rgba_to_rgb(&img, [255, 255, 255]);
        assert_eq!(*flat.get_pixel(0, 0), Rgb([255, 255, 255]));
        assert_eq!(*flat.get_pixel(1, 0), Rgb([0, 0, 0]));
    }

    #[test]
    fn test_sharpen_alpha_mask_suppresses_haze_and_solidifies_subject() {
        let mut img = RgbaImage::new(4, 1);
        img.put_pixel(0, 0, Rgba([240, 240, 240, 25])); // léger voile gris autour du sujet
        img.put_pixel(1, 0, Rgba([15, 30, 75, 128])); // milieu de transition
        img.put_pixel(2, 0, Rgba([15, 30, 75, 230])); // bord presque opaque du sujet
        img.put_pixel(3, 0, Rgba([15, 30, 75, 255])); // cœur opaque

        // Sharpness 0 ne modifie rien
        let mut unchanged = img.clone();
        sharpen_alpha_mask(&mut unchanged, 0);
        assert_eq!(unchanged, img);

        // Sharpness par défaut (35) coupe le voile bas vers 0, renforce les hautes valeurs vers 255,
        // et préserve la douceur au centre (alpha ~128)
        sharpen_alpha_mask(&mut img, 35);
        assert_eq!(*img.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
        assert!((120..=136).contains(&img.get_pixel(1, 0)[3]));
        assert_eq!(img.get_pixel(2, 0)[3], 255);
        assert_eq!(img.get_pixel(3, 0)[3], 255);
    }

    #[test]
    fn test_erode_alpha_separable_shrinks_opaque_square_cleanly() {
        let mut img = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 0]));
        for y in 2..=7 {
            for x in 2..=7 {
                img.put_pixel(x, y, Rgba([15, 30, 75, 255]));
            }
        }

        // Érosion de 1 px : le carré 6x6 (2..=7) devient un carré 4x4 (3..=6)
        let mut eroded1 = img.clone();
        erode_alpha(&mut eroded1, 1);
        assert_eq!(*eroded1.get_pixel(2, 2), Rgba([0, 0, 0, 0]));
        assert_eq!(*eroded1.get_pixel(2, 5), Rgba([0, 0, 0, 0]));
        assert_eq!(*eroded1.get_pixel(7, 5), Rgba([0, 0, 0, 0]));
        assert_eq!(*eroded1.get_pixel(3, 3), Rgba([15, 30, 75, 255]));
        assert_eq!(*eroded1.get_pixel(6, 6), Rgba([15, 30, 75, 255]));

        // Érosion de 2 px : le carré 6x6 devient 2x2 (4..=5)
        let mut eroded2 = img.clone();
        erode_alpha(&mut eroded2, 2);
        assert_eq!(eroded2.get_pixel(3, 4)[3], 0);
        assert_eq!(eroded2.get_pixel(4, 4)[3], 255);
        assert_eq!(eroded2.get_pixel(5, 5)[3], 255);
        assert_eq!(eroded2.get_pixel(6, 5)[3], 0);
    }

    #[test]
    fn test_decontaminate_ai_edges_replaces_white_fringe_with_subject_color() {
        // Fond transparent avec RGB blanc résiduel, bordure semi-transparente gris clair,
        // et bloc sujet opaque bleu nuit [15, 30, 75]
        let mut img = RgbaImage::from_pixel(12, 12, Rgba([255, 255, 255, 0]));
        for y in 4..=8 {
            for x in 4..=8 {
                img.put_pixel(x, y, Rgba([15, 30, 75, 255]));
            }
        }
        // Pixel de bordure contaminé par du blanc (halo ONNX)
        img.put_pixel(3, 6, Rgba([210, 215, 225, 110]));

        decontaminate_ai_edges(&mut img, true);

        // Les pixels transparents (alpha == 0) voient leur RGB mis à (0, 0, 0)
        assert_eq!(*img.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
        // Le pixel de bordure retrouve exactement la couleur bleu nuit propre tout en gardant son alpha
        assert_eq!(*img.get_pixel(3, 6), Rgba([15, 30, 75, 110]));
        // Le cœur opaque reste intact
        assert_eq!(*img.get_pixel(6, 6), Rgba([15, 30, 75, 255]));
    }
}
