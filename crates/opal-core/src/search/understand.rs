//! Plain language that means a filter: dates ("last summer", "in march", "2019"), kinds ("videos",
//! "screenshots", "raw photos", "pets") and cameras ("taken with the X100V"). Everything else stays search text.
use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;

/// What a search can be narrowed to besides dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Photo,
    Video,
    Screenshot,
    Raw,
    /// Dogs and cats (`crate::pets`).
    Pet,
    /// Pictures of words: quotes, poems, posts (`score::word_gate`).
    Quote,
}

/// One reading, shown as a chip: `label` is what Opal understood, `text` the words it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Understood {
    /// `date`, `kind` or `camera`.
    pub what: String,
    pub label: String,
    pub text: String,
}

/// Photos taken in a country, or in one city of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceFilter {
    pub cc: String,
    pub city: Option<String>,
}

impl PlaceFilter {
    /// The filter for a found place, and its chip label ("Paris, France", "Japan").
    pub(crate) fn of(q: crate::geo::PlaceQuery) -> (PlaceFilter, String) {
        match q {
            crate::geo::PlaceQuery::Country { name, cc } => (PlaceFilter { cc: cc.into(), city: None }, name.into()),
            crate::geo::PlaceQuery::City { name, cc, .. } => {
                let label = format!("{name}, {}", crate::geo::country_name(cc).unwrap_or(cc));
                (PlaceFilter { cc: cc.into(), city: Some(name.into()) }, label)
            }
        }
    }
}

/// Cities this big can be named in plain language ("in Tokyo"); smaller ones need `place:` ("in nice weather").
const PLAIN_CITY_POP: u64 = 1_000_000;

pub(crate) enum Reading {
    /// `[after, before)`, either side open.
    Date(Option<NaiveDate>, Option<NaiveDate>, String),
    Kind(Kind, String),
    Camera(String),
    /// At least this many stars.
    Rating(u8),
    Flag(crate::store::Flag, String),
    Place(PlaceFilter, String),
}

/// "★★★ and up" (or "★★★★★" for five, which has no "up").
pub(crate) fn stars_label(n: u8) -> String {
    let stars = "★".repeat(n as usize);
    if n >= 5 {
        stars
    } else {
        format!("{stars} and up")
    }
}

const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
/// Month names that are also everyday words: a date only with "in", "from", "during" or a year.
const AMBIGUOUS_MONTHS: [&str; 3] = ["may", "march", "mar"];
const PHOTO_WORDS: [&str; 9] = ["photo", "photos", "picture", "pictures", "image", "images", "pic", "pics", "files"];
const MODEL_WORDS: [&str; 6] = ["pro", "max", "mini", "plus", "ultra", "lite"];

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default()
}

fn month_start(y: i32, m: u32) -> NaiveDate {
    let (y, m) = (y + (m as i32 - 1).div_euclid(12), (m as i32 - 1).rem_euclid(12) as u32 + 1);
    ymd(y, m, 1)
}

fn month_label(d: NaiveDate) -> String {
    d.format("%B %Y").to_string()
}

fn year(w: &str) -> Option<i32> {
    (w.len() == 4).then(|| w.parse().ok()).flatten().filter(|y| (1900..=2100).contains(y))
}

fn month(w: &str) -> Option<u32> {
    // "Jan" and "sept", not "marc", who is someone.
    MONTHS.iter().position(|m| *m == w || (w.len() == 3 && m.starts_with(w)) || (w == "sept" && *m == "september")).map(|i| i as u32 + 1)
}

/// Seasons as the northern hemisphere has them; winter `y` runs from December `y` into `y + 1`.
// shortcut: northern seasons only; a setting (or the photo's latitude) would flip them for the south.
fn season(name: &str, y: i32) -> Option<(NaiveDate, NaiveDate, String)> {
    let (start, title) = match name {
        "spring" => (3, "Spring"),
        "summer" => (6, "Summer"),
        "fall" | "autumn" => (9, "Fall"),
        "winter" => (12, "Winter"),
        _ => return None,
    };
    let label = if start == 12 { format!("{title} {y}–{:02}", (y + 1) % 100) } else { format!("{title} {y}") };
    Some((month_start(y, start), month_start(y, start + 3), label))
}

