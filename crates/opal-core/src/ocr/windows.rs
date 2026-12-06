use std::path::Path;

use windows::core::HSTRING;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::{FileAccessMode, StorageFile};

use super::{join_lines, require_file, Ocr, OcrText, TextLine};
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
        let run = || -> windows::core::Result<Vec<(TextLine, f32)>> {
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
            // Word boxes are pixels of the upright (EXIF-applied) bitmap; a line's box is their union.
            let (bw, bh) = (bitmap.PixelWidth()?.max(1) as f32, bitmap.PixelHeight()?.max(1) as f32);
            let mut lines = Vec::new();
            for l in result.Lines()? {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for w in l.Words()? {
                    let r = w.BoundingRect()?;
                    (x0, y0, x1, y1) = (x0.min(r.X), y0.min(r.Y), x1.max(r.X + r.Width), y1.max(r.Y + r.Height));
                }
                let text = l.Text()?.to_string();
                let line = if x0 <= x1 {
                    TextLine { text, x: x0 / bw, y: y0 / bh, w: (x1 - x0) / bw, h: (y1 - y0) / bh }
                } else {
                    TextLine { text, ..Default::default() }
                };
                lines.push((line, 1.0));
            }
            Ok(lines)
        };
        Ok(join_lines(run().map_err(err)?))
    }
}
