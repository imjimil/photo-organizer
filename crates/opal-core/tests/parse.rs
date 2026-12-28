use opal_core::search::{parse, MatchLevel, SearchMode};

#[test]
fn quoted_exact_phrase() {
    let p = parse("\"be yourself\"");
    assert_eq!(p.exact_phrases, ["be yourself"]);
    assert_eq!(p.meaning_text, "");
    assert_eq!(p.mode, SearchMode::Exact);
}

#[test]
fn curly_quotes_are_phrases() {
    assert_eq!(parse("“be yourself”").exact_phrases, ["be yourself"]);
}

#[test]
fn exact_colon_operator() {
    assert_eq!(parse("exact:quote").exact_phrases, ["quote"]);
}

#[test]
fn include_exclude_words() {
    let p = parse("+warmth -screenshot include:sun");
    assert_eq!(p.include_words, ["warmth", "sun"]);
    assert_eq!(p.exclude_words, ["screenshot"]);
}

#[test]
fn folder_operators() {
    let p = parse("in:2024 -in:archive");
    assert_eq!(p.include_folders, ["2024"]);
    assert_eq!(p.exclude_folders, ["archive"]);
}

#[test]
fn date_range() {
    let p = parse("after:2024-01-01 before:2025-01-01");
    assert_eq!(p.date_after.as_deref(), Some("2024-01-01"));
    assert_eq!(p.date_before.as_deref(), Some("2025-01-01"));
}

#[test]
fn during_year_and_month() {
    let y = parse("during:2024");
    assert_eq!((y.date_after.as_deref(), y.date_before.as_deref()), (Some("2024-01-01"), Some("2025-01-01")));
    let m = parse("during:2024-12");
    assert_eq!((m.date_after.as_deref(), m.date_before.as_deref()), (Some("2024-12-01"), Some("2025-01-01")));
    let d = parse("during:2024-02-28");
    assert_eq!((d.date_after.as_deref(), d.date_before.as_deref()), (Some("2024-02-28"), Some("2024-02-29")));
}

#[test]
fn content_operators() {
    assert_eq!(parse("has:text").has_text, Some(true));
    assert_eq!(parse("visual:").has_text, Some(false));
    assert_eq!(parse("type:visual").has_text, Some(false));
}

#[test]
fn bare_visual_is_a_meaning_word() {
    assert_eq!(parse("visual poetry").meaning_text, "visual poetry");
}

#[test]
fn match_and_meaning() {
    let p = parse("match:strict warmth");
    assert_eq!(p.match_level, MatchLevel::Strict);
    assert_eq!(p.meaning_text, "warmth");
    assert_eq!(p.mode, SearchMode::Meaning);
}

#[test]
fn filter_only_mode() {
    let p = parse("in:2024 has:text");
    assert_eq!(p.mode, SearchMode::FilterOnly);
    assert_eq!(p.include_folders, ["2024"]);
}

#[test]
fn hybrid_mode() {
    let p = parse("warmth \"be yourself\"");
    assert_eq!(p.meaning_text, "warmth");
    assert_eq!(p.exact_phrases, ["be yourself"]);
    assert_eq!(p.mode, SearchMode::Hybrid);
}

#[test]
fn empty_query_is_filter_only() {
    assert_eq!(parse("").mode, SearchMode::FilterOnly);
    assert_eq!(parse("   ").mode, SearchMode::FilterOnly);
}

#[test]
fn unbalanced_quote_becomes_words() {
    let p = parse("\"the sun will");
    assert_eq!(p.meaning_text, "the sun will");
    assert!(p.exact_phrases.is_empty());
}

#[test]
fn apostrophes_stay_in_words() {
    assert_eq!(parse("don't 'leave' me").meaning_text, "don't 'leave' me");
}

#[test]
fn unicode_query() {
    let p = parse("心 \"ne me quitte\" -💔");
    assert_eq!(p.exact_phrases, ["ne me quitte"]);
    assert_eq!(p.exclude_words, ["💔"]);
    assert_eq!(p.meaning_text, "心");
}

#[test]
fn lone_dash_and_plus_are_ignored() {
    let p = parse("- + \"\"");
    assert_eq!(p.mode, SearchMode::FilterOnly);
    assert!(p.exclude_words.is_empty() && p.include_words.is_empty() && p.exact_phrases.is_empty());
}

#[test]
fn serializes_compatible_with_frontend() {
    let v = serde_json::to_value(parse("warmth")).unwrap();
    assert_eq!(v["vibe_text"], "warmth");
    assert_eq!(v["mode"], "vibe");
    assert_eq!(v["match"], "balanced");
}

/// Every filter the search page writes (`frontend/src/lib/filters.ts`, `components/Filters.tsx`) is one this reads.
#[test]
fn the_filters_the_search_page_writes_are_understood() {
    let p = parse(r#"beach person:"Maya O'Neil" place:"Paris, FR" from 2024 videos in:"Family Photos""#);
    assert_eq!((p.meaning_text.as_str(), p.exact_phrases.len()), ("beach", 0));
    assert_eq!(p.people, ["Maya O'Neil"]);
    assert!(p.place.is_some());
    assert_eq!((p.date_after.as_deref(), p.date_before.as_deref()), (Some("2024-01-01"), Some("2025-01-01")));
    assert_eq!(p.kinds, [opal_core::search::Kind::Video]);
    assert_eq!(p.include_folders, ["Family Photos"]);
    assert_eq!(parse(r#"-in:"Old scans""#).exclude_folders, ["Old scans"]);
    assert_eq!(parse("beach August 2024").date_after.as_deref(), Some("2024-08-01"));
    for kind in ["videos", "screenshots", "raw", "pets"] {
        let p = parse(&format!("beach {kind}"));
        assert_eq!((p.meaning_text.as_str(), p.kinds.len()), ("beach", 1), "{kind}");
    }
    assert_eq!((parse("beach has:text").has_text, parse("beach type:visual").has_text), (Some(true), Some(false)));
}
