//! Text recognition. Each OS's built-in engine is used: Apple Vision on macOS, Windows.Media.Ocr on Windows.

mod fake;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::path::Path;

pub use fake::FakeOcr;

use crate::error::{Error, Result};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrText {
    /// Lines in reading order, joined with `\n`.
    pub text: String,
    /// Mean line confidence in 0..=1 (1.0 when the engine reports none).
    pub confidence: f32,
    /// Set when a fallback engine produced the text (e.g. Vision's fast model after the accurate one failed).
    /// Recorded instead of [`Ocr::engine_id`], so the next run with a working primary engine redoes it.
    pub engine: Option<&'static str>,
}

pub trait Ocr: Send + Sync {
    fn engine_id(&self) -> &str;
    fn recognize(&self, path: &Path) -> Result<OcrText>;
    /// True once the primary engine has failed in this process and results come from a fallback
    /// (recorded as `<engine_id>-fast`). Indexing then keeps existing fallback text instead of redoing it.
    fn degraded(&self) -> bool {
        false
    }
}

pub fn native_ocr() -> Result<Box<dyn Ocr>> {
    #[cfg(target_os = "macos")]
    return Ok(Box::new(macos::VisionOcr));
    #[cfg(windows)]
    return Ok(Box::new(windows::WinOcr));
    #[allow(unreachable_code)]
    Err(Error::Ocr("no native OCR engine on this platform".into()))
}

pub(crate) fn require_file(path: &Path) -> Result<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(Error::Ocr(format!("file not found: {}", path.display())))
    }
}

pub(crate) fn join_lines(lines: Vec<(String, f32)>) -> OcrText {
    let confidence = if lines.is_empty() { 1.0 } else { lines.iter().map(|l| l.1).sum::<f32>() / lines.len() as f32 };
    OcrText { text: lines.into_iter().map(|l| l.0).collect::<Vec<_>>().join("\n"), confidence, engine: None }
}
