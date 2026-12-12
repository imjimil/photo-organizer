//! Image decoding for every format the scanner accepts. The `image` crate covers PNG/JPEG/WebP/GIF/BMP/TIFF;
//! HEIC, HEIF, AVIF and camera RAW go through the OS decoder (ImageIO on macOS, WIC on Windows).
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::error::{Error, Result};

/// Camera RAW formats; decoded by the OS (ImageIO on macOS, WIC with the Raw Image Extension on Windows).
pub const RAW_EXTENSIONS: &[&str] = &["dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "pef", "srw", "3fr", "iiq", "rwl", "x3f"];

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn needs_os_decoder(path: &Path) -> bool {
    let e = ext(path);
    matches!(e.as_str(), "heic" | "heif" | "avif") || RAW_EXTENSIONS.contains(&e.as_str())
}

/// Whether the app's web view can show the original file itself; other formats are shown through a JPEG copy.
pub fn web_safe(path: &Path) -> bool {
    let e = ext(path);
    matches!(e.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "bmp")
        // WebKit decodes HEIC and TIFF with the system codecs; WebView2 (Chromium) does not.
        || (cfg!(target_os = "macos") && matches!(e.as_str(), "heic" | "heif" | "tif" | "tiff"))
}

fn image_err(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::Image(format!("{}: {e}", path.display()))
}

/// Decodes `path` upright: EXIF orientation is applied (by the OS decoder for HEIF/AVIF), so a portrait phone
/// photo stored sideways comes out portrait.
pub fn open(path: &Path) -> Result<DynamicImage> {
    if super::is_video(path) {
        return os_video(path, None);
    }
    if needs_os_decoder(path) {
        return os_open(path, None);
    }
    let mut decoder = ImageReader::open(path).map_err(|e| image_err(path, e))?.into_decoder().map_err(|e| image_err(path, e))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| image_err(path, e))?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Decodes `path` upright with its longest edge at most `max_edge` (never scaled up). OS formats decode
/// straight to that size, which is far faster than decoding a 24-megapixel RAW or HEIC in full.
pub fn open_max(path: &Path, max_edge: u32) -> Result<DynamicImage> {
    if super::is_video(path) {
        return os_video(path, Some(max_edge.max(1)));
    }
    if needs_os_decoder(path) {
        return os_open(path, Some(max_edge.max(1)));
    }
    let img = open(path)?;
    Ok(if img.width().max(img.height()) > max_edge {
        img.resize(max_edge.max(1), max_edge.max(1), image::imageops::FilterType::Lanczos3)
    } else {
        img
    })
}

/// Upright pixel size, read from the file's header without decoding its pixels.
pub fn dimensions(path: &Path) -> Result<(u32, u32)> {
    if super::is_video(path) {
        return os_video_size(path);
    }
    if needs_os_decoder(path) {
        return os_dimensions(path);
    }
    let mut decoder = ImageReader::open(path).map_err(|e| image_err(path, e))?.into_decoder().map_err(|e| image_err(path, e))?;
    let (w, h) = decoder.dimensions();
    let quarter_turn = matches!(
        decoder.orientation().unwrap_or(Orientation::NoTransforms),
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH
    );
    Ok(if quarter_turn { (h, w) } else { (w, h) })
}

#[cfg(target_os = "macos")]
use macos as os;
#[cfg(windows)]
use windows as os;

#[cfg(any(target_os = "macos", windows))]
fn os_open(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage> {
    os::open(path, max_edge).map_err(|e| image_err(path, e))
}

#[cfg(any(target_os = "macos", windows))]
fn os_dimensions(path: &Path) -> Result<(u32, u32)> {
    os::dimensions(path).map_err(|e| image_err(path, e))
}

/// A video's poster frame, upright, longest edge at most `max_edge` when given.
#[cfg(any(target_os = "macos", windows))]
fn os_video(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage> {
    os::video_frame(path, max_edge).map_err(|e| image_err(path, e))
}

/// The upright frame at `t` seconds (the Mac); elsewhere the poster frame.
pub fn video_frame_at(path: &Path, t: f64, max_edge: Option<u32>) -> Result<DynamicImage> {
    #[cfg(target_os = "macos")]
    return macos::video_frame_at(path, t, max_edge).map_err(|e| image_err(path, e));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = t;
        os_video(path, max_edge)
    }
}

/// Up to `n` upright frames spread evenly through a video, each with its time in seconds, longest edge at most
/// `max_edge`. A clip too short for `n` gives fewer. Only the Mac can seek; elsewhere this gives none and a video
/// keeps its one poster frame.
pub fn video_frames(path: &Path, n: usize, max_edge: Option<u32>) -> Result<Vec<(f64, DynamicImage)>> {
    #[cfg(target_os = "macos")]
    return macos::video_frames(path, n, max_edge).map_err(|e| image_err(path, e));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (path, n, max_edge);
        Ok(Vec::new())
    }
}

#[cfg(any(target_os = "macos", windows))]
fn os_video_size(path: &Path) -> Result<(u32, u32)> {
    os::video_size(path).map_err(|e| image_err(path, e))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_video(path: &Path, _max_edge: Option<u32>) -> Result<DynamicImage> {
    Err(image_err(path, "videos are not supported on this platform"))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_video_size(path: &Path) -> Result<(u32, u32)> {
    Err(image_err(path, "videos are not supported on this platform"))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_open(path: &Path, _max_edge: Option<u32>) -> Result<DynamicImage> {
    Err(image_err(path, "this format is not supported on this platform"))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_dimensions(path: &Path) -> Result<(u32, u32)> {
    Err(image_err(path, "this format is not supported on this platform"))
}
