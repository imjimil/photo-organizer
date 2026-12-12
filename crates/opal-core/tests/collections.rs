mod common;
use common::{seed, store_with_source};
use opal_core::store::{Sort, View};
use std::path::Path;

#[test]
fn favorite_is_per_content_and_idempotent() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    seed(&s, &src, "copy/a.png", b"a");
    seed(&s, &src, "b.png", b"b");
    s.set_favorite(std::slice::from_ref(&a), true).unwrap();
    s.set_favorite(std::slice::from_ref(&a), true).unwrap();
    let favs = s.page_sorted(&View::Favorites, Sort::Newest, 0, 10).unwrap();
    assert_eq!(favs.len(), 1);
    assert!(favs[0].favorite);
    assert!(s.page_sorted(&View::All, Sort::Newest, 0, 10).unwrap().iter().any(|r| r.favorite && r.file.content_hash == a));
    s.set_favorite(&[a], false).unwrap();
    assert!(s.page_sorted(&View::Favorites, Sort::Newest, 0, 10).unwrap().is_empty());
}

#[test]
fn album_lifecycle() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    let id = s.create_album("Grief").unwrap();
    s.add_to_album(id, &[a.clone(), a.clone()]).unwrap();
    s.add_to_album(id, std::slice::from_ref(&a)).unwrap();
    let albums = s.albums().unwrap();
    assert_eq!((albums[0].name.as_str(), albums[0].count, albums[0].cover.clone()), ("Grief", 1, Some(a.clone())));
    assert_eq!(s.albums_for(&a).unwrap(), vec![id]);
    s.rename_album(id, "Loss").unwrap();
    assert_eq!(s.albums().unwrap()[0].name, "Loss");
    assert_eq!(s.page_sorted(&View::Album(id), Sort::Newest, 0, 10).unwrap().len(), 1);
    s.remove_from_album(id, &[a]).unwrap();
    assert!(s.page_sorted(&View::Album(id), Sort::Newest, 0, 10).unwrap().is_empty());
    s.delete_album(id).unwrap();
    assert!(s.albums().unwrap().is_empty());
}

#[test]
fn views_filter_by_folder() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let other = s.add_source("other", Path::new("/other")).unwrap();
    seed(&s, &src, "a.png", b"a");
    seed(&s, &other, "b.png", b"b");
    assert_eq!(s.page_sorted(&View::Folder(other.clone()), Sort::Newest, 0, 10).unwrap().len(), 1);
    assert_eq!(s.page_sorted(&View::All, Sort::Newest, 0, 10).unwrap().len(), 2);
    assert_eq!(s.page_sorted(&View::Recent, Sort::Newest, 0, 10).unwrap().len(), 2);
}

fn names(rows: Vec<opal_core::store::ImageRow>) -> Vec<String> {
    rows.into_iter().map(|r| r.file.rel_path).collect()
}

fn dated(s: &opal_core::store::Store, src: &opal_core::types::SourceId, n: usize) {
    for i in 0..n {
        let bytes = format!("img{i}");
        let h = opal_core::types::ContentHash::from_bytes(bytes.as_bytes());
        s.upsert_image(&opal_core::store::ImageFile {
            source_id: src.clone(),
            rel_path: format!("{i:02}.png"),
            content_hash: h,
            size: 1,
            mtime: 1_700_000_000 + i as i64,
            width: Some(10),
            height: Some(10),
        })
        .unwrap();
    }
}

#[test]
fn sort_oldest_reverses_newest() {
    let (s, src) = store_with_source(Path::new("/lib"));
    dated(&s, &src, 5);
    let newest = names(s.page_sorted(&View::All, Sort::Newest, 0, 10).unwrap());
    let mut oldest = names(s.page_sorted(&View::All, Sort::Oldest, 0, 10).unwrap());
    assert_eq!(newest[0], "04.png");
    oldest.reverse();
    assert_eq!(newest, oldest);
}

#[test]
fn shuffle_is_stable_per_seed_and_differs_across_seeds() {
    let (s, src) = store_with_source(Path::new("/lib"));
    dated(&s, &src, 30);
    let pages = |seed| -> Vec<String> { (0..3).flat_map(|p| names(s.page_sorted(&View::All, Sort::Shuffle(seed), p * 10, 10).unwrap())).collect() };
    let (a, b, c) = (pages(7), pages(7), pages(8));
    assert_eq!(a, b);
    assert_eq!(a.iter().collect::<std::collections::HashSet<_>>().len(), 30);
    assert_ne!(a, c);
    assert_ne!(a, names(s.page_sorted(&View::All, Sort::Newest, 0, 30).unwrap()));
}

#[test]
fn shuffle_works_for_large_seeds() {
    let (s, src) = store_with_source(Path::new("/lib"));
    dated(&s, &src, 30);
    let by_id: Vec<String> = (0..30).map(|i| format!("{i:02}.png")).collect();
    for seed in [3_500_000_000u32, 4_000_000_000, u32::MAX] {
        let got = names(s.page_sorted(&View::All, Sort::Shuffle(seed), 0, 30).unwrap());
        assert_eq!(got.len(), 30);
        assert_ne!(got, by_id, "seed {seed} must still shuffle");
    }
}

#[test]
fn notes_round_trip() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    assert_eq!(s.note(&a).unwrap(), None);
    s.set_note(&a, "  Grandma's 80th  ").unwrap();
    assert_eq!(s.note(&a).unwrap().as_deref(), Some("Grandma's 80th"));
    s.set_note(&a, "  ").unwrap();
    assert_eq!(s.note(&a).unwrap(), None);
}

#[test]
fn adding_reports_only_what_is_new_so_undo_takes_back_only_that() {
    let (s, src) = common::store_with_source(std::path::Path::new("/lib"));
    let (a, b) = (common::seed(&s, &src, "a.png", b"a"), common::seed(&s, &src, "b.png", b"b"));
    let album = s.create_album("Trip").unwrap();
    assert_eq!(s.add_to_album(album, std::slice::from_ref(&a)).unwrap(), vec![a.clone()]);
    assert_eq!(s.add_to_album(album, &[a.clone(), b.clone()]).unwrap(), vec![b.clone()], "a was already in");
    s.add_tags(std::slice::from_ref(&a), &["beach"]).unwrap();
    let added = s.add_tags(&[a.clone(), b.clone()], &["Beach", "sun"]).unwrap();
    assert_eq!(added, vec![("beach".to_string(), vec![b.clone()]), ("sun".to_string(), vec![a, b])], "one spelling per tag; a had beach");
}

#[test]
fn photos_library_imports_are_remembered() {
    let (s, src) = store_with_source(Path::new("/lib"));
    let a = seed(&s, &src, "a.png", b"a");
    assert!(s.photos_imported().unwrap().is_empty());
    s.remember_photos_imported(&[("ID-1/L0/001".into(), a.clone())]).unwrap();
    s.remember_photos_imported(&[("ID-1/L0/001".into(), a.clone())]).unwrap(); // again: no error
    let known = s.photos_imported().unwrap();
    assert_eq!(known.len(), 1);
    assert_eq!(known.get("ID-1/L0/001"), Some(&a));
}
