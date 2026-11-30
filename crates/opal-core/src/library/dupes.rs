//! Duplicate detection: identical files (same content hash) and near-duplicates (resized, recompressed or
//! lightly cropped copies), which must look alike *and* carry the same words.
use std::collections::{BTreeMap, HashMap};

use crate::error::{Error, Result};
use crate::store::{ImageRow, Store};
use crate::types::{ContentHash, ImageId, VecKind};

/// Image cosine at or above which two images with the same words are copies of each other.
pub const NEAR_DUP: f32 = 0.97;
/// Images without words have nothing else to compare, so they must look almost identical.
const NEAR_DUP_NO_TEXT: f32 = 0.985;
const NEIGHBOURS: usize = 8;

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

/// Groups of two or more visible files that are the same quote, largest groups first.
pub fn duplicate_groups(store: &Store, image_model: &str, threshold: f32) -> Result<Vec<DupGroup>> {
    let rows = store.recent_images(usize::MAX)?;
    let mut files: BTreeMap<ContentHash, Vec<ImageRow>> = BTreeMap::new();
    for r in rows {
        files.entry(r.file.content_hash.clone()).or_default().push(r);
    }
    let mut parent: HashMap<ContentHash, ContentHash> = HashMap::new();
    let mut text: HashMap<ContentHash, String> = HashMap::new();
    for h in files.keys() {
        text.insert(h.clone(), words(&store.ocr_text(h)?.unwrap_or_default()));
    }
    for h in files.keys() {
        let Some(v) = store.vector(VecKind::Image, image_model, h)? else { continue };
        let near = match store.knn(VecKind::Image, image_model, &v, NEIGHBOURS) {
            Ok(n) => n,
            Err(Error::NotFound(_)) => break,
            Err(e) => return Err(e),
        };
        for (other, cos) in near {
            if &other == h || !files.contains_key(&other) || cos < threshold {
                continue;
            }
            let (a, b) = (&text[h], &text[&other]);
            let same = if a.is_empty() && b.is_empty() { cos >= NEAR_DUP_NO_TEXT } else { a == b };
            if same {
                union(&mut parent, h, &other);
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
