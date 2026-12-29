//! Years and Months: how many photos a month holds, which ones show it, and where it was spent.
use chrono::{Local, NaiveDate, TimeZone};
use opal_core::library::meta::{Facts, Meta, TakenFrom};
use opal_core::store::{Flag, ImageFile, Sort, Source, Store, View};
use opal_core::types::ContentHash;

const PARIS: (f64, f64) = (48.8566, 2.3522);
const LYON: (f64, f64) = (45.764, 4.8357);

struct Lib {
    store: Store,
    _dir: tempfile::TempDir,
    a: Source,
    b: Source,
}

fn lib() -> Lib {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    for name in ["a", "b"] {
        std::fs::create_dir(dir.path().join(name)).unwrap();
        store.add_source(name, &dir.path().join(name)).unwrap();
    }
    let mut s = store.list_sources().unwrap();
    s.sort_by(|x, y| x.name.cmp(&y.name));
    let b = s.pop().unwrap();
    Lib { store, _dir: dir, a: s.pop().unwrap(), b }
}

impl Lib {
    /// A photo taken at noon on `day` (local time).
    fn add(&self, src: &Source, name: &str, day: &str, at: Option<(f64, f64)>) -> ContentHash {
        let h = ContentHash::from_bytes(name.as_bytes());
        self.store.upsert_image(&ImageFile { source_id: src.id.clone(), rel_path: name.into(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(4), height: Some(4) }).unwrap();
        let noon = NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap().and_hms_opt(12, 0, 0).unwrap();
        let facts = Facts { lat: at.map(|a| a.0), lon: at.map(|a| a.1), orientation: 1, ..Default::default() };
        let m = Meta { taken_at: Some(Local.from_local_datetime(&noon).unwrap().timestamp()), taken_from: Some(TakenFrom::Exif), facts, ..Default::default() };
        self.store.set_meta(&src.id, name, &h, &m).unwrap();
        h
    }

    fn covers(&self, view: &View, month: &str, n: usize) -> Vec<String> {
        let c = self.store.chapters(view, n).unwrap().into_iter().find(|c| c.month == month).unwrap();
        c.covers.into_iter().map(|r| r.file.rel_path).collect()
    }
}

#[test]
fn a_photo_knows_its_place_in_a_view() {
    let l = lib();
    for (name, day) in [("new", "2026-05-02"), ("mid", "2026-05-01"), ("old", "2020-01-01")] {
        l.add(&l.a, name, day, None);
    }
    l.add(&l.b, "other", "2026-06-01", None);
    for (view, sort) in [(View::All, Sort::Newest), (View::All, Sort::Oldest), (View::All, Sort::Shuffle(7)), (View::Folder(l.a.id.clone()), Sort::Newest)] {
        let page = l.store.page_sorted(&view, sort, 0, 10).unwrap();
        for (at, row) in page.iter().enumerate() {
            assert_eq!(l.store.position(&view, sort, row.id.clone()).unwrap(), Some(at));
        }
    }
    let other = l.store.page_sorted(&View::All, Sort::Newest, 0, 1).unwrap()[0].id.clone();
    assert_eq!(l.store.position(&View::Folder(l.a.id.clone()), Sort::Newest, other).unwrap(), None);
}

/// Filters name library folders; two of the same name are told apart by their path.
#[test]
fn a_search_finds_a_library_folder_by_its_name_or_path() {
    let l = lib();
    l.add(&l.a, "trip/one.jpg", "2026-05-02", None);
    l.add(&l.b, "two.jpg", "2026-05-01", None);
    let found = |q: String| -> Vec<String> { opal_core::search::filter_only(&l.store, &opal_core::search::parse(&q), 10).unwrap().into_iter().map(|h| h.rel_path).collect() };
    assert_eq!(found(r#"in:"A""#.into()), ["trip/one.jpg"]);
    assert_eq!(found("in:a/trip".into()), ["trip/one.jpg"]);
    assert_eq!(found("in:trip".into()), ["trip/one.jpg"]);
    assert_eq!(found(r#"-in:"a""#.into()), ["two.jpg"]);
    assert_eq!(found(format!(r#"in:"{}""#, l.b.path.display())), ["two.jpg"]);
}

#[test]
fn chapters_count_what_months_count() {
    let l = lib();
    for (n, day) in ["2026-03-01", "2026-03-31", "2026-02-10", "2019-12-31"].iter().enumerate() {
        l.add(if n % 2 == 0 { &l.a } else { &l.b }, &format!("{n}.jpg"), day, None);
    }
    for view in [View::All, View::Folder(l.a.id.clone()), View::Favorites] {
        let got: Vec<(String, usize)> = l.store.chapters(&view, 7).unwrap().into_iter().map(|c| (c.month, c.count)).collect();
        assert_eq!(got, l.store.months(&view).unwrap());
    }
    assert_eq!(l.covers(&View::Folder(l.a.id.clone()), "2026-03", 7), ["0.jpg"], "a folder's covers come from that folder");
}

#[test]
fn covers_are_favorites_then_ratings_then_one_from_each_day() {
    let l = lib();
    let mut h = std::collections::HashMap::new();
    for (name, day) in [("a1", "2026-05-01"), ("a2", "2026-05-01"), ("a3", "2026-05-01"), ("b1", "2026-05-09"), ("b2", "2026-05-09"), ("c1", "2026-05-20"), ("rated", "2026-05-01"), ("fav", "2026-05-01")] {
        h.insert(name, l.add(&l.a, &format!("{name}.jpg"), day, None));
    }
    l.store.set_rating(&[h["rated"].clone()], 4).unwrap();
    l.store.set_favorite(&[h["fav"].clone()], true).unwrap();
    let got = l.covers(&View::All, "2026-05", 5);
    assert_eq!(&got[..2], ["fav.jpg", "rated.jpg"]);
    let days: std::collections::HashSet<char> = got[2..].iter().map(|n| n.chars().next().unwrap()).collect();
    assert_eq!(days.len(), 3, "the rest are one from each day: {got:?}");
}

#[test]
fn rejected_and_hidden_photos_are_never_covers_and_screenshots_only_when_there_is_nothing_else() {
    let l = lib();
    let no = l.add(&l.a, "no.jpg", "2026-05-01", None);
    let private = l.add(&l.a, "private.jpg", "2026-05-02", None);
    l.add(&l.a, "Screenshot 2026-05-03.png", "2026-05-03", None);
    l.add(&l.a, "yes.jpg", "2026-05-04", None);
    l.store.set_flag(&[no], Flag::Reject).unwrap();
    l.store.set_hidden(&[private], true).unwrap();
    assert_eq!(l.covers(&View::All, "2026-05", 7), ["yes.jpg", "Screenshot 2026-05-03.png"]);
}

#[test]
fn a_month_is_named_after_where_most_of_it_was_spent() {
    let l = lib();
    l.add(&l.a, "1.jpg", "2026-05-01", Some(PARIS));
    l.add(&l.a, "2.jpg", "2026-05-02", Some(LYON));
    l.add(&l.a, "3.jpg", "2026-05-03", Some(LYON));
    l.add(&l.a, "4.jpg", "2026-04-03", None);
    let places: Vec<Option<String>> = l.store.chapters(&View::All, 7).unwrap().into_iter().map(|c| c.place).collect();
    assert_eq!(places, [Some("Lyon".to_string()), None]);
}

/// `cargo test -p opal-core --release --test chapters -- --ignored --nocapture`
#[test]
#[ignore]
fn chapters_of_a_hundred_thousand_photos() {
    let l = lib();
    for i in 0..100_000 {
        let day = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap() - chrono::Days::new(i / 20);
        l.add(&l.a, &format!("{i}.jpg"), &day.to_string(), (i % 3 == 0).then_some((40.0 + (i % 97) as f64 / 10.0, 2.0)));
    }
    let last = l.store.page_sorted(&View::All, Sort::Oldest, 0, 1).unwrap()[0].id.clone();
    for name in ["months", "chapters", "chapters again", "position"] {
        let t = std::time::Instant::now();
        let n = if name == "months" { l.store.months(&View::All).unwrap().len() } else if name == "position" { l.store.position(&View::All, Sort::Newest, last.clone()).unwrap().unwrap() } else { l.store.chapters(&View::All, 7).unwrap().len() };
        println!("{name}: {n} in {:?}", t.elapsed());
    }
}

#[test]
fn a_page_of_text_is_a_cover_only_when_there_is_nothing_else() {
    let l = lib();
    let quote = l.add(&l.a, "quote.jpg", "2026-05-20", None);
    l.store.put_ocr(&quote, "fake", &"some long lines of a poem ".repeat(6)).unwrap();
    assert_eq!(l.covers(&View::All, "2026-05", 1), ["quote.jpg"]);
    l.add(&l.a, "beach.jpg", "2026-05-02", None);
    assert_eq!(l.covers(&View::All, "2026-05", 1), ["beach.jpg"]);
}