/// The longest reading at the start of `w` (lower-cased words, punctuation trimmed): words used, and what they mean.
/// `first`: no search text came before it.
pub(crate) fn read(w: &[String], original: &[String], today: NaiveDate, first_word: bool) -> Option<(usize, Reading)> {
    let at = |i: usize| w.get(i).map(String::as_str);
    let first = at(0)?;
    let span = |n: usize, r: Reading| Some((n, r));

    // Connectors: "from 2019", "in march", "during summer 2020", "since 2019", "before 2019".
    if matches!(first, "from" | "in" | "during" | "on") {
        if let Some((n, r @ Reading::Date(..))) = read_date(&w[1..], today, true) {
            return span(n + 1, r);
        }
        // "in Japan", "from New York": the longest run of up to three words that names a place.
        if first != "on" {
            let skip = if at(1) == Some("the") { 2 } else { 1 }; // "in the Netherlands", "from the UK"
            for n in (1..=3).rev().filter(|&n| w.len() >= skip + n) {
                let found = crate::geo::find(&w[skip..skip + n].join(" ")).filter(|q| match q {
                    crate::geo::PlaceQuery::City { pop, .. } => *pop >= PLAIN_CITY_POP,
                    crate::geo::PlaceQuery::Country { .. } => true,
                });
                if let Some(q) = found {
                    let (filter, label) = PlaceFilter::of(q);
                    return span(skip + n, Reading::Place(filter, label));
                }
            }
        }
    }
    if matches!(first, "since" | "after" | "before") {
        if let Some(y) = at(1).and_then(year) {
            return match first {
                "before" => span(2, Reading::Date(None, Some(ymd(y, 1, 1)), format!("Before {y}"))),
                "after" => span(2, Reading::Date(Some(ymd(y + 1, 1, 1)), None, format!("After {y}"))),
                _ => span(2, Reading::Date(Some(ymd(y, 1, 1)), None, format!("Since {y}"))),
            };
        }
    }
    // Cameras: "taken with the X100V", "shot on iphone 15 pro".
    if matches!(first, "taken" | "shot") && matches!(at(1), Some("with" | "on")) {
        let mut i = 2;
        if matches!(at(i), Some("the" | "a" | "an" | "my")) {
            i += 1;
        }
        if at(i).is_some() {
            let start = i;
            i += 1;
            while i < start + 3 && at(i).is_some_and(|x| x.chars().any(|c| c.is_ascii_digit()) || MODEL_WORDS.contains(&x)) {
                i += 1;
            }
            return span(i, Reading::Camera(original[start..i].join(" ")));
        }
    }
    // Ratings and flags: "4 stars", "5 star", "picks", "rejected".
    if let (Ok(n @ 1..=5), Some("star" | "stars")) = (first.parse::<u8>(), at(1)) {
        return span(2, Reading::Rating(n));
    }
    // Everyday words too ("feeling rejected", "raw emotion", "saddest movies"): a filter only where they stand alone.
    let of_photos = at(1).is_none_or(|x| PHOTO_WORDS.contains(&x));
    let alone = of_photos || at(1).is_some_and(|x| matches!(x, "of" | "about" | "from" | "in" | "during" | "since" | "before" | "after") || x.contains(':') || year(x).is_some());
    match first {
        "picks" if alone => return span(1, Reading::Flag(crate::store::Flag::Pick, "Picks".into())),
        "picked" if first_word && of_photos => return span(1, Reading::Flag(crate::store::Flag::Pick, "Picks".into())),
        "rejects" if alone => return span(1, Reading::Flag(crate::store::Flag::Reject, "Rejected".into())),
        "rejected" if first_word && of_photos => return span(1, Reading::Flag(crate::store::Flag::Reject, "Rejected".into())),
        _ => {}
    }
    // Kinds.
    let kind = match first {
        "video" | "videos" => Some((1, Kind::Video, "Videos")),
        "clip" | "clips" | "movie" | "movies" if first_word && alone => Some((1, Kind::Video, "Videos")),
        "screenshot" | "screenshots" => Some((1, Kind::Screenshot, "Screenshots")),
        "screen" if matches!(at(1), Some("shot" | "shots")) => Some((2, Kind::Screenshot, "Screenshots")),
        "raw" | "raws" if alone => Some((if at(1).is_some_and(|x| PHOTO_WORDS.contains(&x)) { 2 } else { 1 }, Kind::Raw, "RAW")),
        "photo" | "photos" | "picture" | "pictures" | "pic" | "pics" => Some((1, Kind::Photo, "Photos")),
        "pet" | "pets" => Some((1, Kind::Pet, "Pets")),
        // Alone, it is searched for like anything else: an ID card has words too.
        "quote" | "quotes" if !first_word || at(1).is_some() => Some((1, Kind::Quote, "Quotes")),
        "poem" | "poems" if at(1) == Some("about") => Some((1, Kind::Quote, "Quotes")),
        _ => None,
    };
    if let Some((n, k, label)) = kind {
        // "Photos of dogs", "quotes about grief": what's searched for is the dogs, the grief.
        let n = n + usize::from(matches!(at(n), Some("of" | "about")) || (k == Kind::Quote && matches!(at(n), Some("on" | "by"))));
        return span(n, Reading::Kind(k, label.to_string()));
    }
    read_date(w, today, false)
}

