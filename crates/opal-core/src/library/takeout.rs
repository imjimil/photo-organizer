//! Google Takeout: the JSON Google writes beside each photo (its date, place, favorite and description, which the
//! export strips from many files) and the album folders, marked by a `metadata.json`.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use walkdir::WalkDir;

/// What a Takeout sidecar says about its photo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TakeoutMeta {
    /// Unix seconds (UTC).
    pub taken_at: Option<i64>,
    /// Latitude, longitude.
    pub geo: Option<(f64, f64)>,
    pub favorited: bool,
    pub description: Option<String>,
}

/// Google cuts sidecar names to 51 characters ("….json" included), sometimes inside the photo's own name.
const CUT: usize = 46;

/// Each folder's `.json` names, with the folder's modification time when they were listed.
type Listings = Mutex<HashMap<PathBuf, (SystemTime, Arc<Vec<String>>)>>;

/// The `.json` names in `dir`, listed once per change of the folder (a scan asks for every photo in it).
fn jsons(dir: &Path) -> Arc<Vec<String>> {
    static CACHE: OnceLock<Listings> = OnceLock::new();
    let changed = std::fs::metadata(dir).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((t, names)) = cache.lock().unwrap().get(dir) {
        if *t == changed {
            return names.clone();
        }
    }
    let names: Arc<Vec<String>> = Arc::new(
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.to_ascii_lowercase().ends_with(".json"))
            .collect(),
    );
    cache.lock().unwrap().insert(dir.to_path_buf(), (changed, names.clone()));
    names
}

/// `name` without a trailing duplicate index: `image(1)` → (`image`, `(1)`).
fn split_index(name: &str) -> (&str, &str) {
    if let Some(open) = name.strip_suffix(')').and_then(|s| s.rfind('(')) {
        if name[open + 1..name.len() - 1].bytes().all(|b| b.is_ascii_digit()) && open + 2 < name.len() {
            return (&name[..open], &name[open..]);
        }
    }
    (name, "")
}

/// The ways a photo's sidecar may be named after it: as it is; `image(1).jpg` as `image.jpg` with index `(1)`;
/// `a-edited.jpg` as `a.jpg` (Google's edited copy shares the original's sidecar).
fn bases(name: &str) -> Vec<(String, String)> {
    let mut out = vec![(name.to_string(), String::new())];
    let (stem, ext) = name.rfind('.').map_or((name, ""), |i| (&name[..i], &name[i..]));
    let (s, idx) = split_index(stem);
    if !idx.is_empty() {
        out.push((format!("{s}{ext}"), idx.to_string()));
    }
    if let Some(s) = stem.strip_suffix("-edited") {
        out.push((format!("{s}{ext}"), String::new()));
    }
    out
}

/// The Takeout sidecar of `photo`, among Google's names for it: `a.jpg.json`, `a.jpg.supplemental-metadata.json`
/// and its cut-short forms (`a.jpg.suppl.json`), `image.jpg(1).json` for `image(1).jpg`, the original's for an
/// `-edited` copy, and long names cut at 46 characters.
pub fn sidecar(photo: &Path) -> Option<PathBuf> {
    let dir = photo.parent()?;
    let names = jsons(dir);
    if names.is_empty() {
        return None;
    }
    let name = photo.file_name()?.to_str()?;
    for (base, idx) in bases(name) {
        let full = format!("{base}.supplemental-metadata");
        let best = names
            .iter()
            .filter_map(|j| {
                let (s, jidx) = split_index(&j[..j.len() - 5]);
                let fits = jidx == idx && full.starts_with(s) && (s.len() >= base.len() || (s.len() >= CUT && base.starts_with(s)));
                fits.then_some((s.len(), j))
            })
            .max();
        if let Some((_, j)) = best {
            return Some(dir.join(j));
        }
    }
    None
}

/// The values of a Takeout sidecar. Zero means unknown (a 0 timestamp, a 0,0 place); `None` if it isn't JSON.
pub fn read(json: &str) -> Option<TakeoutMeta> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let num = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_str()?.parse().ok());
    let taken_at = v.pointer("/photoTakenTime/timestamp").and_then(num).map(|t| t as i64).filter(|&t| t > 0);
    let place = |k: &str| {
        let (la, lo) = (num(v.get(k)?.get("latitude")?)?, num(v.get(k)?.get("longitude")?)?);
        (!(la == 0.0 && lo == 0.0) && la.abs() <= 90.0 && lo.abs() <= 180.0).then_some((la, lo))
    };
    Some(TakeoutMeta {
        taken_at,
        geo: place("geoData").or_else(|| place("geoDataExif")),
        favorited: v.get("favorited").and_then(serde_json::Value::as_bool).unwrap_or(false),
        description: v.get("description").and_then(|d| d.as_str()).map(str::trim).filter(|d| !d.is_empty()).map(String::from),
    })
}

/// The values for `photo` from its Takeout sidecar, if it has one.
pub fn for_photo(photo: &Path) -> Option<TakeoutMeta> {
    read(&std::fs::read_to_string(sidecar(photo)?).ok()?)
}

/// Google Photos albums under `root`: folders with a `metadata.json` that names them (year folders have none),
/// with the photos and videos in each, by title.
pub fn albums(root: &Path) -> Vec<(String, Vec<PathBuf>)> {
    let mut out: Vec<(String, Vec<PathBuf>)> = WalkDir::new(root)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file() && e.file_name() == "metadata.json")
        .filter_map(|e| {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            let title = v.get("title")?.as_str()?.trim().to_string();
            let dir = e.path().parent()?;
            let mut photos: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).filter(|p| super::scan::is_image(p)).collect();
            photos.sort();
            (!title.is_empty() && !photos.is_empty()).then_some((title, photos))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
