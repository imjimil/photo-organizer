//! Phones and cameras connected over USB, for Import: listed by name, their photos and videos copied into a
//! staging folder that is then imported like a camera card (dates, skipping what's already in the library,
//! Live Photos kept together). Windows: Windows.Media.Import. Mac: ImageCaptureCore (`phone_mac.rs`).
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use opal_core::library::CancelToken;
use tauri::AppHandle;

#[derive(serde::Serialize, Clone, Debug)]
pub struct Phone {
    pub id: String,
    pub name: String,
}

/// A file copied off the phone into the staging folder, with its identity across imports when the platform
/// gives one (the Mac), so the next import can skip it without copying.
pub struct Staged {
    pub key: Option<String>,
    pub path: PathBuf,
}

/// Connected devices that hold photos. Empty when there are none or this computer can't import from them.
pub fn list(app: &AppHandle) -> Result<Vec<Phone>, String> {
    #[cfg(windows)]
    return {
        let _ = app;
        win::list()
    };
    #[cfg(target_os = "macos")]
    return crate::phone_mac::list(app);
    #[allow(unreachable_code)]
    {
        let _ = app;
        Ok(Vec::new())
    }
}

/// What Import would copy from the device: how many photos and videos, their size, and how many an earlier
/// import already brought in (None where the platform can't tell).
pub fn survey(app: &AppHandle, id: &str, known: &HashSet<String>, cancel: &CancelToken) -> Result<(usize, Option<u64>, Option<usize>), String> {
    #[cfg(windows)]
    return {
        let _ = (app, known, cancel);
        win::survey(id).map(|(n, bytes)| (n, Some(bytes), None))
    };
    #[cfg(target_os = "macos")]
    return crate::phone_mac::survey(app, id, known, cancel).map(|(n, bytes, already)| (n, Some(bytes), Some(already)));
    #[allow(unreachable_code)]
    {
        let _ = (app, id, known, cancel);
        Err("Importing from a phone isn't available here. Copy its photos to a folder and import that.".into())
    }
}

/// Copies the device's photos and videos into `dir`, handing each batch to `batch` (which files and clears it).
/// Files whose key is in `known` are skipped without copying; returns how many were.
pub fn download(
    app: &AppHandle,
    id: &str,
    dir: &Path,
    cancel: &CancelToken,
    progress: &(dyn Fn(usize, usize) + Sync),
    known: &HashSet<String>,
    batch: &mut dyn FnMut(Vec<Staged>) -> Result<(), String>,
) -> Result<usize, String> {
    #[cfg(windows)]
    return {
        let _ = (app, known);
        // Windows copies everything in one go; it's filed as one batch.
        win::download(id, dir, cancel, progress).and_then(|()| batch(Vec::new())).map(|()| 0)
    };
    #[cfg(target_os = "macos")]
    return crate::phone_mac::download(app, id, dir, cancel, progress, known, batch);
    #[allow(unreachable_code)]
    {
        let _ = (app, id, dir, cancel, progress, known, batch);
        Err("Importing from a phone isn't available here. Copy its photos to a folder and import that.".into())
    }
}

#[cfg(windows)]
mod win {
    use std::path::Path;

    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    use windows::core::HSTRING;
    use windows::Media::Import::{PhotoImportContentTypeFilter, PhotoImportImportItemsResult, PhotoImportProgress, PhotoImportItemSelectionMode, PhotoImportManager, PhotoImportSource, PhotoImportSubfolderCreationMode};
    use windows::Storage::StorageFolder;
    use windows_future::AsyncOperationProgressHandler;

    use super::Phone;
    use opal_core::library::CancelToken;

    fn e(err: windows::core::Error) -> String {
        err.message().to_string()
    }

    pub fn list() -> Result<Vec<Phone>, String> {
        if !PhotoImportManager::IsSupportedAsync().and_then(|op| op.get()).map_err(e)? {
            return Ok(Vec::new());
        }
        let sources = PhotoImportManager::FindAllSourcesAsync().and_then(|op| op.get()).map_err(e)?;
        Ok(sources.into_iter().filter_map(|s| Some(Phone { id: s.Id().ok()?.to_string(), name: s.DisplayName().ok()?.to_string() })).collect())
    }

    pub fn survey(id: &str) -> Result<(usize, u64), String> {
        let gone = |_| "The phone was disconnected. Connect it, unlock it, and try again.".to_string();
        let source = PhotoImportSource::FromIdAsync(&HSTRING::from(id)).and_then(|op| op.get()).map_err(gone)?;
        let found = source.CreateImportSession().map_err(e)?.FindItemsAsync(PhotoImportContentTypeFilter::ImagesAndVideos, PhotoImportItemSelectionMode::SelectAll).and_then(|op| op.get()).map_err(e)?;
        Ok((found.SelectedTotalCount().map_err(e)? as usize, found.SelectedTotalSizeInBytes().map_err(e)?))
    }

    pub fn download(id: &str, dir: &Path, cancel: &CancelToken, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<(), String> {
        let gone = |_| "The phone was disconnected. Connect it, unlock it, and try again.".to_string();
        let source = PhotoImportSource::FromIdAsync(&HSTRING::from(id)).and_then(|op| op.get()).map_err(gone)?;
        let session = source.CreateImportSession().map_err(e)?;
        let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.as_os_str())).and_then(|op| op.get()).map_err(e)?;
        session.SetDestinationFolder(&folder).map_err(e)?;
        session.SetAppendSessionDateToDestinationFolder(false).map_err(e)?;
        session.SetSubfolderCreationMode(PhotoImportSubfolderCreationMode::DoNotCreateSubfolders).map_err(e)?;
        // Everything: Opal's own import skips what the library holds, by content.
        let found = session.FindItemsAsync(PhotoImportContentTypeFilter::ImagesAndVideos, PhotoImportItemSelectionMode::SelectAll).and_then(|op| op.get()).map_err(e)?;
        let total = found.SelectedTotalCount().map_err(e)? as usize;
        if total == 0 {
            return Ok(());
        }
        let op = found.ImportItemsAsync().map_err(e)?;
        // Windows reports progress on its own thread; the count is read back here, beside Stop.
        let imported = std::sync::Arc::new(AtomicUsize::new(0));
        let seen = imported.clone();
        let _ = op.SetProgress(&AsyncOperationProgressHandler::<PhotoImportImportItemsResult, PhotoImportProgress>::new(move |_, p| {
            seen.store(p.ItemsImported as usize, Relaxed);
            Ok(())
        }));
        let done = AtomicBool::new(false);
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut shown = usize::MAX;
                while !done.load(Relaxed) {
                    if cancel.check().is_err() {
                        let _ = op.Cancel();
                        return;
                    }
                    let n = imported.load(Relaxed).min(total);
                    if n != shown {
                        progress(n, total);
                        shown = n;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            });
            let r = op.get();
            done.store(true, Relaxed);
            r
        });
        if cancel.check().is_err() {
            return Err("stopped".into());
        }
        result.map(|_| ()).map_err(e)
    }
}
