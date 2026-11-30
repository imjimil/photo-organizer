use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use walkdir::WalkDir;

use super::thumbs::{thumbnail_path, write_thumbnail};
use super::CancelToken;
use crate::error::Result;
use crate::store::{ImageFile, Source, Store};
use crate::types::{ContentHash, Stage};

pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const THUMB_EDGE: u32 = 512;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub added: usize,
    pub unchanged: usize,
    pub moved_or_copied: usize,
    pub missing: usize,
    pub failed: usize,
}

struct Entry {
    rel: String,
    abs: PathBuf,
    size: u64,
    mtime: i64,
}

struct Hashed {
    entry: Entry,
    hash: ContentHash,
    dims: std::result::Result<(u32, u32), String>,
}

fn is_hidden(e: &walkdir::DirEntry) -> bool {
    e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.')
}

fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn list(root: &Path) -> Vec<Entry> {
    WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| !is_hidden(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_image(e.path()))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
            let rel = e.path().strip_prefix(root).ok()?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            Some(Entry { rel, abs: e.path().to_path_buf(), size: meta.len(), mtime })
        })
        .collect()
}

/// Hashes the file, then decodes it once to validate it and write its thumbnail (skipped when cached).
fn hash_and_validate(entry: Entry, thumbs: &Path) -> Result<Hashed> {
    let hash = ContentHash::from_file(&entry.abs)?;
    let decode = || -> std::result::Result<(u32, u32), String> {
        if thumbnail_path(thumbs, &hash).exists() {
            return image::image_dimensions(&entry.abs).map_err(|e| e.to_string());
        }
        let img = image::open(&entry.abs).map_err(|e| e.to_string())?;
        write_thumbnail(&img, &thumbnail_path(thumbs, &hash), THUMB_EDGE).map_err(|e| e.to_string())?;
        Ok((img.width(), img.height()))
    };
    let dims = decode();
    Ok(Hashed { entry, hash, dims })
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
    for e in list(&source.path) {
        seen.insert(e.rel.clone());
        match store.known_file(&source.id, &e.rel)? {
            Some((size, mtime, _)) if size == e.size && mtime == e.mtime => report.unchanged += 1,
            _ => todo.push(e),
        }
    }
    let hashed: Vec<Result<Hashed>> = todo
        .into_par_iter()
        .map(|e| {
            cancel.check()?;
            hash_and_validate(e, thumbs)
        })
        .collect();
    for h in hashed {
        let h = h?;
        if store.hash_known(&h.hash)? {
            report.moved_or_copied += 1;
        } else {
            report.added += 1;
        }
        let (width, height) = h.dims.as_ref().map(|&(w, h)| (Some(w), Some(h))).unwrap_or((None, None));
        store.upsert_image(&ImageFile {
            source_id: source.id.clone(),
            rel_path: h.entry.rel.clone(),
            content_hash: h.hash.clone(),
            size: h.entry.size,
            mtime: h.entry.mtime,
            width,
            height,
        })?;
        if let Err(e) = &h.dims {
            report.failed += 1;
            let reason = format!("unreadable image {}: {e}", h.entry.rel);
            for stage in [Stage::Ocr, Stage::ImageEmbed] {
                store.mark_failed(stage, &h.hash, &reason)?;
            }
        }
    }
    cancel.check()?;
    report.missing = store.mark_missing(&source.id, &seen)?;
    store.set_source_scanned(&source.id)?;
    Ok(report)
}
