//! Folder watching: any image added, changed, moved or removed under a source triggers one debounced rescan.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};

use super::scan::IMAGE_EXTENSIONS;
use crate::error::{Error, Result};

/// Watches source roots until dropped.
pub struct Watcher {
    _inner: RecommendedWatcher,
}

/// Image files, folders (also "Paris.2024") and extension-less paths (folders renamed or removed) matter; hidden files and other types do not.
fn relevant(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    if name.starts_with('.') {
        return false;
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) || path.is_dir(),
        None => true,
    }
}

impl Watcher {
    /// Calls `on_change` once after a burst of relevant events has been quiet for `debounce`.
    /// Roots that do not exist (unplugged drives) are skipped; a rescan re-arms them.
    pub fn start(roots: Vec<PathBuf>, debounce: Duration, on_change: Box<dyn Fn() + Send>) -> Result<Watcher> {
        let (tx, rx) = mpsc::channel::<()>();
        let mut inner = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(e) = res {
                if !matches!(e.kind, EventKind::Access(_)) && e.paths.iter().any(|p| relevant(p)) {
                    let _ = tx.send(());
                }
            }
        })
        .map_err(|e| Error::InvalidInput(format!("cannot watch folders: {e}")))?;
        for root in roots.iter().filter(|r| r.is_dir()) {
            if let Err(e) = inner.watch(root, RecursiveMode::Recursive) {
                tracing::warn!("not watching {}: {e}", root.display());
            }
        }
        std::thread::spawn(move || {
            // Ends when the watcher (and with it the sender) is dropped.
            while rx.recv().is_ok() {
                loop {
                    match rx.recv_timeout(debounce) {
                        Ok(()) => continue,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => {
                            // Stopped mid-burst (e.g. re-armed after indexing): don't lose the change.
                            on_change();
                            return;
                        }
                    }
                }
                on_change();
            }
        });
        Ok(Watcher { _inner: inner })
    }
}
