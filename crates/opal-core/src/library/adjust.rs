//! Light and color, as `[light, contrast, color, warmth]`, each −1 to 1 (0: as taken).
//!
//! Two steps, in the same order and with the same numbers as the app's live preview (an SVG filter in sRGB:
//! `feComponentTransfer` tables, then `feColorMatrix`), so what the user sees while editing is what is saved:
//! 1. a curve per channel: light (±1.5 stops) and warmth (red up, blue down) in linear light, then contrast
//!    around middle grey;
//! 2. saturation, mixing each channel with the luminance.
use image::{DynamicImage, Rgb, RgbImage};

/// Rec. 709 luminance weights (sRGB primaries).
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(l: f32) -> f32 {
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

/// Channel `c` (0 red, 1 green, 2 blue) of value `v` (0–1) after the light, warmth and contrast of `a`.
pub fn curve(v: f32, c: usize, a: [f32; 4]) -> f32 {
    let [light, contrast, _, warmth] = a;
    let tint = match c {
        0 => 1.0 + 0.15 * warmth,
        2 => 1.0 - 0.15 * warmth,
        _ => 1.0,
    };
    let s = to_srgb((to_linear(v) * 2f32.powf(1.5 * light) * tint).min(1.0));
    ((s - 0.5) * (1.0 + 0.6 * contrast) + 0.5).clamp(0.0, 1.0)
}

/// The 3×3 matrix that sets saturation: `color` −1 is grey, 1 is twice as colorful.
pub fn saturation(color: f32) -> [[f32; 3]; 3] {
    let s = 1.0 + color;
    std::array::from_fn(|row| std::array::from_fn(|col| LUMA[col] * (1.0 - s) + if row == col { s } else { 0.0 }))
}

/// `img` with `a` applied.
pub fn apply(img: &DynamicImage, a: [f32; 4]) -> DynamicImage {
    let lut: [[f32; 256]; 3] = std::array::from_fn(|c| std::array::from_fn(|v| curve(v as f32 / 255.0, c, a)));
    let m = saturation(a[2]);
    let src = img.to_rgb8();
    let out = RgbImage::from_fn(src.width(), src.height(), |x, y| {
        let p = src.get_pixel(x, y).0;
        let v = [lut[0][p[0] as usize], lut[1][p[1] as usize], lut[2][p[2] as usize]];
        Rgb(std::array::from_fn(|r| ((m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2]).clamp(0.0, 1.0) * 255.0).round() as u8))
    });
    DynamicImage::ImageRgb8(out)
}

/// A starting point for `img` (best a small copy, such as its thumbnail): light that brings the middle tones to
/// mid grey without clipping the highlights, contrast that spreads flat tones over most of the range, half of the
/// warmth that takes a color cast out (some cast is the mood), and a little color for a flat picture. Each value
/// is rounded to a slider step and kept modest, so Auto is a nudge the user can take further.
pub fn auto(img: &DynamicImage) -> [f32; 4] {
    let rgb = img.to_rgb8();
    let n = (rgb.width() * rgb.height()) as usize;
    if n == 0 {
        return [0.0; 4];
    }
    let mut luma: Vec<f32> = Vec::with_capacity(n);
    let (mut red, mut blue, mut sat) = (0f32, 0f32, 0f32);
    for p in rgb.pixels() {
        let [r, g, b] = p.0.map(|v| v as f32 / 255.0);
        luma.push(LUMA[0] * r + LUMA[1] * g + LUMA[2] * b);
        red += to_linear(r);
        blue += to_linear(b);
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        sat += if hi > 0.0 { (hi - lo) / hi } else { 0.0 };
    }
    luma.sort_by(f32::total_cmp);
    let at = |q: f32| luma[((n - 1) as f32 * q) as usize];
    let (low, mid, high) = (at(0.02), at(0.5), at(0.98));
    let step = |v: f32| (v * 100.0).round() / 100.0;

    // Light, in stops: the middle to mid grey, but never pushing the brightest tones past white.
    let stops = (to_linear(0.48) / to_linear(mid).max(1e-4)).log2().min((1.0 / to_linear(high).max(1e-4)).log2());
    let light = (stops / 1.5).clamp(-0.4, 0.5);
    // Contrast: measured after the light, spread the 2nd–98th percentile over about 0.85 of the range.
    let lit = |v: f32| curve(v, 1, [light, 0.0, 0.0, 0.0]);
    let spread = (lit(high) - lit(low)).max(0.05);
    let contrast = ((0.85 / spread - 1.0) / 0.6).clamp(0.0, 0.4); // never flatter than taken
    // Warmth: half way to equal red and blue on average (grey world).
    let ratio = blue / red.max(1e-4);
    let warmth = (0.5 * (ratio - 1.0) / (0.15 * (ratio + 1.0))).clamp(-0.4, 0.4);
    // Color: a flat picture gets some; a colorful one is left as it is.
    let color = ((0.3 - sat / n as f32) * 0.8).clamp(0.0, 0.25);
    [step(light), step(contrast), step(color), step(warmth)]
}
