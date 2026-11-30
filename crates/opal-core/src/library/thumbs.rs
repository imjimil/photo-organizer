use std::path::{Path, PathBuf};

use image::{codecs::jpeg::JpegEncoder, DynamicImage, RgbImage};

use crate::error::{Error, Result};
use crate::types::ContentHash;

pub fn thumbnail_path(cache_dir: &Path, h: &ContentHash) -> PathBuf {
    cache_dir.join(&h.0[..2]).join(format!("{}.jpg", h.0))
}

/// Writes a JPEG thumbnail whose longest edge is at most `max_edge`; no-op when it already exists.
pub fn ensure_thumbnail(cache_dir: &Path, h: &ContentHash, src: &Path, max_edge: u32) -> Result<PathBuf> {
    let out = thumbnail_path(cache_dir, h);
    if out.exists() {
        return Ok(out);
    }
    let img = image::open(src).map_err(|e| Error::Image(e.to_string()))?;
    write_thumbnail(&img, &out, max_edge)?;
    Ok(out)
}

/// Writes a letterbox-trimmed JPEG thumbnail; returns its dimensions.
pub(crate) fn write_thumbnail(img: &DynamicImage, out: &Path, max_edge: u32) -> Result<(u32, u32)> {
    let thumb = if img.width().max(img.height()) > max_edge {
        img.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    };
    let thumb = trim_borders(&thumb);
    std::fs::create_dir_all(out.parent().expect("thumbnail path has a parent"))?;
    // Unique temp name: concurrent writers of the same thumbnail must not truncate each other's file.
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = out.with_extension(format!("{}.{n}.tmp", std::process::id()));
    let file = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
    JpegEncoder::new_with_quality(file, 85)
        .encode_image(&thumb.to_rgb8())
        .map_err(|e| Error::Image(e.to_string()))?;
    std::fs::rename(&tmp, out).or_else(|e| if out.exists() { Ok(()) } else { Err(e) })?;
    Ok((thumb.width(), thumb.height()))
}

/// A line is a border when nearly all its pixels share one color.
fn flat(px: impl Iterator<Item = [u8; 3]> + Clone) -> Option<[f32; 3]> {
    let (mut sum, mut n) = ([0f32; 3], 0f32);
    for p in px.clone() {
        for c in 0..3 {
            sum[c] += p[c] as f32;
        }
        n += 1.0;
    }
    let mean = sum.map(|v| v / n.max(1.0));
    let off = px.filter(|p| dist(&p.map(f32::from), &mean) > 24.0).count() as f32;
    (off <= n * 0.02).then_some(mean)
}

fn dist(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>() / 3.0
}

/// Count of border lines from one edge: lines that are flat and the same color as the outermost one.
fn edge(len: u32, line: impl Fn(u32) -> Option<[f32; 3]>) -> u32 {
    let Some(reference) = line(0) else { return 0 };
    (0..len).take_while(|&i| line(i).is_some_and(|m| dist(&m, &reference) < 24.0)).count() as u32
}

/// Trims flat letterbox/pillarbox bars (black, white, any solid color) so the content fills the tile.
/// Returns the image unchanged when trimming would leave less than 40% of either side.
pub fn trim_borders(img: &DynamicImage) -> DynamicImage {
    let rgb: RgbImage = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let col = |x: u32| flat((0..h).map(|y| rgb.get_pixel(x, y).0));
    let row = |y: u32| flat((0..w).map(|x| rgb.get_pixel(x, y).0));
    let left = edge(w, col);
    let right = edge(w, |i| col(w - 1 - i));
    let top = edge(h, row);
    let bottom = edge(h, |i| row(h - 1 - i));
    let (nw, nh) = (w.saturating_sub(left + right), h.saturating_sub(top + bottom));
    if left + right >= w || top + bottom >= h || nw * 10 < w * 4 || nh * 10 < h * 4 {
        return img.clone();
    }
    img.crop_imm(left, top, nw, nh)
}
