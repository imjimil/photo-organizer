//! Duplicate detection: identical files (same content hash) and near-duplicates (resized, recompressed or
//! lightly cropped copies), which must look alike *and* carry the same words.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::embed::cosine;
use crate::error::Result;
use crate::store::{ImageRow, Store};
use crate::types::{ContentHash, ImageId, VecKind};

/// Image cosine at or above which two images with the same words are copies of each other.
pub const NEAR_DUP: f32 = 0.97;
/// Images without words have nothing else to compare, so they must look almost identical.
const NEAR_DUP_NO_TEXT: f32 = 0.985;

#[derive(Clone, Debug, PartialEq)]
pub struct DupGroup {
    /// Every visible file in the group, identical copies included.
    pub members: Vec<ImageRow>,
}

/// Lowercase letters and digits only, so punctuation and line breaks from OCR do not matter.
fn words(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn find(parent: &mut HashMap<ContentHash, ContentHash>, h: &ContentHash) -> ContentHash {
    let p = parent.get(h).cloned().unwrap_or_else(|| h.clone());
    if &p == h {
        return p;
    }
    let root = find(parent, &p);
    parent.insert(h.clone(), root.clone());
    root
}

fn union(parent: &mut HashMap<ContentHash, ContentHash>, a: &ContentHash, b: &ContentHash) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        parent.insert(ra, rb);
    }
}

/// Where a file really lives, so two rows for one file (overlapping or aliased sources) count once.
fn real_path(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Groups of two or more visible files that are the same quote, largest groups first.
///
/// Near-duplicates must carry the same words, so only images with identical normalized text are compared
/// (stored vectors, in memory); images without words are compared with each other at a stricter threshold.
pub fn duplicate_groups(store: &Store, image_model: &str, threshold: f32) -> Result<Vec<DupGroup>> {
    let mut files: BTreeMap<ContentHash, Vec<ImageRow>> = BTreeMap::new();
    let mut seen_paths = HashSet::new();
    for r in store.recent_images(usize::MAX)? {
        if seen_paths.insert(real_path(&r.abs_path)) {
            files.entry(r.file.content_hash.clone()).or_default().push(r);
        }
    }
    let mut by_text: HashMap<String, Vec<(ContentHash, Vec<f32>)>> = HashMap::new();
    for h in files.keys() {
        let Some(v) = store.vector(VecKind::Image, image_model, h)? else { continue };
        by_text.entry(words(&store.ocr_text(h)?.unwrap_or_default())).or_default().push((h.clone(), v));
    }
    let mut parent: HashMap<ContentHash, ContentHash> = HashMap::new();
    for (text, bucket) in &by_text {
        let min = if text.is_empty() { NEAR_DUP_NO_TEXT.max(threshold) } else { threshold };
        for (i, (a, va)) in bucket.iter().enumerate() {
            for (b, vb) in &bucket[i + 1..] {
                if cosine(va, vb) >= min {
                    union(&mut parent, a, b);
                }
            }
        }
    }
    let mut groups: BTreeMap<ContentHash, Vec<ImageRow>> = BTreeMap::new();
    let hashes: Vec<ContentHash> = files.keys().cloned().collect();
    for h in hashes {
        let root = find(&mut parent, &h);
        groups.entry(root).or_default().extend(files.remove(&h).unwrap_or_default());
    }
    let mut out: Vec<DupGroup> = groups.into_values().filter(|m| m.len() >= 2).map(|members| DupGroup { members }).collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.members.len()));
    Ok(out)
}

/// Validates a "move to Trash" request against the current groups and returns the files to move.
/// Each requested id must belong to a group; per group, across all lists, at least one file must stay, and no
/// file to trash may be the same file on disk as one that stays.
pub fn files_to_trash(groups: &[DupGroup], requested: &[Vec<i64>]) -> std::result::Result<Vec<PathBuf>, String> {
    const CHANGED: &str = "These duplicates changed. Review them again.";
    let ids: HashSet<i64> = requested.iter().flatten().copied().collect();
    let mut found = HashSet::new();
    let mut out = Vec::new();
    for g in groups {
        let (go, stay): (Vec<&ImageRow>, Vec<&ImageRow>) = g.members.iter().partition(|m| ids.contains(&m.id.0));
        if go.is_empty() {
            continue;
        }
        if stay.is_empty() {
            return Err("At least one copy of each quote must stay.".into());
        }
        let kept: HashSet<PathBuf> = stay.iter().map(|m| real_path(&m.abs_path)).collect();
        if go.iter().any(|m| kept.contains(&real_path(&m.abs_path))) {
            return Err("That copy is the same file as the one being kept.".into());
        }
        found.extend(go.iter().map(|m| m.id.0));
        out.extend(go.iter().map(|m| m.abs_path.clone()));
    }
    if found.len() != ids.len() {
        return Err(CHANGED.into());
    }
    Ok(out)
}

/// The files to move to the Trash so one copy remains: the keeper is the first member that is a favorite or
/// in an album, else the largest, else the oldest. Never returns every member.
pub fn trash_plan(store: &Store, group: &DupGroup) -> Result<Vec<ImageId>> {
    let mut keep: Option<&ImageRow> = None;
    for m in &group.members {
        if m.favorite || !store.albums_for(&m.file.content_hash)?.is_empty() {
            keep = Some(m);
            break;
        }
    }
    let area = |m: &ImageRow| u64::from(m.file.width.unwrap_or(0)) * u64::from(m.file.height.unwrap_or(0));
    let keep = keep
        .or_else(|| group.members.iter().max_by(|a, b| area(a).cmp(&area(b)).then(b.file.mtime.cmp(&a.file.mtime))))
        .map(|m| m.id.clone());
    Ok(group.members.iter().map(|m| m.id.clone()).filter(|id| Some(id) != keep.as_ref()).collect())
}
