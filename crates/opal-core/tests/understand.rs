//! Plain-language searches read into filters: "beach last summer", "videos from 2019", "taken with the X100V".
//! Every reading is reported back (`understood`) so the app can show it as a chip the user can remove.
use chrono::NaiveDate;
use opal_core::search::{parse_at, Kind, SearchMode, SearchPlan};

/// Saturday, 5 December 2026.
fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 5).unwrap()
}

fn plan(q: &str) -> SearchPlan {
    parse_at(q, today())
}

fn range(p: &SearchPlan) -> (Option<&str>, Option<&str>) {
    (p.date_after.as_deref(), p.date_before.as_deref())
}

#[test]
fn seasons_and_relative_dates() {
    let p = plan("beach last summer");
    assert_eq!(p.meaning_text, "beach");
    assert_eq!(range(&p), (Some("2026-06-01"), Some("2026-09-01")));
    assert_eq!(p.understood.len(), 1);
    assert_eq!((p.understood[0].label.as_str(), p.understood[0].text.as_str()), ("Summer 2026", "last summer"));

    assert_eq!(range(&plan("last winter")), (Some("2025-12-01"), Some("2026-03-01")));
    assert_eq!(range(&plan("today")), (Some("2026-12-05"), Some("2026-12-06")));
    assert_eq!(range(&plan("yesterday")), (Some("2026-12-04"), Some("2026-12-05")));
    assert_eq!(range(&plan("last week")), (Some("2026-11-23"), Some("2026-11-30")));
    assert_eq!(range(&plan("this month")), (Some("2026-12-01"), Some("2027-01-01")));
    assert_eq!(range(&plan("last year")), (Some("2025-01-01"), Some("2026-01-01")));
}

#[test]
fn years_and_months() {
    let p = plan("videos from 2019");
    assert_eq!(p.kinds, [Kind::Video]);
    assert_eq!(range(&p), (Some("2019-01-01"), Some("2020-01-01")));
    assert_eq!(p.meaning_text, "");
    assert_eq!(p.mode, SearchMode::FilterOnly);
    assert_eq!(p.understood.iter().map(|u| u.text.as_str()).collect::<Vec<_>>(), ["videos", "from 2019"]);

    let p = plan("screenshots in march");
    assert_eq!(p.kinds, [Kind::Screenshot]);
    assert_eq!(range(&p), (Some("2026-03-01"), Some("2026-04-01")));
    assert_eq!(range(&plan("snow january 2021")), (Some("2021-01-01"), Some("2021-02-01")));
    assert_eq!(range(&plan("since 2019")), (Some("2019-01-01"), None));
    assert_eq!(range(&plan("before 2019")), (None, Some("2019-01-01")));
}

#[test]
fn ordinary_words_stay_words() {
    // "may" and "march" are also everyday words: only dates with "in", "from", "during" or a year.
    let p = plan("may you find peace");
    assert_eq!(range(&p), (None, None));
    assert_eq!(p.meaning_text, "may you find peace");
    assert!(plan("women's march").understood.is_empty());
    assert_eq!(range(&plan("in may")), (Some("2026-05-01"), Some("2026-06-01")));
    // Quoted text is searched as written.
    let p = plan("\"last summer\"");
    assert_eq!(p.exact_phrases, ["last summer"]);
    assert!(p.understood.is_empty());
}

#[test]
fn cameras_and_kinds() {
    let p = plan("sunset taken with the X100V");
    assert_eq!(p.camera.as_deref(), Some("X100V"));
    assert_eq!(p.meaning_text, "sunset");
    assert_eq!(p.understood[0].label, "X100V");
    assert_eq!(plan("shot on iphone 15").camera.as_deref(), Some("iphone 15"));
    assert_eq!(plan("camera:pixel").camera.as_deref(), Some("pixel"));
    assert_eq!(plan("raw photos of mountains").kinds, [Kind::Raw]);
    assert_eq!(plan("photos of dogs").kinds, [Kind::Photo]);
    assert_eq!(plan("photos of dogs").meaning_text, "dogs");
    assert_eq!(plan("sunset raw").kinds, [Kind::Raw]);
    assert_eq!(plan("movies from 2019").kinds, [Kind::Video]);
}

/// "Feeling rejected" is not a flag, "raw emotion" not a file type: read as filters they left nothing to find.
#[test]
fn feelings_and_things_are_not_filters() {
    for q in ["feeling rejected", "raw emotion", "saddest movies", "movie night with friends", "hair clip", "she picked flowers", "rejected by everyone", "marc at the beach"] {
        let p = plan(q);
        assert!(p.understood.is_empty(), "{q}: {:?}", p.understood);
        assert_eq!(p.meaning_text, q);
    }
}

