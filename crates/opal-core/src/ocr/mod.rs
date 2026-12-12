//! Text recognition. Each OS's built-in engine is used: Apple Vision on macOS, Windows.Media.Ocr on Windows.

mod fake;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(any(target_os = "linux", feature = "ocrs"))]
mod ocrs;
#[cfg(any(target_os = "linux", feature = "ocrs"))]
pub use ocrs::{OcrsOcr, OCR_MODELS};

use std::path::Path;

pub use fake::FakeOcr;

use crate::error::{Error, Result};

/// One recognized line and where it sits on the upright image, as fractions of its width and height
/// (origin top-left), so the viewer can lay selectable text over the photo at any size.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrText {
    /// Lines in reading order, joined with `\n`.
    pub text: String,
    /// The same lines with their boxes.
    pub lines: Vec<TextLine>,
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
    /// Whose text indexing keeps rather than reads again: the fallback's while degraded, else this engine's own.
    fn kept_engine(&self) -> String {
        if self.degraded() {
            format!("{}-fast", self.engine_id())
        } else {
            self.engine_id().to_string()
        }
    }
}

/// Decides when an engine's primary model is broken rather than one image being odd: after
/// [`FallbackTracker::LIMIT`] fallbacks in a row the engine counts as degraded for the rest of the process.
#[derive(Debug, Default)]
pub struct FallbackTracker {
    pub(crate) in_a_row: std::sync::atomic::AtomicUsize,
    pub(crate) degraded: std::sync::atomic::AtomicBool,
}

impl FallbackTracker {
    pub const LIMIT: usize = 3;

    pub fn primary_ok(&self) {
        self.in_a_row.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn fell_back(&self) {
        if self.in_a_row.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 >= Self::LIMIT {
            self.degraded.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn degraded(&self) -> bool {
        self.degraded.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The system's text reader (Vision, Windows OCR). Linux has none: there it's ocrs, from the models in
/// `models_dir` ([`OCR_MODELS`]). `OPAL_OCR=ocrs` uses ocrs anywhere it's built in (the `ocrs` feature), to measure it.
pub fn native_ocr(models_dir: &Path) -> Result<Box<dyn Ocr>> {
    #[cfg(not(any(target_os = "linux", feature = "ocrs")))]
    let _ = models_dir;
    #[cfg(feature = "ocrs")]
    if std::env::var("OPAL_OCR").as_deref() == Ok("ocrs") {
        return Ok(Box::new(OcrsOcr::load(models_dir)?));
    }
    #[cfg(target_os = "macos")]
    return Ok(Box::new(macos::VisionOcr));
    #[cfg(windows)]
    return Ok(Box::new(windows::WinOcr));
    #[cfg(not(any(target_os = "macos", windows)))]
    return Ok(Box::new(OcrsOcr::load(models_dir)?));
    #[allow(unreachable_code)]
    Err(Error::Ocr("no text reader on this platform".into()))
}

/// The line boxes of `h` for the viewer. Text read before boxes were kept gets them now, once: stored only when
/// the engine reads the same words search already has, so the overlay and search never disagree.
pub fn lines_for(store: &crate::store::Store, ocr: &dyn Ocr, h: &crate::types::ContentHash, path: &Path) -> Result<Vec<TextLine>> {
    if let Some(lines) = store.ocr_lines(h)? {
        return Ok(lines);
    }
    let known = store.ocr_text(h)?.unwrap_or_default();
    if known.trim().is_empty() || crate::library::is_video(path) {
        return Ok(vec![]);
    }
    let read = ocr.recognize(path)?;
    if read.text == known {
        store.put_ocr_lines(h, &read.lines)?;
    }
    Ok(read.lines)
}

pub(crate) fn require_file(path: &Path) -> Result<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(Error::Ocr(format!("file not found: {}", path.display())))
    }
}

/// Lines in reading order (with their confidence) into one result.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))] // the system engines' helper
pub(crate) fn join_lines(lines: Vec<(TextLine, f32)>) -> OcrText {
    let confidence = if lines.is_empty() { 1.0 } else { lines.iter().map(|l| l.1).sum::<f32>() / lines.len() as f32 };
    let lines: Vec<TextLine> = lines.into_iter().map(|l| l.0).collect();
    OcrText { text: lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), lines, confidence, engine: None }
}

#[cfg(test)]
mod tests {
    use super::FallbackTracker;

    #[test]
    fn one_odd_image_does_not_degrade() {
        let t = FallbackTracker::default();
        t.fell_back();
        t.primary_ok();
        t.fell_back();
        assert!(!t.degraded());
    }

    #[test]
    fn consecutive_fallbacks_degrade() {
        let t = FallbackTracker::default();
        for _ in 0..3 {
            t.fell_back();
        }
        assert!(t.degraded());
    }
}
