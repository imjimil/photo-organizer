use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use walkdir::WalkDir;

use super::meta::{self, Meta};
use super::thumbs::{thumbnail_path, write_thumbnail};
use super::CancelToken;
use crate::error::{Error, Result};
use crate::store::{ImageFile, Source, Store, META_VERSION};
use crate::types::{ContentHash, Stage};

/// Every format [`super::decode`] opens, videos included. HEIC/HEIF/AVIF and RAW use the OS decoder; a machine without one
/// (Windows without the HEIF or Raw extension) records a failure with the reason instead of hiding the file.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif", "tif", "tiff", "avif", // raster
    "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "pef", "srw", "3fr", "iiq", "rwl", "x3f", // RAW
    "mp4", "m4v", "mov", "3gp", // video (see `VIDEO_EXTENSIONS`): a poster frame stands in for the pixels
];
pub const THUMB_EDGE: u32 = 512;
/// New files written per batch: large enough to keep every core busy, small enough that the first photos show in seconds.
const SCAN_BATCH: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub added: usize,
    pub unchanged: usize,
    pub moved_or_copied: usize,
    pub missing: usize,
    pub failed: usize,
    /// New photos that are only in iCloud Drive, OneDrive or another cloud folder: left there, not downloaded.
    pub cloud_only: usize,
    /// Files that could not even be read (permissions, vanished mid-scan): `(rel_path, reason)`.
    pub errors: Vec<(String, String)>,
}

pub(super) struct Entry {
    pub(super) rel: String,
    pub(super) abs: PathBuf,
    pub(super) size: u64,
    pub(super) mtime: i64,
    /// Only a placeholder on disk: reading it would download it from the cloud.
    cloud: bool,
}

fn is_hidden(e: &walkdir::DirEntry) -> bool {
    e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.')
}

pub(crate) fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Whether a file is only a placeholder for one in iCloud Drive, OneDrive, Dropbox or Google Drive: its details
/// are on disk, its bytes are not, and opening it would download them. Reading its details (this) never does.
pub fn cloud_only(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const SF_DATALESS: u32 = 0x4000_0000;
        meta.st_flags() & SF_DATALESS != 0
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_OPEN: u32 = 0x4_0000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
        meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = meta;
        false
    }
}