#[test]
fn quotes_about_something_is_photos_of_words_about_it() {
    for (q, meaning) in [("quotes about grief", "grief"), ("sad quotes", "sad"), ("quote on friendship", "friendship"), ("poems about home", "home")] {
        let p = plan(q);
        assert_eq!((p.meaning_text.as_str(), &p.kinds[..]), (meaning, &[Kind::Quote][..]), "{q}");
    }
    assert_eq!((plan("quotes").kinds, plan("quotes").meaning_text.as_str()), (vec![], "quotes"));
    assert!(plan("reading poetry").kinds.is_empty());
}

#[test]
fn ratings_and_flags() {
    use opal_core::store::Flag;
    let p = plan("beach 4 stars");
    assert_eq!((p.min_rating, p.meaning_text.as_str()), (Some(4), "beach"));
    assert_eq!(p.understood[0].label, "★★★★ and up");
    assert_eq!(plan("5 star").min_rating, Some(5));
    assert_eq!(plan("rating:3").min_rating, Some(3));
    assert_eq!(plan("picks").flag, Some(Flag::Pick));
    assert_eq!(plan("rejected photos").flag, Some(Flag::Reject));
    assert_eq!(plan("flag:reject").flag, Some(Flag::Reject));
    assert_eq!(plan("4 stars").mode, SearchMode::FilterOnly);
    // A number alone is just a word.
    assert_eq!(plan("4 seasons").min_rating, None);
}

#[test]
fn tags() {
    let p = plan("#beach sunset tag:Family");
    assert_eq!(p.tags, ["beach", "Family"]);
    assert_eq!(p.meaning_text, "sunset");
    assert_eq!((p.understood[0].what.as_str(), p.understood[0].label.as_str()), ("tag", "beach"));
    assert_eq!(plan("#").tags, Vec::<String>::new());
}

#[test]
fn tags_with_spaces_are_quoted() {
    let p = plan(r#"#"Summer & sun" beach tag:"Road trip""#);
    assert_eq!(p.tags, ["Summer & sun", "Road trip"]);
    assert_eq!(p.meaning_text, "beach");
    assert!(p.exact_phrases.is_empty());
    assert_eq!(p.understood[0].text, r#"#"Summer & sun""#);
}

#[test]
fn places() {
    let p = plan("beach in japan");
    assert_eq!(p.meaning_text, "beach");
    assert_eq!(p.place.as_ref().map(|x| (x.cc.as_str(), x.city.as_deref())), Some(("JP", None)));
    assert_eq!(p.understood[0].label, "Japan");
    let p = plan("photos from new york last summer");
    assert_eq!(p.place.as_ref().map(|x| (x.cc.as_str(), x.city.as_deref())), Some(("US", Some("New York City"))));
    assert_eq!(p.understood.iter().map(|u| u.label.as_str()).collect::<Vec<_>>(), ["Photos", "New York City, United States", "Summer 2026"]);
    // Small or everyday-word cities only by name with place:.
    assert!(plan("in nice weather").place.is_none());
    assert_eq!(plan("place:nice").place.and_then(|x| x.city).as_deref(), Some("Nice"));
    assert!(plan("in may").place.is_none());
    assert_eq!(plan("canals in the netherlands").place.map(|x| x.cc).as_deref(), Some("NL"));
    assert_eq!(plan("canals in the netherlands").meaning_text, "canals");
}

#[test]
fn media_types_count_what_the_library_holds() {
    use opal_core::search::{kind_counts, Kind};
    use opal_core::store::{ImageFile, Store};
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", dir.path()).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    for (i, name) in ["a.jpg", "Screenshot 2024-01-01.png", "shots/Screen Shot 2019.png", "trip/clip.MOV", "b.CR3", "c.heic"].iter().enumerate() {
        let h = opal_core::types::ContentHash::from_bytes(name.as_bytes());
        store.upsert_image(&ImageFile { source_id: src.id.clone(), rel_path: name.to_string(), content_hash: h, size: 1, mtime: i as i64, width: None, height: None }).unwrap();
    }
    assert_eq!(kind_counts(&store).unwrap(), [(Kind::Video, 1), (Kind::Screenshot, 2), (Kind::Raw, 1)]);
}

#[test]
fn names_of_people_are_read_as_people_and_the_rest_as_meaning() {
    let people = ["Maya".to_string(), "Sam Lee".to_string()];
    let today = chrono::NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
    let p = opal_core::search::parse_people("Maya and sam lee's birthday cake", today, &people);
    assert_eq!(p.people, ["Maya", "Sam Lee"]);
    assert_eq!(p.meaning_text, "and birthday cake");
    assert_eq!(p.understood.iter().map(|u| (u.what.as_str(), u.text.as_str())).collect::<Vec<_>>(), [("person", "Maya"), ("person", "sam lee's")]);
    let p = opal_core::search::parse_people("person:\"Sam Lee\" person:Ola", today, &[]);
    assert_eq!(p.people, ["Sam Lee", "Ola"]);
    assert_eq!(p.mode, opal_core::search::SearchMode::FilterOnly);
}
