//! Hidden photos: gone from every view and search, shown only by the Hidden album, back when unhidden.
use opal_core::library::meta::{Facts, Meta};
use opal_core::store::{ImageFile, Sort, Store, View};
use opal_core::types::{ContentHash, SourceId};

fn add(store: &Store, src: &SourceId, name: &str) -> ContentHash {
    let h = ContentHash::from_bytes(name.as_bytes());
    store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: name.into(), content_hash: h.clone(), size: 1, mtime: 1, width: Some(4), height: Some(4) }).unwrap();
    let m = Meta { taken_at: Some(100), facts: Facts { lat: Some(48.8584), lon: Some(2.2945), orientation: 1, ..Default::default() }, ..Default::default() };
    store.set_meta(src, name, &h, &m).unwrap();
    h
}

fn names(store: &Store, view: &View) -> Vec<String> {
    store.page_sorted(view, Sort::Newest, 0, 100).unwrap().into_iter().map(|r| r.file.rel_path).collect()
}

#[test]
fn a_hidden_photo_shows_only_in_the_hidden_album() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", dir.path()).unwrap();
    let src = store.list_sources().unwrap().remove(0).id;
    let a = add(&store, &src, "a.jpg");
    add(&store, &src, "b.jpg");
    store.set_favorite(std::slice::from_ref(&a), true).unwrap();

    store.set_hidden(std::slice::from_ref(&a), true).unwrap();
    assert_eq!(names(&store, &View::All), ["b.jpg"]);
    assert!(names(&store, &View::Favorites).is_empty());
    assert_eq!(names(&store, &View::Hidden), ["a.jpg"]);
    assert_eq!(store.hidden_count().unwrap(), 1);
    assert!(!store.visible_hashes().unwrap().contains(&a)); // search and Similar
    assert_eq!(store.timeline().unwrap().len(), 1); // Memories
    assert_eq!(opal_core::geo::places(&store).unwrap()[0].count, 1); // Places
    assert!(store.images_for_hash(&a).unwrap().is_empty()); // search results

    store.set_hidden(&[a], false).unwrap();
    assert_eq!(names(&store, &View::All).len(), 2);
    assert!(names(&store, &View::Hidden).is_empty());
    assert_eq!(store.hidden_count().unwrap(), 0);
}
