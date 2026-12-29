use super::{score::word_gate, Kind, SearchPlan};
use crate::library::{decode::RAW_EXTENSIONS, is_video, meta::Facts};
use crate::store::ImageRow;

pub(crate) fn is_kind(rel: &str, kind: Kind) -> bool {
    let path = std::path::Path::new(rel);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    match kind {
        Kind::Video => is_video(path),
        Kind::Photo => !is_video(path),
        Kind::Raw => path.extension().and_then(|e| e.to_str()).is_some_and(|e| RAW_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())),
        // macOS "Screenshot 2024-…", Windows "Screenshot 2024-…", Android "Screenshot_2024…", "Screen Shot" (older macOS).
        Kind::Screenshot => name.contains("screenshot") || name.contains("screen shot"),
        Kind::Pet | Kind::Quote => false, // read from the photo, not its name: see `passes`
    }
}

/// How many photos of each media type besides plain photos the library holds; types it has none of are left out.
pub fn kind_counts(store: &crate::store::Store) -> crate::error::Result<Vec<(Kind, usize)>> {
    let paths = store.visible_paths()?;
    let mut out: Vec<(Kind, usize)> = [Kind::Video, Kind::Screenshot, Kind::Raw].into_iter().map(|k| (k, paths.iter().filter(|p| is_kind(p, k)).count())).collect();
    out[2].1 += store.raw_pair_count()?; // a JPEG with its RAW behind it is a RAW too
    out.push((Kind::Pet, store.pet_count()?));
    Ok(out.into_iter().filter(|(_, n)| *n > 0).collect())
}

/// Whether a photo is in `folder`: a folder inside a library folder (`2024/trip`), a library folder by its name
/// (`source`), alone or before the rest, or a full path.
fn in_folder(row: &ImageRow, source: &str, folder: &str) -> bool {
    let plain = |s: &str| s.to_lowercase().replace('\\', "/").trim_matches('/').to_string();
    let folder = plain(folder);
    let within = |path: &str| plain(path).strip_prefix(&folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    within(&row.file.rel_path) || within(&format!("{source}/{}", row.file.rel_path)) || within(&row.abs_path.to_string_lossy())
}

/// The calendar day (`YYYY-MM-DD`) of `secs` on this machine, the day the timeline shows it under.
pub(crate) fn date_of(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default()
}

pub(crate) fn has_text(ocr: &str) -> bool {
    ocr.chars().filter(|c| !c.is_whitespace()).count() >= 3
}

/// Every non-ranking constraint of the plan, applied to one image row, its OCR text and (when the plan needs
/// them) its library folder's name, facts, tags, the names of the people in it and whether it shows a pet.
#[allow(clippy::too_many_arguments)]
pub(crate) fn passes(plan: &SearchPlan, row: &ImageRow, ocr: &str, source: &str, facts: Option<&Facts>, tags: &[String], people: &[String], pet: bool) -> bool {
    let rel = &row.file.rel_path;
    if !plan.tags.iter().all(|t| tags.iter().any(|have| have.to_lowercase() == t.to_lowercase())) {
        return false;
    }
    if !plan.people.iter().all(|t| people.iter().any(|have| have.to_lowercase() == t.to_lowercase())) {
        return false;
    }
    if plan.min_rating.is_some_and(|n| row.rating < n) || plan.flag.is_some_and(|f| row.flag != f) {
        return false;
    }
    let of_kind = |k: Kind| match k {
        Kind::Pet => pet,
        Kind::Quote => word_gate(ocr) > 0.0,
        Kind::Raw => row.raw.is_some() || is_kind(rel, k),
        k => is_kind(rel, k),
    };
    if !plan.kinds.is_empty() && !plan.kinds.iter().any(|&k| of_kind(k)) {
        return false;
    }
    if let Some(want) = &plan.place {
        let here = facts.and_then(|f| crate::geo::nearest(f.lat?, f.lon?));
        if !here.is_some_and(|h| h.cc == want.cc && want.city.as_deref().is_none_or(|c| c == h.city)) {
            return false;
        }
    }
    if let Some(camera) = &plan.camera {
        let want = camera.to_lowercase().replace(' ', "");
        let have = facts.map(|f| format!("{} {}", f.make.as_deref().unwrap_or(""), f.model.as_deref().unwrap_or("")).to_lowercase().replace(' ', ""));
        if !have.is_some_and(|h| h.contains(&want)) {
            return false;
        }
    }
    if !plan.include_folders.is_empty() && !plan.include_folders.iter().any(|f| in_folder(row, source, f)) {
        return false;
    }
    if plan.exclude_folders.iter().any(|f| in_folder(row, source, f)) {
        return false;
    }
    let hay = format!("{ocr} {rel}").to_lowercase();
    if plan.exclude_words.iter().any(|w| hay.contains(&w.to_lowercase())) {
        return false;
    }
    if plan.has_text.is_some_and(|want| want != has_text(ocr)) {
        return false;
    }
    let date = date_of(row.taken_at.unwrap_or(row.file.mtime));
    if plan.date_after.as_deref().is_some_and(|a| date.as_str() < a) {
        return false;
    }
    if plan.date_before.as_deref().is_some_and(|b| date.as_str() >= b) {
        return false;
    }
    true
}
