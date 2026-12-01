//! HEIC/HEIF/AVIF via WIC (Windows.Graphics.Imaging). HEIC needs Microsoft's HEIF Image Extensions.
use std::path::Path;

use image::{DynamicImage, RgbaImage};
use windows::core::HSTRING;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, ColorManagementMode, ExifOrientationMode, BitmapTransform};
use windows::Storage::{FileAccessMode, StorageFile};

pub fn open(path: &Path) -> Result<DynamicImage, String> {
    let run = || -> windows::core::Result<(u32, u32, Vec<u8>)> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &BitmapTransform::new()?,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .get()?;
        Ok((decoder.OrientedPixelWidth()?, decoder.OrientedPixelHeight()?, pixels.DetachPixelData()?.to_vec()))
    };
    let (w, h, data) = run().map_err(|e| {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "heic" || ext == "heif" {
            format!("HEIC needs the HEIF Image Extensions from the Microsoft Store ({e})")
        } else {
            e.to_string()
        }
    })?;
    RgbaImage::from_raw(w, h, data).map(DynamicImage::ImageRgba8).ok_or_else(|| "bad bitmap size".into())
}
