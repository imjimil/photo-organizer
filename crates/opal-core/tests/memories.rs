//! Memories: this week in past years, and trips away from home.
use chrono::{Local, NaiveDate, TimeZone};
use opal_core::library::meta::{Facts, Meta, TakenFrom};
use opal_core::memories::{memories_at as memories, MemoryKind};
use opal_core::store::{ImageFile, Source, Store};
use opal_core::types::ContentHash;

struct Lib {
    store: Store,
    src: Source,
    n: usize,
}

impl Lib {
    fn new(dir: &std::path::Path) -> Lib {
        let store = Store::open_in_memory().unwrap();
        store.add_source("lib", dir).unwrap();
        let src = store.list_sources().unwrap().remove(0);
        Lib { store, src, n: 0 }
    }

    /// A photo taken at noon local time on `day`, at `at` if given. Returns its image id.
    fn photo(&mut self, day: &str, at: Option<(f64, f64)>) -> i64 {
        self.n += 1;
        let name = format!("{}.jpg", self.n);
        let h = ContentHash::from_bytes(name.as_bytes());
        let file = ImageFile { source_id: self.src.id.clone(), rel_path: name.clone(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(4), height: Some(4) };
        self.store.upsert_image(&file).unwrap();
        let noon = NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap().and_hms_opt(12, 0, 0).unwrap();
        let taken = Local.from_local_datetime(&noon).unwrap().timestamp();
        let facts = Facts { lat: at.map(|a| a.0), lon: at.map(|a| a.1), orientation: 1, ..Default::default() };
        let m = Meta { taken_at: Some(taken), taken_from: Some(TakenFrom::Exif), facts, ..Default::default() };
        self.store.set_meta(&self.src.id, &name, &h, &m).unwrap();
        self.store.images_for_hash(&h).unwrap()[0].id.0
    }
}

const PARIS: (f64, f64) = (48.8566, 2.3522);
const TOKYO: (f64, f64) = (35.6762, 139.6503);
const KYOTO: (f64, f64) = (35.0116, 135.7681);
const LYON: (f64, f64) = (45.764, 4.8357);

#[test]
fn this_week_in_past_years_one_memory_a_year() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    let a = lib.photo("2024-12-04", None);
    let b = lib.photo("2024-12-07", None);
    let c = lib.photo("2023-12-06", None);
    lib.photo("2026-12-05", None); // this year: not a memory
    lib.photo("2024-06-01", None); // another time of year
    lib.photo("2022-11-27", None); // eight days off
    let today = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
    let got = memories(&lib.store, today).unwrap();
    let shape: Vec<(MemoryKind, &str, Vec<i64>)> = got.iter().map(|m| (m.kind, m.title.as_str(), m.ids.clone())).collect();
    assert_eq!(shape, [(MemoryKind::ThisWeek, "This week in 2024", vec![a, b]), (MemoryKind::ThisWeek, "This week in 2023", vec![c])]);
}

#[test]
fn trips_are_runs_of_photos_far_from_home() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    for d in 1..=9 {
        lib.photo(&format!("2025-03-0{d}"), Some(PARIS));
    }
    let mut japan = Vec::new();
    for d in ["2025-04-01", "2025-04-01", "2025-04-02", "2025-04-03", "2025-04-04", "2025-04-05"] {
        japan.push(lib.photo(d, Some(TOKYO)));
    }
    for d in ["2025-04-06", "2025-04-07"] {
        japan.push(lib.photo(d, None)); // no GPS, but during the trip
        japan.push(lib.photo(d, Some(KYOTO)));
    }
    lib.photo("2025-04-09", Some(PARIS)); // home again
    lib.photo("2025-05-01", Some(LYON)); // too few photos for a trip
    lib.photo("2025-05-02", Some(LYON));
    let today = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
    let trips: Vec<_> = memories(&lib.store, today).unwrap().into_iter().filter(|m| m.kind == MemoryKind::Trip).collect();
    assert_eq!(trips.len(), 1);
    assert_eq!(trips[0].title, "Japan");
    let (mut got, mut want) = (trips[0].ids.clone(), japan.clone());
    got.sort();
    want.sort();
    assert_eq!(got, want);
    assert!(japan.contains(&trips[0].cover));
}

#[test]
fn a_trip_to_one_city_is_named_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    for d in 1..=9 {
        lib.photo(&format!("2025-03-0{d}"), Some(PARIS));
    }
    for d in 10..=14 {
        lib.photo(&format!("2025-03-{d}"), Some(TOKYO));
    }
    let today = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
    let got = memories(&lib.store, today).unwrap();
    assert_eq!(got.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["Tokyo"]);
}
