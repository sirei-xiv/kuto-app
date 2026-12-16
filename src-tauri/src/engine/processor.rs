use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, GenericImage, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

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

/// Parse une couleur hexadécimale `#RRGGBB` ou `#RGB`. Retourne blanc par défaut si invalide.
pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    match clean.len() {
        6 => {
            let r = u8::from_str_radix(&clean[0..2], 16).ok();
            let g = u8::from_str_radix(&clean[2..4], 16).ok();
            let b = u8::from_str_radix(&clean[4..6], 16).ok();
            if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                return [r, g, b];
            }
        }
        3 => {
            let chars: Vec<char> = clean.chars().collect();
            let r = u8::from_str_radix(&format!("{0}{0}", chars[0]), 16).ok();
            let g = u8::from_str_radix(&format!("{0}{0}", chars[1]), 16).ok();
            let b = u8::from_str_radix(&format!("{0}{0}", chars[2]), 16).ok();
            if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                return [r, g, b];
            }
        }
        _ => {}
    }
    [255, 255, 255]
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
}
