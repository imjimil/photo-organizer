//! Adjust Date and Time and Adjust Location: set by hand, kept over what files say, also after a rescan.
use opal_core::library::meta::{Facts, Meta};
use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, ImageId, SourceId};

fn add(store: &Store, src: &SourceId, name: &str, taken: Option<i64>, at: Option<(f64, f64)>) -> ContentHash {
    let h = ContentHash::from_bytes(name.as_bytes());
    let _: ImageId = store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: name.into(), content_hash: h.clone(), size: 1, mtime: 500, width: Some(4), height: Some(4) }).unwrap();
    read(store, src, name, &h, taken, at);
    h
}

/// What a (re)scan does: records what the file says.
fn read(store: &Store, src: &SourceId, name: &str, h: &ContentHash, taken: Option<i64>, at: Option<(f64, f64)>) {
    let m = Meta { taken_at: taken, facts: Facts { lat: at.map(|a| a.0), lon: at.map(|a| a.1), orientation: 1, ..Default::default() }, ..Default::default() };
    store.set_meta(src, name, h, &m).unwrap();
}

fn setup() -> (tempfile::TempDir, Store, SourceId) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", dir.path()).unwrap();
    let src = store.list_sources().unwrap().remove(0).id;
    (dir, store, src)
}

fn taken(store: &Store, name: &str) -> Option<i64> {
    let ids = (1..=3).map(ImageId).filter_map(|id| store.image(id).unwrap());
    ids.into_iter().find(|r| r.file.rel_path == name).unwrap().taken_at
}

#[test]
fn shifting_dates_keeps_their_order_and_outlasts_a_rescan() {
    let (_d, store, src) = setup();
    let a = add(&store, &src, "a.jpg", Some(1_000), None);
    let b = add(&store, &src, "b.jpg", None, None); // no date: moves from its file's time
    store.shift_dates(&[a.clone(), b.clone(), a.clone()], 3_600).unwrap(); // a listed twice moves once
    assert_eq!((taken(&store, "a.jpg"), taken(&store, "b.jpg")), (Some(4_600), Some(4_100)));
    read(&store, &src, "a.jpg", &a, Some(1_000), None);
    assert_eq!(taken(&store, "a.jpg"), Some(4_600));
    store.shift_dates(&[a], -3_600).unwrap(); // undo
    assert_eq!(taken(&store, "a.jpg"), Some(1_000));
}

#[test]
fn a_place_set_by_hand_replaces_the_files_and_can_be_removed() {
    let (_d, store, src) = setup();
    let a = add(&store, &src, "a.jpg", Some(1), Some((35.6595, 139.7005))); // Tokyo
    let b = add(&store, &src, "b.jpg", Some(2), None);
    let before = store.set_places(&[(a.clone(), Some((48.8584, 2.2945))), (b.clone(), Some((48.8584, 2.2945)))]).unwrap();
    assert_eq!(before, [Some((35.6595, 139.7005)), None]);
    read(&store, &src, "a.jpg", &a, Some(1), Some((35.6595, 139.7005)));
    let fa = store.facts(&a).unwrap().unwrap();
    assert_eq!((fa.lat, fa.lon), (Some(48.8584), Some(2.2945)));
    let countries = opal_core::geo::places(&store).unwrap();
    assert_eq!((countries.len(), countries[0].country.as_str(), countries[0].count), (1, "France", 2));
    store.set_places(&[(a.clone(), None)]).unwrap();
    read(&store, &src, "a.jpg", &a, Some(1), Some((35.6595, 139.7005)));
    assert_eq!(store.facts(&a).unwrap().unwrap().lat, None);
}

#[test]
fn a_place_can_be_set_before_the_file_is_read() {
    let (_d, store, src) = setup();
    let h = ContentHash::from_bytes(b"new.jpg");
    store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: "new.jpg".into(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(4), height: Some(4) }).unwrap();
    assert_eq!(store.set_places(&[(h.clone(), Some((1.0, 2.0)))]).unwrap(), [None]);
    read(&store, &src, "new.jpg", &h, None, None);
    assert_eq!(store.facts(&h).unwrap().unwrap().lat, Some(1.0));
}

#[test]
fn cities_are_found_by_how_their_name_starts() {
    let hits = opal_core::geo::search("pari", 5);
    assert_eq!((hits[0].city, hits[0].country), ("Paris", "France"));
    assert!(opal_core::geo::search("sao pa", 3).iter().any(|s| s.city == "São Paulo"));
    assert!(opal_core::geo::search("  ", 5).is_empty());
}
