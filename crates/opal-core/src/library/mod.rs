//! Library sources: incremental scanning, hashing, validation and thumbnails.

pub mod adjust;
pub mod decode;
pub mod dupes;
mod import;
pub mod meta;
mod suggest;
pub mod takeout;
pub mod xmp;
mod scan;
mod thumbs;
mod watch;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub use import::{free_space, import, import_label, survey, ImportReport};
pub use scan::{cloud_only, scan_source, ScanReport, IMAGE_EXTENSIONS};
pub use thumbs::{cropped, ensure_display, ensure_edited, forget_copies, thumbnail_path, trim_borders, turned};
/// Longest edge of grid thumbnails.
pub use scan::THUMB_EDGE;
pub use suggest::{suggested_folders, Suggested};
pub use watch::Watcher;

/// Video formats both platforms' system frameworks can read (AVFoundation, Windows media).
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "3gp"];

/// Whether `path` is a video, by extension.
pub fn is_video(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| VIDEO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed)
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> crate::error::Result<()> {
        if self.is_cancelled() {
            Err(crate::error::Error::Cancelled)
        } else {
            Ok(())
        }
    }
}
