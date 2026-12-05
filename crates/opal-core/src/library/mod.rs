//! Library sources: incremental scanning, hashing, validation and thumbnails.

pub mod decode;
pub mod dupes;
pub mod meta;
mod scan;
mod thumbs;
mod watch;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub use scan::{scan_source, ScanReport, IMAGE_EXTENSIONS};
pub use thumbs::{ensure_thumbnail, thumbnail_path, trim_borders};
pub use watch::Watcher;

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
