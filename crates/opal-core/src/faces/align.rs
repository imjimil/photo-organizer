//! Lining a face up the way the recognizer was trained: the five landmarks moved (turned, scaled, shifted, never
//! skewed) onto fixed spots of a 112×112 square.
use image::{Rgb, RgbImage};

/// Where the five landmarks sit in the recognizer's 112×112 input (the ArcFace layout SFace uses).
pub const TEMPLATE: [[f32; 2]; 5] = [[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]];

/// The turn-scale-shift `[[a, -b, tx], [b, a, ty]]` that best moves `src` onto `dst` (least squares).
pub fn similarity(src: &[[f32; 2]; 5], dst: &[[f32; 2]; 5]) -> [[f32; 3]; 2] {
    let mean = |p: &[[f32; 2]; 5]| [p.iter().map(|q| q[0]).sum::<f32>() / 5.0, p.iter().map(|q| q[1]).sum::<f32>() / 5.0];
    let (ms, md) = (mean(src), mean(dst));
    let (mut dot, mut cross, mut var) = (0.0, 0.0, 0.0);
    for (s, d) in src.iter().zip(dst) {
        let (sx, sy, dx, dy) = (s[0] - ms[0], s[1] - ms[1], d[0] - md[0], d[1] - md[1]);
        dot += sx * dx + sy * dy;
        cross += sx * dy - sy * dx;
        var += sx * sx + sy * sy;
    }
    let var = var.max(f32::EPSILON);
    let (a, b) = (dot / var, cross / var);
    [[a, -b, md[0] - a * ms[0] + b * ms[1]], [b, a, md[1] - b * ms[0] - a * ms[1]]]
}

/// The `size`×`size` picture `m` makes of `img` (bilinear; outside the picture is black).
pub fn warp(img: &RgbImage, m: [[f32; 3]; 2], size: u32) -> RgbImage {
    let [[a, _, tx], [b, _, ty]] = m;
    let det = (a * a + b * b).max(f32::EPSILON);
    let (w, h) = (img.width() as i64, img.height() as i64);
    let at = |x: i64, y: i64| if x < 0 || y < 0 || x >= w || y >= h { [0.0; 3] } else { img.get_pixel(x as u32, y as u32).0.map(f32::from) };
    RgbImage::from_fn(size, size, |u, v| {
        // Back from the square to the picture: the inverse of [[a, -b], [b, a]] is [[a, b], [-b, a]] / (a² + b²).
        let (du, dv) = (u as f32 - tx, v as f32 - ty);
        let (x, y) = ((a * du + b * dv) / det, (-b * du + a * dv) / det);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
        Rgb(std::array::from_fn(|c| {
            let top = p00[c] * (1.0 - fx) + p10[c] * fx;
            let bottom = p01[c] * (1.0 - fx) + p11[c] * fx;
            (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8
        }))
    })
}
