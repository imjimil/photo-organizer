//! Image decoding for every format the scanner accepts. The `image` crate covers PNG/JPEG/WebP/GIF/BMP/TIFF;
//! HEIC, HEIF and AVIF go through the OS decoder (ImageIO on macOS, WIC on Windows).
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader};

use crate::error::{Error, Result};

fn needs_os_decoder(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "heic" | "heif" | "avif"))
}

fn image_err(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::Image(format!("{}: {e}", path.display()))
}

/// Decodes `path` upright: EXIF orientation is applied (by the OS decoder for HEIF/AVIF), so a portrait phone
/// photo stored sideways comes out portrait.
pub fn open(path: &Path) -> Result<DynamicImage> {
    if needs_os_decoder(path) {
        return os_open(path);
    }
    let mut decoder = ImageReader::open(path).map_err(|e| image_err(path, e))?.into_decoder().map_err(|e| image_err(path, e))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| image_err(path, e))?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Upright pixel size, without decoding pixels when the format allows it.
pub fn dimensions(path: &Path) -> Result<(u32, u32)> {
    if needs_os_decoder(path) {
        return os_open(path).map(|i| (i.width(), i.height()));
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
fn os_open(path: &Path) -> Result<DynamicImage> {
    macos::open(path).map_err(|e| image_err(path, e))
}

#[cfg(windows)]
fn os_open(path: &Path) -> Result<DynamicImage> {
    windows::open(path).map_err(|e| image_err(path, e))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn os_open(path: &Path) -> Result<DynamicImage> {
    Err(image_err(path, "this format is not supported on this platform"))
}