/// A date at the start of `w`; `introduced` when a connector ("in", "from"…) came before it.
fn read_date(w: &[String], today: NaiveDate, introduced: bool) -> Option<(usize, Reading)> {
    let at = |i: usize| w.get(i).map(String::as_str);
    let date = |n: usize, a: NaiveDate, b: NaiveDate, label: String| Some((n, Reading::Date(Some(a), Some(b), label)));
    let (y, m) = (today.year(), today.month());
    match at(0)? {
        "today" => date(1, today, today + Duration::days(1), "Today".into()),
        "yesterday" => date(1, today - Duration::days(1), today, "Yesterday".into()),
        rel @ ("this" | "last") => {
            let last = rel == "last";
            let week = today - Duration::days(today.weekday().num_days_from_monday() as i64);
            match at(1)? {
                "week" if last => date(2, week - Duration::days(7), week, "Last week".into()),
                "week" => date(2, week, week + Duration::days(7), "This week".into()),
                "month" => {
                    let a = month_start(y, if last { m - 1 } else { m }); // month 0 is last December
                    date(2, a, month_start(a.year(), a.month() + 1), month_label(a))
                }
                "year" => {
                    let yy = if last { y - 1 } else { y };
                    date(2, ymd(yy, 1, 1), ymd(yy + 1, 1, 1), yy.to_string())
                }
                s => {
                    // "last summer": the most recent one that has ended; "this summer": this year's.
                    let this = if s == "winter" && m < 12 { y - 1 } else { y };
                    let (a, b, label) = season(s, this)?;
                    let (a, b, label) = if last && b > today { season(s, this - 1)? } else { (a, b, label) };
                    date(2, a, b, label)
                }
            }
        }
        s @ ("spring" | "summer" | "fall" | "autumn" | "winter") => {
            // Bare seasons are also moods ("summer light"): a date only with a year or a connector.
            if let Some(yy) = at(1).and_then(year) {
                let (a, b, label) = season(s, yy)?;
                return date(2, a, b, label);
            }
            if introduced {
                let this = if s == "winter" && m < 12 { y - 1 } else { y };
                let (a, b, label) = season(s, this)?;
                let (a, b, label) = if a > today { season(s, this - 1)? } else { (a, b, label) };
                return date(1, a, b, label);
            }
            None
        }
        word => {
            if let Some(yy) = year(word) {
                return date(1, ymd(yy, 1, 1), ymd(yy + 1, 1, 1), yy.to_string());
            }
            let mm = month(word)?;
            if let Some(yy) = at(1).and_then(year) {
                let a = month_start(yy, mm);
                return date(2, a, month_start(yy, mm + 1), month_label(a));
            }
            if !introduced && AMBIGUOUS_MONTHS.contains(&word) {
                return None;
            }
            // The most recent such month: this year's if it has begun, else last year's.
            let yy = if mm <= m { y } else { y - 1 };
            let a = month_start(yy, mm);
            date(1, a, month_start(yy, mm + 1), month_label(a))
        }
    }
}
