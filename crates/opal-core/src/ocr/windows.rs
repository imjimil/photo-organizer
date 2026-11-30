use std::path::Path;

use windows::core::HSTRING;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, StorageFile};

use super::{join_lines, require_file, Ocr, OcrText};
use crate::error::{Error, Result};

pub struct WinOcr;

fn err(e: windows::core::Error) -> Error {
    Error::Ocr(e.message().to_string())
}

impl Ocr for WinOcr {
    fn engine_id(&self) -> &str {
        "windows-media-ocr"
    }

    fn recognize(&self, path: &Path) -> Result<OcrText> {
        require_file(path)?;
        let abs = std::path::absolute(path)?;
        let run = || -> windows::core::Result<Vec<(String, f32)>> {
            let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(abs.as_os_str()))?.get()?;
            let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
            let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
            let (w, h) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
            let max = OcrEngine::MaxImageDimension()?;
            let transform = BitmapTransform::new()?;
            if w.max(h) > max {
                let scale = max as f64 / w.max(h) as f64;
                transform.SetScaledWidth(((w as f64 * scale) as u32).max(1))?;
                transform.SetScaledHeight(((h as f64 * scale) as u32).max(1))?;
            }
            let bitmap = decoder
                .GetSoftwareBitmapTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Premultiplied,
                    &transform,
                    ExifOrientationMode::RespectExifOrientation,
                    ColorManagementMode::DoNotColorManage,
                )?
                .get()?;
            let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
            let result = engine.RecognizeAsync(&bitmap)?.get()?;
            result.Lines()?.into_iter().map(|l| Ok((l.Text()?.to_string(), 1.0))).collect()
        };
        Ok(join_lines(run().map_err(err)?))
    }
}
