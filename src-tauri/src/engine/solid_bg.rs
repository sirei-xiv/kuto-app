use std::collections::VecDeque;

use image::{Rgba, RgbaImage};

use crate::engine::processor::try_parse_hex_rgb;

/// Distance maximale de la métrique perceptuelle pondérée :
/// `sqrt(2 * 255^2 + 4 * 255^2 + 3 * 255^2) = sqrt(9 * 255^2) = 765.0`.
const MAX_PERCEPTUAL_DIST: f32 = 765.0;

#[derive(Debug, Clone)]
pub struct SolidBgOptions {
    /// Couleur de fond explicite `[r, g, b]`, ou `None` pour échantillonnage automatique des 4 coins.
    pub bg_color: Option<[u8; 3]>,
    /// Tolérance de correspondance avec le fond (`0..=100`, défaut `22`).
    pub tolerance: u8,
    /// Douceur de la rampe de transition anti-aliasée (`0..=50`, défaut `12`).
    pub smoothness: u8,
    /// Si `true`, nettoie globalement tous les pixels de fond (y compris trous internes des lettres).
    /// Si `false`, n'efface que l'arrière-plan connecté aux bords via flood-fill BFS + couronne AA de 2 px.
    pub remove_inner_holes: bool,
    /// Si `true`, décontamine mathématiquement la couleur RGB des pixels semi-transparents (anti-halo).
    pub decontaminate_edges: bool,
}

impl Default for SolidBgOptions {
    fn default() -> Self {
        Self {
            bg_color: None,
            tolerance: 22,
            smoothness: 12,
            remove_inner_holes: true,
            decontaminate_edges: true,
        }
    }
}

/// Interprète une couleur hexadécimale optionnelle (`None`, vide ou `"auto"` => détection automatique).
pub fn parse_optional_bg_color(hex: Option<&str>) -> Option<[u8; 3]> {
    let raw = hex?.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
        return None;
    }
    try_parse_hex_rgb(raw)
}

/// Échantillonne un carré de `5x5` pixels dans chacun des 4 coins de l'image
/// et retourne la couleur médiane dominante `[r, g, b]`.
pub fn detect_background_color(img: &RgbaImage) -> [u8; 3] {
    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return [255, 255, 255];
    }

    let patch_w = width.min(5);
    let patch_h = height.min(5);

    let corners = [
        (0, 0),
        (width - patch_w, 0),
        (0, height - patch_h),
        (width - patch_w, height - patch_h),
    ];

    let mut rs = Vec::with_capacity(100);
    let mut gs = Vec::with_capacity(100);
    let mut bs = Vec::with_capacity(100);

    for (ox, oy) in corners {
        for dy in 0..patch_h {
            for dx in 0..patch_w {
                let p = img.get_pixel(ox + dx, oy + dy);
                if p[3] > 0 {
                    rs.push(p[0]);
                    gs.push(p[1]);
                    bs.push(p[2]);
                }
            }
        }
    }

    if rs.is_empty() {
        return [255, 255, 255];
    }

    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();

    let mid = rs.len() / 2;
    [rs[mid], gs[mid], bs[mid]]
}

