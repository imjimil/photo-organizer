use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use objc2::rc::autoreleasepool;
use objc2::AllocAnyThread;
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

use super::{join_lines, require_file, FallbackTracker, Ocr, OcrText};
use crate::error::{Error, Result};

pub struct VisionOcr;

impl Ocr for VisionOcr {
    fn engine_id(&self) -> &str {
        "apple-vision"
    }

    /// Accurate model first; if Vision fails to run it (seen on macOS 27.2 as an `e5rt` error 13 while the
    /// fast model still works), fall back to the fast model and mark the text for a later redo. After
    /// several fallbacks in a row (not one odd image) this process goes straight to the fast model.
    fn recognize(&self, path: &Path) -> Result<OcrText> {
        require_file(path)?;
        let fast = |t: OcrText| OcrText { engine: Some(FAST_ENGINE), ..t };
        if self.degraded() {
            return recognize(path, VNRequestTextRecognitionLevel::Fast).map(fast);
        }
        match recognize(path, VNRequestTextRecognitionLevel::Accurate) {
            Ok(t) => {
                FALLBACKS.primary_ok();
                Ok(t)
            }
            Err(accurate) => match recognize(path, VNRequestTextRecognitionLevel::Fast) {
                Ok(t) => {
                    FALLBACKS.fell_back();
                    Ok(fast(t))
                }
                Err(_) => Err(accurate), // the image itself is unreadable
            },
        }
    }

    fn degraded(&self) -> bool {
        FALLBACKS.degraded()
    }
}

/// Process-wide: degraded once the accurate model failed (and the fast one worked) several images in a row.
static FALLBACKS: FallbackTracker = FallbackTracker { in_a_row: AtomicUsize::new(0), degraded: AtomicBool::new(false) };
const FAST_ENGINE: &str = "apple-vision-fast";

fn recognize(path: &Path, level: VNRequestTextRecognitionLevel) -> Result<OcrText> {
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(level);
        request.setUsesLanguageCorrection(true);
        request.setAutomaticallyDetectsLanguage(true);
        // SAFETY: an empty options dictionary is always valid.
        let handler = unsafe {
            VNImageRequestHandler::initWithURL_options(
                VNImageRequestHandler::alloc(),
                &url,
                &NSDictionary::new(),
            )
        };
        let requests = NSArray::from_slice(&[AsRef::<VNRequest>::as_ref(&*request)]);
        handler
            .performRequests_error(&requests)
            .map_err(|e| Error::Ocr(e.localizedDescription().to_string()))?;

        // Vision boxes are normalized with origin bottom-left: sort top-to-bottom, then left-to-right.
        let mut lines: Vec<(f64, f64, String, f32)> = Vec::new();
        for obs in request.results().iter().flat_map(|r| r.iter()) {
            if let Some(best) = obs.topCandidates(1).firstObject() {
                // SAFETY: boundingBox is a plain struct getter on a live observation.
                let bb = unsafe { obs.boundingBox() };
                lines.push((
                    bb.origin.y + bb.size.height,
                    bb.origin.x,
                    best.string().to_string(),
                    best.confidence(),
                ));
            }
        }
        lines.sort_by(|a, b| {
            ((b.0 * 50.0).round(), a.1)
                .partial_cmp(&((a.0 * 50.0).round(), b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(join_lines(lines.into_iter().map(|l| (l.2, l.3)).collect()))
    })
}
