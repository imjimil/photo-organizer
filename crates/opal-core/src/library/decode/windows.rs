//! Videos via the Windows shell (poster frames) and file properties.
//! HEIC/HEIF/AVIF and camera RAW via WIC (Windows.Graphics.Imaging). HEIC needs Microsoft's HEIF Image
//! Extensions and RAW the Raw Image Extension (both from the Microsoft Store; Raw ships with recent Windows 11).
use std::path::Path;

use image::{DynamicImage, RgbaImage};
use windows::core::HSTRING;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::FileProperties::{ThumbnailMode, ThumbnailOptions, ThumbnailType, VideoOrientation};
use windows::Storage::{FileAccessMode, StorageFile};

fn decoder(path: &Path) -> windows::core::Result<BitmapDecoder> {
    let stream = file(path)?.OpenAsync(FileAccessMode::Read)?.get()?;
    BitmapDecoder::CreateAsync(&stream)?.get()
}

/// The error a user can act on: which Store extension the format needs.
fn explain(path: &Path, e: windows::core::Error) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "heic" || ext == "heif" {
        format!("HEIC needs the HEIF Image Extensions from the Microsoft Store ({e})")
    } else if super::RAW_EXTENSIONS.contains(&ext.as_str()) {
        format!("RAW photos need the Raw Image Extension from the Microsoft Store ({e})")
    } else {
        e.to_string()
    }
}

/// Upright pixel size without decoding pixels.
pub fn dimensions(path: &Path) -> Result<(u32, u32), String> {
    let run = || -> windows::core::Result<(u32, u32)> {
        let d = decoder(path)?;
        Ok((d.OrientedPixelWidth()?, d.OrientedPixelHeight()?))
    };
    run().map_err(|e| explain(path, e))
}

/// Decodes upright, with the longest edge at most `max_edge` when given (WIC scales while decoding).
pub fn open(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage, String> {
    let run = || -> windows::core::Result<(u32, u32, Vec<u8>)> {
        let d = decoder(path)?;
        // Scaling applies to the stored pixels, before the EXIF rotation.
        let (sw, sh) = (d.PixelWidth()?, d.PixelHeight()?);
        let (ow, oh) = (d.OrientedPixelWidth()?, d.OrientedPixelHeight()?);
        let transform = BitmapTransform::new()?;
        let (mut w, mut h) = (ow, oh);
        if let Some(max) = max_edge.filter(|&m| sw.max(sh) > m) {
            let scale = f64::from(max) / f64::from(sw.max(sh));
            let (tw, th) = (((f64::from(sw) * scale).round() as u32).max(1), ((f64::from(sh) * scale).round() as u32).max(1));
            transform.SetScaledWidth(tw)?;
            transform.SetScaledHeight(th)?;
            transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
            (w, h) = if ow == sw { (tw, th) } else { (th, tw) };
        }
        let pixels = d
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &transform,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .get()?;
        Ok((w, h, pixels.DetachPixelData()?.to_vec()))
    };
    let (w, h, data) = run().map_err(|e| explain(path, e))?;
    RgbaImage::from_raw(w, h, data).map(DynamicImage::ImageRgba8).ok_or_else(|| "bad bitmap size".into())
}

fn file(path: &Path) -> windows::core::Result<StorageFile> {
    use std::os::windows::ffi::OsStrExt;
    // GetFileFromPathAsync rejects '/' (0x800700A1, bad path name), yet Rust paths can carry it.
    let wide: Vec<u16> = path.as_os_str().encode_wide().map(|c| if c == u16::from(b'/') { u16::from(b'\\') } else { c }).collect();
    StorageFile::GetFileFromPathAsync(&HSTRING::from_wide(&wide))?.get()
}

/// A video's upright frame size, from its properties (no decoding).
pub fn video_size(path: &Path) -> Result<(u32, u32), String> {
    let run = || -> windows::core::Result<(u32, u32)> {
        let props = file(path)?.Properties()?.GetVideoPropertiesAsync()?.get()?;
        let (w, h) = (props.Width()?, props.Height()?);
        let turned = matches!(props.Orientation()?, VideoOrientation::Rotate90 | VideoOrientation::Rotate270);
        Ok(if turned { (h, w) } else { (w, h) })
    };
    match run() {
        Ok((w, h)) if w > 0 && h > 0 => Ok((w, h)),
        Ok(_) => Err("this video's format is not supported by Windows".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// Why a video has no poster frame when Windows cannot draw one for its format.
const NO_POSTER: &str = "Windows cannot show a frame of this video";

/// The shell's answer while it is still making a file's thumbnail for an earlier request (E_PENDING).
const E_PENDING: i32 = 0x8000_000A_u32 as i32;

/// A video's poster frame (the system thumbnail, upright), at most `max_edge` on its long side.
pub fn video_frame(path: &Path, max_edge: Option<u32>) -> Result<DynamicImage, String> {
    let (w, h) = video_size(path)?;
    let want = max_edge.map_or(w.max(h), |m| m.min(w.max(h))).max(1);
    let run = || -> windows::core::Result<Option<(u32, u32, Vec<u8>)>> {
        let thumb = file(path)?.GetScaledImageAsThumbnailAsync(ThumbnailMode::SingleItem, want, ThumbnailOptions::ResizeThumbnail)?.get()?;
        // Without a thumbnail handler for the format, the shell returns the file type's icon, not a frame.
        if thumb.Type()? != ThumbnailType::Image {
            return Ok(None);
        }
        let d = BitmapDecoder::CreateAsync(&thumb)?.get()?;
        let pixels = d
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &BitmapTransform::new()?,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .get()?;
        Ok(Some((d.OrientedPixelWidth()?, d.OrientedPixelHeight()?, pixels.DetachPixelData()?.to_vec())))
    };
    let mut tries = 0;
    let frame = loop {
        match run() {
            Err(e) if e.code().0 == E_PENDING && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            r => break r,
        }
    };
    let (tw, th, data) = frame.map_err(|e| e.to_string())?.ok_or(NO_POSTER)?;
    let img = RgbaImage::from_raw(tw, th, data).map(DynamicImage::ImageRgba8).ok_or("bad bitmap size")?;
    // The shell may hand back a cached thumbnail of another size: keep the bound exact.
    Ok(if tw.max(th) > want { img.resize(want, want, image::imageops::FilterType::Lanczos3) } else { img })
}
