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
    for (text, bucket) in by_text {
        let min = if text.is_empty() { NEAR_DUP_NO_TEXT.max(threshold) } else { threshold };
        let (hashes, vectors): (Vec<ContentHash>, Vec<Vec<f32>>) = bucket.into_iter().unzip();
        for (i, j) in near_links(&vectors, min) {
            union(&mut parent, &hashes[i], &hashes[j]);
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

/// Up to this many vectors every pair is compared; beyond, only those that share a hash band.
const EXACT_UP_TO: usize = 1500;
/// Random-hyperplane hashing: vectors whose bits agree in any one band are compared. At cosine 0.97 a bit
/// differs 8% of the time, so a near copy shares at least one of 24 sixteen-bit bands with odds above 99.9%.
const BANDS: usize = 24;
const BAND_BITS: usize = 16;

/// A standard normal number from a deterministic generator (splitmix64, Box–Muller).
fn gaussian(seed: &mut u64) -> f32 {
    let mut uniform = || {
        *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let (u, v) = (uniform().max(f64::MIN_POSITIVE), uniform());
    ((-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()) as f32
}

/// Pairs `(i, j)`, `i < j`, that join every group of vectors with cosine at least `min` to each other (a
/// spanning set: transitively, not every close pair). Small sets compare every pair; big ones only pairs that
/// land in the same bucket of some band, so a 50,000-photo library is not 1.25 billion comparisons.
fn near_links(vs: &[Vec<f32>], min: f32) -> Vec<(usize, usize)> {
    let mut parent: Vec<usize> = (0..vs.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut links = Vec::new();
    let mut link_all = |members: &[usize], parent: &mut Vec<usize>| {
        for (a, &i) in members.iter().enumerate() {
            for &j in &members[a + 1..] {
                let (ri, rj) = (root(parent, i), root(parent, j));
                if ri != rj && cosine(&vs[i], &vs[j]) >= min {
                    parent[ri] = rj;
                    links.push((i.min(j), i.max(j)));
                }
            }
        }
    };
    if vs.len() <= EXACT_UP_TO {
        link_all(&(0..vs.len()).collect::<Vec<_>>(), &mut parent);
        return links;
    }
    // Centre first: image embeddings crowd one side of the sphere, and hyperplanes through the middle of
    // the crowd split it far better than ones through the origin.
    let dim = vs[0].len();
    let mean: Vec<f32> = (0..dim).map(|d| vs.iter().map(|v| v[d]).sum::<f32>() / vs.len() as f32).collect();
    let centred: Vec<Vec<f32>> = vs.iter().map(|v| v.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    let mut seed = 0x5EED;
    let planes: Vec<Vec<f32>> = (0..BANDS * BAND_BITS).map(|_| (0..dim).map(|_| gaussian(&mut seed)).collect()).collect();
    for band in planes.chunks(BAND_BITS) {
        let mut buckets: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, v) in centred.iter().enumerate() {
            let key = band.iter().fold(0u32, |k, p| k << 1 | u32::from(v.iter().zip(p).map(|(x, w)| x * w).sum::<f32>() > 0.0));
            buckets.entry(key).or_default().push(i);
        }
        for members in buckets.values().filter(|m| m.len() > 1) {
            link_all(members, &mut parent);
        }
    }
    links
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic unit vectors; every tenth of the first 300 gets a near copy (cosine about 0.99).
    fn library(n: usize, dim: usize) -> (Vec<Vec<f32>>, Vec<(usize, usize)>) {
        let mut seed = 7u64;
        let unit = |v: Vec<f32>| {
            let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            v.into_iter().map(|x| x / len).collect::<Vec<f32>>()
        };
        let mut vs: Vec<Vec<f32>> = (0..n).map(|_| unit((0..dim).map(|_| gaussian(&mut seed)).collect())).collect();
        let mut copies = Vec::new();
        for i in (0..300).step_by(10) {
            let copy = unit(vs[i].iter().map(|x| x + 0.012 * gaussian(&mut seed)).collect());
            copies.push((i, vs.len()));
            vs.push(copy);
        }
        (vs, copies)
    }

    fn found(vs: &[Vec<f32>]) -> HashSet<(usize, usize)> {
        near_links(vs, NEAR_DUP).into_iter().collect()
    }

    #[test]
    fn a_big_bucket_finds_every_near_copy_and_nothing_else() {
        let (vs, copies) = library(4000, 96);
        assert!(vs.len() > EXACT_UP_TO, "exercises the hashed path");
        assert_eq!(found(&vs), copies.into_iter().collect());
    }

    #[test]
    fn a_small_bucket_compares_every_pair() {
        let (vs, copies) = library(400, 96);
        assert_eq!(found(&vs), copies.into_iter().collect());
    }

    #[test]
    fn many_identical_photos_link_into_one_group_quickly() {
        let (mut vs, _) = library(EXACT_UP_TO + 100, 32);
        let same = vs[0].clone();
        vs.extend(std::iter::repeat_n(same, 3000));
        let links = near_links(&vs, NEAR_DUP);
        assert!(links.len() >= 3000 && links.len() < 3100, "a spanning set of links, not every pair: {}", links.len());
    }
}