/// Distance colorimétrique perceptuelle pondérée, normalisée dans `[0.0, 1.0]`.
#[inline]
pub fn perceptual_color_distance(rgb: [u8; 3], bg: [u8; 3]) -> f32 {
    let dr = rgb[0] as f32 - bg[0] as f32;
    let dg = rgb[1] as f32 - bg[1] as f32;
    let db = rgb[2] as f32 - bg[2] as f32;
    (2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db).sqrt() / MAX_PERCEPTUAL_DIST
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn apply_color_to_alpha_pixel(
    pixel: &mut Rgba<u8>,
    bg: [u8; 3],
    t_low: f32,
    t_high: f32,
    decontaminate_edges: bool,
) {
    let orig_alpha = pixel[3];
    if orig_alpha == 0 {
        *pixel = Rgba([0, 0, 0, 0]);
        return;
    }

    let dist = perceptual_color_distance([pixel[0], pixel[1], pixel[2]], bg);
    if dist <= t_low {
        *pixel = Rgba([0, 0, 0, 0]);
        return;
    }

    if dist >= t_high {
        return;
    }

    let a = smoothstep(t_low, t_high, dist);
    let new_alpha = (orig_alpha as f32 * a).round().clamp(0.0, 255.0) as u8;
    if new_alpha == 0 {
        *pixel = Rgba([0, 0, 0, 0]);
        return;
    }

    if decontaminate_edges && a > 0.0 && a < 1.0 {
        let denom = a.max(0.15);
        let inv_a = 1.0 - a;
        pixel[0] = ((pixel[0] as f32 - inv_a * bg[0] as f32) / denom)
            .clamp(0.0, 255.0)
            .round() as u8;
        pixel[1] = ((pixel[1] as f32 - inv_a * bg[1] as f32) / denom)
            .clamp(0.0, 255.0)
            .round() as u8;
        pixel[2] = ((pixel[2] as f32 - inv_a * bg[2] as f32) / denom)
            .clamp(0.0, 255.0)
            .round() as u8;
    }

    pixel[3] = new_alpha;
}

/// Détourage chirurgical pour logos, icônes et graphismes sur fond uni (100 % Rust, sans ONNX).
pub fn remove_solid_background(img: &RgbaImage, options: &SolidBgOptions) -> RgbaImage {
    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return img.clone();
    }

    let bg = options
        .bg_color
        .unwrap_or_else(|| detect_background_color(img));

    let tol = options.tolerance.min(100) as f32;
    let smooth = options.smoothness.min(50) as f32;
    let t_low = (tol / 100.0) * 0.45;
    let t_high = (t_low + (smooth / 100.0) * 0.35).min(1.0);

    let mut out = img.clone();

    if options.remove_inner_holes {
        for pixel in out.pixels_mut() {
            apply_color_to_alpha_pixel(pixel, bg, t_low, t_high, options.decontaminate_edges);
        }
        return out;
    }

    // Mode contigu (BFS depuis les bords externes + couronne d'anti-aliasing de 2 px)
    let w = width as usize;
    let h = height as usize;
    let total = w * h;

    // États : 0 = non visité, 1 = fond extérieur (BFS), 2 = couronne AA couche 1, 3 = couronne AA couche 2
    let mut state = vec![0u8; total];
    let mut queue = VecDeque::new();
    let mut layer1 = Vec::new();

    let raw = img.as_raw();
    let is_bg_pixel = |idx: usize| -> bool {
        let base = idx * 4;
        let alpha = raw[base + 3];
        if alpha == 0 {
            return true;
        }
        perceptual_color_distance([raw[base], raw[base + 1], raw[base + 2]], bg) <= t_low
    };

    // Ensemencement sur les 4 bords de l'image
    let mut seed_border = |x: usize, y: usize| {
        let idx = y * w + x;
        if state[idx] != 0 {
            return;
        }
        if is_bg_pixel(idx) {
            state[idx] = 1;
            queue.push_back(idx);
        } else {
            // Un pixel de bordure déjà dans la zone de transition est inclus dans la couronne AA
            let base = idx * 4;
            let dist = perceptual_color_distance([raw[base], raw[base + 1], raw[base + 2]], bg);
            if dist < t_high {
                state[idx] = 2;
                layer1.push(idx);
            }
        }
    };

    for x in 0..w {
        seed_border(x, 0);
        if h > 1 {
            seed_border(x, h - 1);
        }
    }
    for y in 1..h.saturating_sub(1) {
        seed_border(0, y);
        if w > 1 {
            seed_border(w - 1, y);
        }
    }

    // BFS 4-connexe pour marquer uniquement le fond connecté à l'extérieur
    while let Some(idx) = queue.pop_front() {
        let x = idx % w;
        let y = idx / w;

        let neighbors = [
            (x > 0).then(|| idx - 1),
            (x + 1 < w).then(|| idx + 1),
            (y > 0).then(|| idx - w),
            (y + 1 < h).then(|| idx + w),
        ];

        for nidx in neighbors.into_iter().flatten() {
            if state[nidx] == 0 && is_bg_pixel(nidx) {
                state[nidx] = 1;
                queue.push_back(nidx);
            }
        }
    }

    // Couronne AA couche 1 : voisins 8-connexes du masque BFS
    for y in 0..h {
        let row_offset = y * w;
        for x in 0..w {
            let idx = row_offset + x;
            if state[idx] != 1 {
                continue;
            }
            let y_min = y.saturating_sub(1);
            let y_max = (y + 1).min(h - 1);
            let x_min = x.saturating_sub(1);
            let x_max = (x + 1).min(w - 1);

            for ny in y_min..=y_max {
                let n_row = ny * w;
                for nx in x_min..=x_max {
                    let nidx = n_row + nx;
                    if state[nidx] == 0 {
                        state[nidx] = 2;
                        layer1.push(nidx);
                    }
                }
            }
        }
    }

    // Couronne AA couche 2 : étend uniquement depuis les pixels de couche 1 dans la bande de transition
    // (ne traverse jamais un mur opaque de 1 px vers un trou interne).
    let mut layer2 = Vec::new();
    for &idx in &layer1 {
        let base = idx * 4;
        if raw[base + 3] == 0 {
            continue;
        }
        let dist = perceptual_color_distance([raw[base], raw[base + 1], raw[base + 2]], bg);
        if dist <= t_low || dist >= t_high {
            continue;
        }

        let x = idx % w;
        let y = idx / w;
        let y_min = y.saturating_sub(1);
        let y_max = (y + 1).min(h - 1);
        let x_min = x.saturating_sub(1);
        let x_max = (x + 1).min(w - 1);

        for ny in y_min..=y_max {
            let n_row = ny * w;
            for nx in x_min..=x_max {
                let nidx = n_row + nx;
                if state[nidx] == 0 {
                    state[nidx] = 3;
                    layer2.push(nidx);
                }
            }
        }
    }

    // Appliquer transparence totale sur le fond extérieur BFS
    let out_raw = out.as_mut();
    for (idx, &st) in state.iter().enumerate() {
        if st == 1 {
            let base = idx * 4;
            out_raw[base] = 0;
            out_raw[base + 1] = 0;
            out_raw[base + 2] = 0;
            out_raw[base + 3] = 0;
        }
    }

    // Appliquer Color-to-Alpha + décontamination uniquement sur la couronne de transition (couches 1 & 2)
    for idx in layer1.into_iter().chain(layer2.into_iter()) {
        let base = idx * 4;
        let orig_alpha = out_raw[base + 3];
        if orig_alpha == 0 {
            out_raw[base] = 0;
            out_raw[base + 1] = 0;
            out_raw[base + 2] = 0;
            continue;
        }

        let dist = perceptual_color_distance(
            [out_raw[base], out_raw[base + 1], out_raw[base + 2]],
            bg,
        );
        // Ne traiter que la bande de transition douce (ne jamais percer un trou interne derrière une diagonale de 1 px)
        if dist <= t_low || dist >= t_high {
            continue;
        }

        let mut pixel = Rgba([
            out_raw[base],
            out_raw[base + 1],
            out_raw[base + 2],
            orig_alpha,
        ]);
        apply_color_to_alpha_pixel(&mut pixel, bg, t_low, t_high, options.decontaminate_edges);
        out_raw[base] = pixel[0];
        out_raw[base + 1] = pixel[1];
        out_raw[base + 2] = pixel[2];
        out_raw[base + 3] = pixel[3];
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit un anneau bleu nuit `[15, 30, 75]` centré sur fond blanc `[255, 255, 255]`,
    /// avec un centre blanc pur.
    fn make_midnight_blue_ring_image() -> RgbaImage {
        let size = 41u32;
        let mut img = RgbaImage::from_pixel(size, size, Rgba([255, 255, 255, 255]));
        let cx = 20.0_f32;
        let cy = 20.0_f32;

        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let r = (dx * dx + dy * dy).sqrt();
                if (7.0..=14.0).contains(&r) {
                    img.put_pixel(x, y, Rgba([15, 30, 75, 255]));
                }
            }
        }
        img
    }

    #[test]
    fn test_detect_background_color_median_ignores_one_dirty_corner() {
        let mut img = RgbaImage::from_pixel(24, 24, Rgba([250, 252, 255, 255]));
        // Contamine un seul coin avec du noir
        for y in 0..5 {
            for x in 0..5 {
                img.put_pixel(x, y, Rgba([10, 10, 10, 255]));
            }
        }

        assert_eq!(detect_background_color(&img), [250, 252, 255]);
    }

    #[test]
    fn test_solid_bg_ring_removes_or_preserves_inner_white_hole() {
        let ring = make_midnight_blue_ring_image();

        // 1. remove_inner_holes = true -> le centre blanc devient transparent (alpha == 0)
        let global_opts = SolidBgOptions {
            bg_color: None,
            tolerance: 22,
            smoothness: 12,
            remove_inner_holes: true,
            decontaminate_edges: true,
        };
        let cleaned_global = remove_solid_background(&ring, &global_opts);
        assert_eq!(cleaned_global.get_pixel(0, 0)[3], 0);
        assert_eq!(*cleaned_global.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
        assert_eq!(cleaned_global.get_pixel(20, 20)[3], 0);
        assert_eq!(*cleaned_global.get_pixel(20, 20), Rgba([0, 0, 0, 0]));
        assert_eq!(*cleaned_global.get_pixel(20, 10), Rgba([15, 30, 75, 255]));

        // 2. remove_inner_holes = false -> le centre blanc reste opaque (alpha == 255)
        let bfs_opts = SolidBgOptions {
            bg_color: None,
            tolerance: 22,
            smoothness: 12,
            remove_inner_holes: false,
            decontaminate_edges: true,
        };
        let cleaned_bfs = remove_solid_background(&ring, &bfs_opts);
        assert_eq!(cleaned_bfs.get_pixel(0, 0)[3], 0);
        assert_eq!(cleaned_bfs.get_pixel(20, 20)[3], 255);
        assert_eq!(*cleaned_bfs.get_pixel(20, 20), Rgba([255, 255, 255, 255]));
        assert_eq!(*cleaned_bfs.get_pixel(20, 10), Rgba([15, 30, 75, 255]));
    }

    #[test]
    fn test_solid_bg_decontamination_restores_midnight_blue_on_fringe_pixel() {
        // Fond blanc [255, 255, 255], sujet bleu nuit [15, 30, 75]
        // Pixel de bordure gris clair issu d'un mélange ~13 % bleu nuit + ~87 % blanc : [224, 226, 232]
        let mut img = RgbaImage::from_pixel(16, 16, Rgba([255, 255, 255, 255]));
        for y in 5..=10 {
            for x in 5..=10 {
                img.put_pixel(x, y, Rgba([15, 30, 75, 255]));
            }
        }
        img.put_pixel(4, 7, Rgba([224, 226, 232, 255]));

        let opts_raw = SolidBgOptions {
            bg_color: Some([255, 255, 255]),
            tolerance: 22,
            smoothness: 12,
            remove_inner_holes: true,
            decontaminate_edges: false,
        };
        let opts_decon = SolidBgOptions {
            decontaminate_edges: true,
            ..opts_raw.clone()
        };

        let without_decon = remove_solid_background(&img, &opts_raw);
        let with_decon = remove_solid_background(&img, &opts_decon);

        let p_raw = *without_decon.get_pixel(4, 7);
        let p_decon = *with_decon.get_pixel(4, 7);

        // Le pixel est semi-transparent dans les deux cas
        assert!(p_raw[3] > 0 && p_raw[3] < 255);
        assert_eq!(p_raw[3], p_decon[3]);

        // Sans décontamination : reste gris clair délavé
        assert!(p_raw[0] > 210 && p_raw[1] > 210 && p_raw[2] > 210);

        // Avec décontamination : le voile blanc disparaît et la dominante bleu nuit revient nettement
        assert!(
            p_decon[0] < 130 && p_decon[1] < 140,
            "Le pixel décontaminé devrait être assombri : {p_decon:?}"
        );
        assert!(
            p_decon[2] > p_decon[1] && p_decon[1] > p_decon[0],
            "La teinte bleu nuit (B > G > R) doit être restaurée : {p_decon:?}"
        );
    }

    #[test]
    fn test_solid_bg_bfs_applies_aa_crown_without_leaking_through_1px_wall() {
        // Carré creux bleu nuit avec mur d'épaisseur 1 px, bordure AA externe et intérieur blanc
        let mut img = RgbaImage::from_pixel(15, 15, Rgba([255, 255, 255, 255]));
        for y in 4..=10 {
            for x in 4..=10 {
                if x == 4 || x == 10 || y == 4 || y == 10 {
                    img.put_pixel(x, y, Rgba([15, 30, 75, 255]));
                }
            }
        }
        // Pixel anti-aliasé juste à l'extérieur du mur gauche
        img.put_pixel(3, 7, Rgba([224, 226, 232, 255]));

        let opts = SolidBgOptions {
            bg_color: Some([255, 255, 255]),
            tolerance: 22,
            smoothness: 12,
            remove_inner_holes: false,
            decontaminate_edges: true,
        };
        let res = remove_solid_background(&img, &opts);

        // Extérieur transparent
        assert_eq!(res.get_pixel(0, 0)[3], 0);
        // Pixel AA externe semi-transparent et décontaminé
        let aa_px = *res.get_pixel(3, 7);
        assert!(aa_px[3] > 0 && aa_px[3] < 255);
        assert!(aa_px[2] > aa_px[0]);
        // Intérieur blanc juste derrière le mur de 1 px préservé intact
        assert_eq!(*res.get_pixel(5, 7), Rgba([255, 255, 255, 255]));
        assert_eq!(*res.get_pixel(7, 7), Rgba([255, 255, 255, 255]));
    }
}
