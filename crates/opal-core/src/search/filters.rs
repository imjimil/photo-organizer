use super::SearchPlan;
use crate::store::ImageRow;

fn in_folder(rel: &str, folder: &str) -> bool {
    let (rel, folder) = (rel.to_lowercase(), folder.to_lowercase().trim_matches('/').to_string());
    rel == folder || rel.starts_with(&format!("{folder}/"))
}

/// The calendar day (`YYYY-MM-DD`) of `secs` on this machine, the day the timeline shows it under.
pub(crate) fn date_of(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0).map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()).unwrap_or_default()
}

pub(crate) fn has_text(ocr: &str) -> bool {
    ocr.chars().filter(|c| !c.is_whitespace()).count() >= 3
}

/// Every non-ranking constraint of the plan, applied to one image row and its OCR text.
pub(crate) fn passes(plan: &SearchPlan, row: &ImageRow, ocr: &str) -> bool {
    let rel = &row.file.rel_path;
    if !plan.include_folders.is_empty() && !plan.include_folders.iter().any(|f| in_folder(rel, f)) {
        return false;
    }
    if plan.exclude_folders.iter().any(|f| in_folder(rel, f)) {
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
