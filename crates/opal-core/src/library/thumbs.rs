use std::path::{Path, PathBuf};

use image::{codecs::jpeg::JpegEncoder, DynamicImage, RgbImage};

use crate::error::{Error, Result};
use crate::store::Edit;
use crate::types::ContentHash;

pub fn thumbnail_path(cache_dir: &Path, h: &ContentHash) -> PathBuf {
    cache_dir.join(&h.0[..2]).join(format!("{}.jpg", h.0))
}

/// Deletes every copy of `hashes` in `cache_dir` (as [`thumbnail_path`] and [`ensure_edited`] name them), reading
/// each bucket folder once however many go. Best effort: a copy that cannot be deleted is just left behind.
pub fn forget_copies(cache_dir: &Path, hashes: &[ContentHash]) {
    let mut buckets: std::collections::HashMap<PathBuf, std::collections::HashSet<&str>> = std::collections::HashMap::new();
    for h in hashes {
        if let Some(dir) = thumbnail_path(cache_dir, h).parent() {
            buckets.entry(dir.to_path_buf()).or_default().insert(&h.0);
        }
    }
    for (dir, gone) in buckets {
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for f in files.flatten() {
            let name = f.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".jpg")) else { continue };
            // `<hash>` or `<hash>-e<edit key>`.
            if gone.contains(stem.split_once("-e").map_or(stem, |(h, _)| h)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
}

/// A JPEG copy for viewing a file the web view cannot show itself (RAW; HEIC and TIFF on Windows), longest edge
/// at most `max_edge`, made once per content and kept in `cache_dir`.
pub fn ensure_display(cache_dir: &Path, h: &ContentHash, src: &Path, max_edge: u32) -> Result<PathBuf> {
    let out = thumbnail_path(cache_dir, h);
    if !out.exists() {
        let img = super::decode::open_max(src, max_edge)?;
        write_jpeg(&img, &out, 90)?;
    }
    Ok(out)
}

/// `img` turned `turns` quarters clockwise.
pub fn turned(img: DynamicImage, turns: u8) -> DynamicImage {
    match turns % 4 {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    }
}

/// `img` cut to `crop` (fractions), at least one pixel each way.
pub fn cropped(img: DynamicImage, crop: Option<[f32; 4]>) -> DynamicImage {
    let Some([x, y, w, h]) = crop else { return img };
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let px = |f: f32, of: f32| (f.clamp(0.0, 1.0) * of).round() as u32;
    let (left, top) = (px(x, iw).min(img.width() - 1), px(y, ih).min(img.height() - 1));
    img.crop_imm(left, top, px(w, iw).clamp(1, img.width() - left), px(h, ih).clamp(1, img.height() - top))
}

/// Opal's edited copy of a photo in `cache_dir`, under its own name per edit (a view never shows a stale one):
/// a trimmed thumbnail when `thumbnail`, else a display JPEG; longest edge at most `max_edge`, made once.
pub fn ensure_edited(cache_dir: &Path, h: &ContentHash, src: &Path, edit: Edit, max_edge: u32, thumbnail: bool) -> Result<PathBuf> {
    let base = thumbnail_path(cache_dir, h);
    let key = format!("{} {:?}", edit.turns, edit.crop.map(|c| c.map(|v| (v * 10_000.0).round() as i32)));
    // Adjustments joined the key later: unadjusted copies keep the names they already have.
    let key = if edit.adjust == [0.0; 4] { key } else { format!("{key} {:?}", edit.adjust.map(|v| (v * 1000.0).round() as i32)) };
    let fnv = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |a, b| (a ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    let out = base.with_file_name(format!("{}-e{fnv:016x}.jpg", h.0));
    if !out.exists() {
        // A crop shows less of the picture: read it larger so the cut still fills `max_edge`.
        let share = edit.crop.map_or(1.0, |[_, _, w, h]| w.max(h).clamp(0.05, 1.0));
        let read = ((max_edge as f32 / share).ceil() as u32).min(max_edge.saturating_mul(8));
        let img = cropped(turned(super::decode::open_max(src, read)?, edit.turns), edit.crop);
        let img = if img.width().max(img.height()) > max_edge { img.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3) } else { img };
        let img = if edit.adjust == [0.0; 4] { img } else { super::adjust::apply(&img, edit.adjust) };
        if thumbnail {
            write_thumbnail(&img, &out, max_edge)?;
        } else {
            write_jpeg(&img, &out, 90)?;
        }
    }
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
    write_jpeg(&thumb, out, 85)?;
    Ok((thumb.width(), thumb.height()))
}

/// Writes `img` to `out` atomically: readers see the old file or the whole new one, never a partial JPEG.
fn write_jpeg(img: &DynamicImage, out: &Path, quality: u8) -> Result<()> {
    std::fs::create_dir_all(out.parent().expect("cache path has a parent"))?;
    // Unique temp name: concurrent writers of the same file must not truncate each other's file.
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = out.with_extension(format!("{}.{n}.tmp", std::process::id()));
    let encoded = (|| {
        let file = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        JpegEncoder::new_with_quality(file, quality).encode_image(&img.to_rgb8()).map_err(|e| Error::Image(e.to_string()))
    })();
    if let Err(e) = encoded {
        let _ = std::fs::remove_file(&tmp); // don't leave half-written temp files in the cache
        return Err(e);
    }
    std::fs::rename(&tmp, out).or_else(|e| if out.exists() { Ok(()) } else { Err(e) })?;
    Ok(())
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

/// Widest/tallest shape a trimmed thumbnail may have; beyond this, trimmed bars are given back.
const MAX_RATIO: f32 = 2.4;

/// Trims flat letterbox/pillarbox bars (black, white, any solid color) so the content fills the tile.
/// Never produces a strip more extreme than 2.4:1 either way.
pub fn trim_borders(img: &DynamicImage) -> DynamicImage {
    let rgb: RgbImage = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let col = |x: u32| flat((0..h).map(|y| rgb.get_pixel(x, y).0));
    let row = |y: u32| flat((0..w).map(|x| rgb.get_pixel(x, y).0));
    let (left, right) = (edge(w, col), edge(w, |i| col(w - 1 - i)));
    let (top, bottom) = (edge(h, row), edge(h, |i| row(h - 1 - i)));
    if left + right >= w || top + bottom >= h || left + right + top + bottom == 0 {
        return img.clone();
    }
    // Content box in original coordinates (no margin: a margin would bring the bar colour back).
    let (mut x0, mut x1) = (left as f32, (w - right) as f32);
    let (mut y0, mut y1) = (top as f32, (h - bottom) as f32);
    // Grow the short side back toward the original until the shape is within bounds.
    let grow = |a: &mut f32, b: &mut f32, want: f32, max: f32| {
        let extra = (want - (*b - *a)).max(0.0) / 2.0;
        *a -= extra;
        *b += extra;
        if *a < 0.0 {
            *b = (*b - *a).min(max);
            *a = 0.0;
        }
        if *b > max {
            *a = (*a - (*b - max)).max(0.0);
            *b = max;
        }
    };
    if (x1 - x0) / (y1 - y0) > MAX_RATIO {
        grow(&mut y0, &mut y1, (x1 - x0) / MAX_RATIO, h as f32);
    }
    if (y1 - y0) / (x1 - x0) > MAX_RATIO {
        grow(&mut x0, &mut x1, (y1 - y0) / MAX_RATIO, w as f32);
    }
    let (x, y) = (x0.round() as u32, y0.round() as u32);
    let (cw, ch) = ((x1.round() as u32).min(w) - x, (y1.round() as u32).min(h) - y);
    if cw == w && ch == h {
        return img.clone();
    }
    img.crop_imm(x, y, cw.max(1), ch.max(1))
}
