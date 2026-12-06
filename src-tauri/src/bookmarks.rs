//! In the Mac App Store's sandbox, access to a folder the user picked ends when the app quits. A security-scoped
//! bookmark, saved when the folder is picked, brings that access back at the next launch. Outside the sandbox
//! (the GitHub build) the bookmarks are harmless.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use objc2::runtime::Bool;
use objc2_foundation::{NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL};

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("bookmarks.json")
}

fn load(data_dir: &Path) -> HashMap<PathBuf, Vec<u8>> {
    std::fs::read(file(data_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn store(data_dir: &Path, all: &HashMap<PathBuf, Vec<u8>>) {
    if let Ok(json) = serde_json::to_vec(all) {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(file(data_dir), json);
    }
}

fn bookmark(folder: &Path) -> Option<Vec<u8>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
    url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(NSURLBookmarkCreationOptions::WithSecurityScope, None, None)
        .ok()
        .map(|d| d.to_vec())
}

/// Remembers access to a folder the user just picked (while that access is still granted).
pub fn remember(data_dir: &Path, folder: &Path) {
    let Some(data) = bookmark(folder) else {
        tracing::warn!("no bookmark for {}", folder.display());
        return;
    };
    let mut all = load(data_dir);
    all.insert(folder.to_path_buf(), data);
    store(data_dir, &all);
}

/// Reopens every remembered folder for the life of the app, returning how many. Call before anything reads them.
// shortcut: bookmarks of folders removed from the library are kept (they only reopen access); prune if the file grows.
pub fn reopen(data_dir: &Path) -> usize {
    let mut all = load(data_dir);
    let (mut changed, mut open) = (false, 0);
    for (folder, data) in all.iter_mut() {
        let mut stale = Bool::NO;
        let opts = NSURLBookmarkResolutionOptions::WithSecurityScope | NSURLBookmarkResolutionOptions::WithoutUI;
        // SAFETY: `stale` outlives the call, as the out-pointer requires.
        let url = unsafe { NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(&NSData::with_bytes(data), opts, None, &mut stale) };
        let Ok(url) = url else {
            tracing::warn!("bookmark for {} no longer resolves", folder.display());
            continue;
        };
        // SAFETY: plain Foundation call on a file URL. Never stopped: the library reads these folders until quit.
        if !unsafe { url.startAccessingSecurityScopedResource() } {
            tracing::warn!("no access to {}", folder.display());
            continue;
        }
        open += 1;
        if stale.as_bool() {
            if let Some(fresh) = bookmark(folder) {
                *data = fresh;
                changed = true;
            }
        }
    }
    if changed {
        store(data_dir, &all);
    }
    open
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_remembered_folder_reopens() {
        let data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        super::remember(data.path(), folder.path());
        assert_eq!(super::reopen(data.path()), 1);
    }
}
