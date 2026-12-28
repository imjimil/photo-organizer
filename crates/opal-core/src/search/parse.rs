use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::understand::{read, Kind, Reading, Understood};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchLevel {
    Broad,
    #[default]
    Balanced,
    Strict,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    #[serde(rename = "vibe")]
    Meaning,
    Exact,
    Hybrid,
    #[default]
    FilterOnly,
}

/// Parsed query. Field names serialize to match the frontend's `SearchPlanSummary`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchPlan {
    pub raw: String,
    #[serde(rename = "vibe_text")]
    pub meaning_text: String,
    pub exact_phrases: Vec<String>,
    pub include_words: Vec<String>,
    pub exclude_words: Vec<String>,
    pub include_folders: Vec<String>,
    pub exclude_folders: Vec<String>,
    pub has_text: Option<bool>,
    pub date_after: Option<String>,
    pub date_before: Option<String>,
    /// Any of these kinds (empty: all).
    pub kinds: Vec<Kind>,
    /// Matched against the camera make and model.
    pub camera: Option<String>,
    /// At least this many stars.
    pub min_rating: Option<u8>,
    /// Every one of these tags (case-insensitive).
    pub tags: Vec<String>,
    pub place: Option<super::understand::PlaceFilter>,
    /// Every one of these named people (case-insensitive).
    pub people: Vec<String>,
    pub flag: Option<crate::store::Flag>,
    /// Plain-language filters read from the query, for the app to show (and let the user remove).
    pub understood: Vec<Understood>,
    #[serde(rename = "match")]
    pub match_level: MatchLevel,
    pub mode: SearchMode,
}

enum Token {
    Phrase(String),
    Word(String),
}

fn is_open_quote(c: char) -> bool {
    matches!(c, '"' | '“' | '”')
}

/// Splits on whitespace; a double quote (straight or curly) with a matching close forms one phrase.
/// An unmatched quote is dropped and the text after it reads as words.
fn tokenize(raw: &str) -> Vec<Token> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if is_open_quote(c) {
            match chars[i + 1..].iter().position(|&x| is_open_quote(x)) {
                Some(len) => {
                    out.push(Token::Phrase(chars[i + 1..i + 1 + len].iter().collect::<String>().trim().to_string()));
                    i += len + 2;
                }
                None => i += 1,
            }
        } else {
            let end = chars[i..].iter().position(|x| x.is_whitespace() || is_open_quote(*x)).map_or(chars.len(), |p| i + p);
            out.push(Token::Word(chars[i..end].iter().collect()));
            i = end;
        }
    }
    out
}

