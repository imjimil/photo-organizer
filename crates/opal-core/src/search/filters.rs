use super::SearchPlan;
use crate::store::ImageRow;

fn in_folder(rel: &str, folder: &str) -> bool {
    let (rel, folder) = (rel.to_lowercase(), folder.to_lowercase().trim_matches('/').to_string());
    rel == folder || rel.starts_with(&format!("{folder}/"))
}

/// Unix seconds → `YYYY-MM-DD` (UTC), via the days-from-civil inverse.
pub(crate) fn date_of(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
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
    let date = date_of(row.file.mtime);
    if plan.date_after.as_deref().is_some_and(|a| date.as_str() < a) {
        return false;
    }
    if plan.date_before.as_deref().is_some_and(|b| date.as_str() >= b) {
        return false;
    }
    true
}
