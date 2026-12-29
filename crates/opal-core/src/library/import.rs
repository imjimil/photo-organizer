//! Import: copies photos and videos from a camera card, phone or any folder into a library folder, filed by
//! the day they were taken (`2023/2023-07-14/IMG_0001.JPG`). The source is only read.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use chrono::{Local, TimeZone};

use super::scan::{list, Entry};
use super::{is_video, meta, CancelToken};
use crate::error::Result;
use crate::store::Store;
use crate::types::ContentHash;

#[derive(Debug, Default, PartialEq)]
pub struct ImportReport {
    pub copied: usize,
    /// Already in the library, or already copied by an earlier import.
    pub already: usize,
    /// Files that could not be copied, with why.
    pub failed: Vec<(PathBuf, String)>,
    /// Stopped before the end; what was copied stays (whole files only).
    pub stopped: bool,
    /// The content of each file this run copied in (not what was already there).
    pub hashes: Vec<ContentHash>,
}

/// Copies every photo and video under `from` that the library does not hold into `to`, by capture day (the
/// file's date when it has none). A Live Photo's motion goes beside its still, under the same name. Names
/// that are taken get " (2)", " (3)"…; nothing is overwritten. `progress(done, total)` follows along;
/// `cancel` stops it between files.
pub fn import(store: &Store, from: &Path, to: &Path, cancel: &CancelToken, progress: &dyn Fn(usize, usize)) -> Result<ImportReport> {
    let (mut entries, unreadable) = list(from);
    // Stills first, so a motion file can follow the still it belongs to.
    entries.sort_by(|a, b| is_video(&a.abs).cmp(&is_video(&b.abs)).then_with(|| a.rel.cmp(&b.rel)));
    // A folder that would not open is told, or its photos would be thought safe to wipe from the card.
    let mut report = ImportReport { failed: unreadable.into_iter().map(|(rel, why)| (from.join(rel), why)).collect(), ..Default::default() };
    let mut seen = HashSet::new();
    // Where each still went, by its name on the card without extension (lowercased): "dcim/100apple/img_0001".
    let mut stills: HashMap<String, PathBuf> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        progress(i, entries.len());
        if cancel.check().is_err() {
            report.stopped = true;
            return Ok(report);
        }
        match copy_in(store, e, to, &mut seen, &mut stills) {
            Ok(Some(h)) => {
                report.copied += 1;
                report.hashes.push(h);
            }
            Ok(None) => report.already += 1,
            Err(err) => report.failed.push((e.abs.clone(), err.to_string())),
        }
    }
    progress(entries.len(), entries.len());
    Ok(report)
}

fn stem_key(rel: &str) -> String {
    rel.rsplit_once('.').map_or(rel, |(s, _)| s).to_lowercase()
}

/// Copies one file and returns its content; None when the library or the destination already has it.
fn copy_in(store: &Store, e: &Entry, to: &Path, seen: &mut HashSet<ContentHash>, stills: &mut HashMap<String, PathBuf>) -> Result<Option<ContentHash>> {
    let h = ContentHash::from_file(&e.abs)?;
    // What was moved to the Trash or deleted comes in again.
    if store.hash_present(&h)? || !seen.insert(h.clone()) {
        return Ok(None);
    }
    let name = e.abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ext) = name.rsplit_once('.').map_or((name.as_str(), ""), |(s, x)| (s, x));
    let base = match stills.get(&stem_key(&e.rel)).filter(|_| is_video(&e.abs)) {
        Some(still) => still.clone(),
        None => {
            let secs = meta::read(&e.abs).taken_at.unwrap_or(e.mtime);
            let day = Local.timestamp_opt(secs, 0).earliest().unwrap_or_else(|| Local.timestamp_opt(0, 0).unwrap());
            to.join(day.format("%Y").to_string()).join(day.format("%Y-%m-%d").to_string()).join(stem)
        }
    };
    let with_ext = |p: &Path| if ext.is_empty() { p.to_path_buf() } else { PathBuf::from(format!("{}.{ext}", p.display())) };
    let mut n = 1;
    let (dest, dest_base) = loop {
        let candidate_base = if n == 1 { base.clone() } else { PathBuf::from(format!("{} ({n})", base.display())) };
        let candidate = with_ext(&candidate_base);
        if !candidate.exists() {
            break (candidate, candidate_base);
        }
        if ContentHash::from_file(&candidate)? == h {
            stills.insert(stem_key(&e.rel), candidate_base);
            return Ok(None); // copied by an earlier import the library has not scanned yet
        }
        n += 1;
    };
    std::fs::create_dir_all(dest.parent().expect("a day folder"))?;
    // Copy under a temporary name, then rename: an interrupted import never leaves a half file that looks whole.
    let part = PathBuf::from(format!("{}.opal-part", dest.display()));
    let copied = (|| {
        std::fs::copy(&e.abs, &part)?;
        std::fs::File::options().write(true).open(&part)?.set_modified(UNIX_EPOCH + Duration::from_secs(e.mtime.max(0) as u64))?;
        std::fs::rename(&part, &dest)
    })();
    if let Err(err) = copied {
        let _ = std::fs::remove_file(&part);
        return Err(err.into());
    }
    if !is_video(&e.abs) {
        stills.insert(stem_key(&e.rel), dest_base);
    }
    Ok(Some(h))
}

/// What to call an import from `from`, and whether it's a camera card: a card is a volume (`/Volumes/EOS_DIGITAL`)
/// or a folder holding the camera's `DCIM`, named for the volume or that folder; any other folder by its name.
pub fn import_label(from: &Path) -> (&'static str, String) {
    let dcim = from.file_name().is_some_and(|n| n.eq_ignore_ascii_case("dcim"));
    let at = if dcim { from.parent().unwrap_or(from) } else { from };
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    // A Mac volume: /Volumes/<name>/…
    let mut parts = from.components();
    if let (Some(std::path::Component::RootDir), Some(vol), Some(volume)) = (parts.next(), parts.next(), parts.next()) {
        if vol.as_os_str() == "Volumes" {
            return ("card", volume.as_os_str().to_string_lossy().into_owned());
        }
    }
    match name(at) {
        Some(n) => (if dcim { "card" } else { "folder" }, n),
        // A drive's root (E:\DCIM on Windows).
        None => ("card", format!("Card ({})", at.display().to_string().trim_end_matches(['\\', '/']))),
    }
}

/// What importing `from` would look at: how many photos and videos, and their size.
pub fn survey(from: &Path) -> (usize, u64) {
    let entries = list(from).0;
    (entries.len(), entries.iter().map(|e| e.size).sum())
}

/// Free space on the disk `path` is on, when it can be told.
pub fn free_space(path: &Path) -> Option<u64> {
    // Windows canonical paths start with \\?\ and mount points don't.
    let path = PathBuf::from(path.canonicalize().ok()?.to_string_lossy().trim_start_matches(r"\\?\"));
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks.iter().filter(|d| path.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space())
}
