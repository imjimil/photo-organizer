//! Folders that likely hold photos, offered when adding one: Pictures and the cloud drives' folders.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Suggested {
    pub name: String,
    pub path: PathBuf,
    /// A cloud drive's folder: photos there may be online only (see `scan::cloud_only`).
    pub cloud: bool,
}

/// The folders under `home` that exist and aren't in (or inside) one of `added`. `onedrive` is Windows'
/// `OneDrive` variable, where OneDrive keeps its folder (its name varies by account).
pub fn suggested_folders(home: &Path, onedrive: Option<&Path>, added: &[PathBuf]) -> Vec<Suggested> {
    let mut out: Vec<(&str, PathBuf, bool)> = vec![("Pictures", home.join("Pictures"), false)];
    if cfg!(target_os = "macos") {
        out.push(("iCloud Drive", home.join("Library/Mobile Documents/com~apple~CloudDocs"), true));
        // Dropbox, Google Drive, OneDrive and Box live under CloudStorage as "<Provider>-<account>".
        let mut stored: Vec<PathBuf> = std::fs::read_dir(home.join("Library/CloudStorage")).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        stored.sort();
        for (name, prefix) in [("Dropbox", "Dropbox"), ("Google Drive", "GoogleDrive"), ("OneDrive", "OneDrive"), ("Box", "Box")] {
            for p in stored.iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))) {
                // Google Drive's own files are in "My Drive"; the account folder also holds shared drives.
                let mine = p.join("My Drive");
                out.push((name, if mine.is_dir() { mine } else { p.clone() }, true));
            }
        }
    } else {
        if let Some(o) = onedrive {
            out.push(("OneDrive", o.to_path_buf(), true));
        }
        out.push(("Dropbox", home.join("Dropbox"), true));
        out.push(("Google Drive", home.join("Google Drive"), true));
    }
    out.into_iter()
        .filter(|(_, p, _)| p.is_dir() && !added.iter().any(|a| p.starts_with(a)))
        .map(|(name, path, cloud)| Suggested { name: name.into(), path, cloud })
        .collect()
}
