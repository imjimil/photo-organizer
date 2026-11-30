use std::path::{Path, PathBuf};

use image::{codecs::jpeg::JpegEncoder, DynamicImage};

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

pub(crate) fn write_thumbnail(img: &DynamicImage, out: &Path, max_edge: u32) -> Result<()> {
    let thumb = if img.width().max(img.height()) > max_edge {
        img.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    };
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
    Ok(())
}