/// `p` under `root`, `/`-separated (`""` for the root itself), as rows store it.
fn rel_of(root: &Path, p: &Path) -> Option<String> {
    Some(p.strip_prefix(root).ok()?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

/// Every photo and video under `root`, and the paths (relative, with why) that could not be read: a folder
/// that refused to open, a file whose details could not be read. What is under those was not seen, not removed.
pub(super) fn list(root: &Path) -> (Vec<Entry>, Vec<(String, String)>) {
    let mut entries = Vec::new();
    let mut unreadable = Vec::new();
    for e in WalkDir::new(root).into_iter().filter_entry(|e| !is_hidden(e)) {
        let read = e.map_err(|err| (err.path().map(Path::to_path_buf), err.to_string())).and_then(|e| {
            if !(e.file_type().is_file() && is_image(e.path())) {
                return Ok(None);
            }
            let meta = e.metadata().map_err(|err| (Some(e.path().to_path_buf()), err.to_string()))?;
            let mtime = meta.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
            Ok(rel_of(root, e.path()).map(|rel| Entry { rel, abs: e.path().to_path_buf(), size: meta.len(), mtime, cloud: cloud_only(&meta) }))
        });
        match read {
            Ok(entry) => entries.extend(entry),
            Err((path, why)) => unreadable.push((path.and_then(|p| rel_of(root, &p)).unwrap_or_default(), why)),
        }
    }
    (entries, unreadable)
}

/// Whether `rel` is `path` or lies under it (`""` is the root: everything does).
fn under(rel: &str, path: &str) -> bool {
    path.is_empty() || rel.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Decodes once to validate the image and write its trimmed thumbnail. Returns original dimensions and,
/// when a thumbnail was written, its dimensions (a cached thumbnail is only measured).
type Size = (u32, u32);

fn validate(abs: &Path, hash: &ContentHash, thumbs: &Path) -> std::result::Result<(Size, Option<Size>), String> {
    let out = thumbnail_path(thumbs, hash);
    if out.exists() {
        return super::decode::dimensions(abs).map(|d| (d, None)).map_err(|e| e.to_string());
    }
    // The size comes from the header; pixels are decoded only as large as the thumbnail needs.
    let size = super::decode::dimensions(abs).map_err(|e| e.to_string())?;
    let img = super::decode::open_max(abs, THUMB_EDGE).map_err(|e| e.to_string())?;
    let t = write_thumbnail(&img, &out, THUMB_EDGE).map_err(|e| e.to_string())?;
    Ok((size, Some(t)))
}

/// Incrementally syncs one source into the store. A missing root marks the source offline and changes nothing else.
pub fn scan_source(store: &Store, source: &Source, thumbs: &Path, cancel: &CancelToken) -> Result<ScanReport> {
    cancel.check()?;
    let mut report = ScanReport::default();
    if !source.path.is_dir() {
        store.set_source_online(&source.id, false)?;
        return Ok(report);
    }
    let mut seen = HashSet::new();
    let mut todo = Vec::new();
    let mut stale = Vec::new();
    let mut unprobed = Vec::new();
    let (entries, unreadable) = list(&source.path);
    for e in entries {
        seen.insert(e.rel.clone());
        if e.cloud {
            // Present (so never "missing"), but not opened: a known photo keeps its row and thumbnail as they are,
            // and a new one waits until it's kept on this device.
            if store.known_file(&source.id, &e.rel)?.is_some() {
                report.unchanged += 1;
            } else {
                report.cloud_only += 1;
            }
            continue;
        }
        match store.known_file(&source.id, &e.rel)? {
            Some((size, mtime, h, meta_v)) if size == e.size && mtime == e.mtime => {
                report.unchanged += 1;
                if !thumbnail_path(thumbs, &h).exists() {
                    stale.push((e.abs.clone(), h.clone()));
                }
                if meta_v < META_VERSION {
                    unprobed.push((e, h, meta_v));
                }
            }
            _ => todo.push(e),
        }
    }
    // New files go in batches, each written before the next is read, so a large folder fills the grid as it is
    // scanned. Per batch: hash everything (reading its metadata while the file is warm), then decode once per
    // distinct content: identical copies share one decode/thumbnail (across batches, via the thumbnail on disk).
    for batch in todo.chunks(SCAN_BATCH) {
        let hashed: Vec<(&Entry, Result<ContentHash>, Meta)> = batch
            .par_iter()
            .map(|e| {
                let h = if cancel.is_cancelled() { Err(Error::Cancelled) } else { ContentHash::from_file(&e.abs) };
                let m = if h.is_ok() { meta::read(&e.abs) } else { Meta::default() };
                (e, h, m)
            })
            .collect();
        cancel.check()?;
        let mut first: HashMap<&ContentHash, &Path> = HashMap::new();
        for (e, h, _) in &hashed {
            if let Ok(h) = h {
                first.entry(h).or_insert(&e.abs);
            }
        }
        let checked: HashMap<&ContentHash, _> = first.into_par_iter().map(|(h, abs)| (h, validate(abs, h, thumbs))).collect();
        cancel.check()?;
        for (h, r) in &checked {
            if let Ok((_, Some((w, ht)))) = r {
                store.put_thumb(h, *w, *ht)?;
            }
        }
        let dims: HashMap<&ContentHash, std::result::Result<Size, String>> =
            checked.iter().map(|(h, r)| (*h, r.as_ref().map(|(d, _)| *d).map_err(Clone::clone))).collect();
        for (e, h, m) in &hashed {
            cancel.check()?; // the source may have just been removed: its rows would fail their foreign key
            let h = match h {
                Ok(h) => h,
                Err(err) => {
                    // Unreadable (permissions, vanished mid-scan): keep any previous row, report, move on.
                    report.failed += 1;
                    report.errors.push((e.rel.clone(), err.to_string()));
                    continue;
                }
            };
            if store.hash_known(h)? {
                report.moved_or_copied += 1;
            } else {
                report.added += 1;
            }
            let d = &dims[h];
            let (width, height) = d.as_ref().map(|&(w, h)| (Some(w), Some(h))).unwrap_or((None, None));
            store.upsert_image(&ImageFile {
                source_id: source.id.clone(),
                rel_path: e.rel.clone(),
                content_hash: h.clone(),
                size: e.size,
                mtime: e.mtime,
                width,
                height,
            })?;
            store.set_meta(&source.id, &e.rel, h, m)?;
            if let Err(err) = d {
                report.failed += 1;
                let reason = format!("unreadable image {}: {err}", e.rel);
                for stage in [Stage::Ocr, Stage::ImageEmbed] {
                    store.mark_failed(stage, h, &reason)?;
                }
            }
        }
    }
    // Thumbnails lost from the cache (or from an older thumbnail version) for unchanged files.
    let regenerated: Vec<_> = stale.par_iter().map(|(abs, h)| (h, validate(abs, h, thumbs))).collect();
    for (h, r) in regenerated {
        if let Ok((_, Some((w, ht)))) = r {
            store.put_thumb(h, w, ht)?;
        }
    }
    probe(store, source, &unprobed, cancel)?;
    if !source.path.is_dir() {
        // Unplugged mid-scan: unseen files are not missing, the drive is.
        store.set_source_online(&source.id, false)?;
        return Ok(report);
    }
    cancel.check()?;
    // What could not be read this time was not seen, but is not gone either (a locked folder, a network hiccup).
    report.missing = store.mark_missing(&source.id, &|rel| seen.contains(rel) || unreadable.iter().any(|(p, _)| under(rel, p)))?;
    report.errors.extend(unreadable);
    store.set_source_scanned(&source.id, report.cloud_only)?;
    tracing::info!(source = %source.name, added = report.added, missing = report.missing, failed = report.failed, "scan finished");
    Ok(report)
}

/// Reads metadata again for unchanged files indexed by an older version. Before version 1, sizes and image
/// vectors were taken before EXIF orientation was applied, so those rotated photos get upright sizes and are
/// analyzed again; later versions only add fields (e.g. XMP ratings).
fn probe(store: &Store, source: &Source, files: &[(Entry, ContentHash, i64)], cancel: &CancelToken) -> Result<()> {
    let read: Vec<(&Entry, &ContentHash, i64, Meta)> = files.par_iter().map(|(e, h, v)| (e, h, *v, meta::read(&e.abs))).collect();
    for (e, h, version, m) in read {
        cancel.check()?;
        if version < 1 && m.facts.orientation != 1 {
            if let Ok((w, ht)) = super::decode::dimensions(&e.abs) {
                store.set_size(&source.id, &e.rel, w, ht)?;
            }
            store.redo_stage(Stage::ImageEmbed, h)?;
            store.redo_stage(Stage::ImageNext, h)?;
        }
        store.set_meta(&source.id, &e.rel, h, &m)?;
    }
    Ok(())
}