fn is_leap(y: u32) -> bool {
    (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
}

fn days_in_month(y: u32, m: u32) -> u32 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `YYYY`, `YYYY-MM` or `YYYY-MM-DD` → half-open `[start, end)` date range.
fn during(v: &str) -> Option<(String, String)> {
    let parts: Vec<u32> = v.split('-').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match parts[..] {
        [y] => Some((format!("{y}-01-01"), format!("{}-01-01", y + 1))),
        [y, m] if (1..=12).contains(&m) => {
            let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            Some((format!("{y}-{m:02}-01"), format!("{ny}-{nm:02}-01")))
        }
        [y, m, d] if (1..=12).contains(&m) && (1..=days_in_month(y, m)).contains(&d) => {
            let (ny, nm, nd) = if d < days_in_month(y, m) {
                (y, m, d + 1)
            } else if m < 12 {
                (y, m + 1, 1)
            } else {
                (y + 1, 1, 1)
            };
            Some((format!("{y}-{m:02}-{d:02}"), format!("{ny}-{nm:02}-{nd:02}")))
        }
        _ => None,
    }
}

fn push_nonempty(list: &mut Vec<String>, v: &str) {
    if !v.is_empty() {
        list.push(v.to_string());
    }
}

pub fn parse(raw: &str) -> SearchPlan {
    parse_at(raw, chrono::Local::now().date_naive())
}

/// [`parse`], also reading the names of `people` ("Maya at the beach").
pub fn parse_knowing(raw: &str, people: &[String]) -> SearchPlan {
    parse_people(raw, chrono::Local::now().date_naive(), people)
}

/// The longest run (up to four words) at the start of `clean` that is one of `people`'s names ("maya's" too).
fn person_at(clean: &[String], people: &[String]) -> Option<(usize, String)> {
    (1..=clean.len().min(4)).rev().find_map(|n| {
        let mut said = clean[..n].join(" ");
        if let Some(s) = said.strip_suffix("'s").or_else(|| said.strip_suffix("’s")) {
            said = s.to_string();
        }
        people.iter().find(|p| p.to_lowercase() == said).map(|p| (n, p.clone()))
    })
}

/// [`parse`] with "today" given, so relative dates ("last week") are testable.
pub fn parse_at(raw: &str, today: NaiveDate) -> SearchPlan {
    parse_people(raw, today, &[])
}

/// [`parse_at`] knowing the names of `people`.
pub fn parse_people(raw: &str, today: NaiveDate, people: &[String]) -> SearchPlan {
    let mut p = SearchPlan { raw: raw.trim().to_string(), ..Default::default() };
    let mut meaning = Vec::new();
    let tokens = tokenize(raw);
    let mut i = 0;
    while i < tokens.len() {
        let word = match &tokens[i] {
            Token::Phrase(ph) => {
                push_nonempty(&mut p.exact_phrases, ph);
                i += 1;
                continue;
            }
            Token::Word(w) => w.clone(),
        };
        i += 1;
        let lower = word.to_lowercase();
        // `#"Road trip"` and `tag:"Road trip"`: a tag with spaces is the quoted phrase that follows.
        if lower == "person:" {
            if let Some(Token::Phrase(name)) = tokens.get(i) {
                i += 1;
                push_nonempty(&mut p.people, name);
                continue;
            }
        }
        if lower == "in:" || lower == "-in:" {
            if let Some(Token::Phrase(name)) = tokens.get(i) {
                i += 1;
                push_nonempty(if lower == "in:" { &mut p.include_folders } else { &mut p.exclude_folders }, name);
                continue;
            }
        }
        if lower == "place:" {
            if let Some(Token::Phrase(name)) = tokens.get(i) {
                i += 1;
                p.place = crate::geo::find(name).map(|q| super::understand::PlaceFilter::of(q).0).or(p.place.take());
                continue;
            }
        }
        if lower == "#" || lower == "tag:" {
            if let Some(Token::Phrase(tag)) = tokens.get(i) {
                i += 1;
                if !tag.is_empty() {
                    p.tags.push(tag.clone());
                    if lower == "#" {
                        p.understood.push(Understood { what: "tag".into(), label: tag.clone(), text: format!("#\"{tag}\"") });
                    }
                }
                continue;
            }
        }
        if let Some(tag) = word.strip_prefix('#').map(|t| t.trim_end_matches(|c: char| ",.!?;".contains(c))).filter(|t| !t.is_empty()) {
            p.tags.push(tag.to_string());
            p.understood.push(Understood { what: "tag".into(), label: tag.to_string(), text: word.clone() });
            continue;
        }
        // Plain language first (operators contain ':' or start with '+'/'-'): read across the following words.
        if !lower.contains(':') && !lower.starts_with(['+', '-']) {
            let run: Vec<String> = tokens[i - 1..].iter().map_while(|t| if let Token::Word(w) = t { Some(w.clone()) } else { None }).collect();
            let clean: Vec<String> = run.iter().map(|w| w.trim_matches(|c: char| ",.!?;".contains(c)).to_lowercase()).collect();
            if let Some((n, name)) = person_at(&clean, people) {
                p.understood.push(Understood { what: "person".into(), label: name.clone(), text: run[..n].join(" ") });
                if !p.people.iter().any(|q| q.eq_ignore_ascii_case(&name)) {
                    p.people.push(name);
                }
                i += n - 1;
                continue;
            }
            if let Some((n, reading)) = read(&clean, &run, today) {
                let text = run[..n].join(" ");
                let (what, label) = match reading {
                    Reading::Date(a, b, label) => {
                        p.date_after = a.map(|d| d.to_string()).or(p.date_after.take());
                        p.date_before = b.map(|d| d.to_string()).or(p.date_before.take());
                        ("date", label)
                    }
                    Reading::Kind(k, label) => {
                        if !p.kinds.contains(&k) {
                            p.kinds.push(k);
                        }
                        ("kind", label)
                    }
                    Reading::Camera(c) => {
                        let label = c.clone();
                        p.camera = Some(c);
                        ("camera", label)
                    }
                    Reading::Rating(n) => {
                        p.min_rating = Some(n);
                        ("rating", super::understand::stars_label(n))
                    }
                    Reading::Flag(f, label) => {
                        p.flag = Some(f);
                        ("flag", label)
                    }
                    Reading::Place(f, label) => {
                        p.place = Some(f);
                        ("place", label)
                    }
                };
                p.understood.push(Understood { what: what.into(), label, text });
                i += n - 1;
                continue;
            }
        }
        let after = |prefix: &str| word.get(prefix.len()..).unwrap_or("").trim().to_string();
        if lower.starts_with("exact:") {
            push_nonempty(&mut p.exact_phrases, &after("exact:"));
        } else if lower.starts_with("include:") {
            push_nonempty(&mut p.include_words, &after("include:"));
        } else if lower.starts_with("-in:") {
            push_nonempty(&mut p.exclude_folders, &after("-in:"));
        } else if lower.starts_with("in:") {
            push_nonempty(&mut p.include_folders, &after("in:"));
        } else if lower.starts_with("after:") {
            p.date_after = Some(after("after:")).filter(|v| !v.is_empty()).or(p.date_after);
        } else if lower.starts_with("before:") {
            p.date_before = Some(after("before:")).filter(|v| !v.is_empty()).or(p.date_before);
        } else if lower.starts_with("during:") {
            if let Some((a, b)) = during(&after("during:")) {
                (p.date_after, p.date_before) = (Some(a), Some(b));
            }
        } else if lower.starts_with("match:") {
            match after("match:").to_lowercase().as_str() {
                "broad" => p.match_level = MatchLevel::Broad,
                "balanced" => p.match_level = MatchLevel::Balanced,
                "strict" => p.match_level = MatchLevel::Strict,
                _ => {}
            }
        } else if let Some(n) = lower.strip_prefix("rating:").and_then(|v| v.trim_end_matches('+').parse::<u8>().ok()) {
            p.min_rating = Some(n.min(5));
        } else if let Some(f) = lower.strip_prefix("flag:") {
            p.flag = match f {
                "pick" | "picks" | "picked" => Some(crate::store::Flag::Pick),
                "reject" | "rejects" | "rejected" => Some(crate::store::Flag::Reject),
                "none" => Some(crate::store::Flag::None),
                _ => p.flag,
            };
        } else if lower.starts_with("place:") {
            p.place = crate::geo::find(&after("place:")).map(|q| super::understand::PlaceFilter::of(q).0).or(p.place.take());
        } else if lower.starts_with("person:") {
            push_nonempty(&mut p.people, &after("person:"));
        } else if lower.starts_with("tag:") {
            push_nonempty(&mut p.tags, &after("tag:"));
        } else if lower.starts_with("camera:") {
            p.camera = Some(after("camera:")).filter(|v| !v.is_empty()).or(p.camera.take());
        } else if lower == "has:text" {
            p.has_text = Some(true);
        } else if lower == "visual:" || lower == "type:visual" {
            p.has_text = Some(false);
        } else if let Some(w) = word.strip_prefix('+') {
            push_nonempty(&mut p.include_words, w);
        } else if let Some(w) = word.strip_prefix('-') {
            push_nonempty(&mut p.exclude_words, w);
        } else {
            meaning.push(word);
        }
    }
    p.meaning_text = meaning.join(" ");
    let exact = !p.exact_phrases.is_empty() || !p.include_words.is_empty();
    p.mode = match (exact, p.meaning_text.is_empty()) {
        (true, false) => SearchMode::Hybrid,
        (true, true) => SearchMode::Exact,
        (false, false) => SearchMode::Meaning,
        (false, true) => SearchMode::FilterOnly,
    };
    p
}
