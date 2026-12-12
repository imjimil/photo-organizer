//! The import history: each import, what it brought in, and taking one back out.
mod common;
use std::path::Path;

use common::write_png;
use opal_core::library::{scan_source, CancelToken};
use opal_core::store::{Sort, Store, View};
use opal_core::types::SourceId;
use opal_core::types::ContentHash;

/// Where an import files a photo (Opal's day folders).
const DAY: &str = "2024/2024-05-01";

/// A store with library folders scanned from `dir/<name>`, each holding the PNGs given by seed.
fn library(dir: &Path, folders: &[(&str, &[u8])]) -> (Store, Vec<SourceId>) {
    let store = Store::open(&dir.join("opal.db")).unwrap();
    for (name, seeds) in folders {
        for s in *seeds {
            write_png(&dir.join(name).join(DAY).join(format!("p{s}.png")), 8, 8, *s);
        }
        store.add_source(name, &dir.join(name)).unwrap();
    }
    for src in store.list_sources().unwrap() {
        scan_source(&store, &src, &dir.join("thumbs"), &CancelToken::new()).unwrap();
    }
    let ids = folders.iter().map(|(n, _)| store.list_sources().unwrap().into_iter().find(|s| s.name == *n).unwrap().id).collect();
    (store, ids)
}

fn hash(dir: &Path, folder: &str, seed: u8) -> ContentHash {
    ContentHash::from_file(&dir.join(folder).join(DAY).join(format!("p{seed}.png"))).unwrap()
}

#[test]
fn an_import_lists_what_it_copied_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1, 2, 3])]);
    let a = store.begin_import("phone", "Jamie’s iPhone", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[hash(dir.path(), "lib", 1), hash(dir.path(), "lib", 2)]).unwrap();
    assert!(store.finish_import(a).unwrap());
    let b = store.begin_import("folder", "EOS_DIGITAL", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(b, &[hash(dir.path(), "lib", 3)]).unwrap();
    store.finish_import(b).unwrap();
    let rows = store.imports().unwrap();
    assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.kind.as_str(), r.count)).collect::<Vec<_>>(), [("EOS_DIGITAL", "folder", 1), ("Jamie’s iPhone", "phone", 2)]);
}

#[test]
fn an_import_that_copied_nothing_leaves_no_row() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1])]);
    let a = store.begin_import("phone", "iPhone", &src[0], &dir.path().join("lib")).unwrap();
    assert!(!store.finish_import(a).unwrap());
    assert!(store.imports().unwrap().is_empty());
}

#[test]
fn a_photo_belongs_to_the_import_that_first_copied_it() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1])]);
    let h = hash(dir.path(), "lib", 1);
    let a = store.begin_import("phone", "A", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, std::slice::from_ref(&h)).unwrap();
    let b = store.begin_import("phone", "B", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(b, &[h]).unwrap();
    assert!(!store.finish_import(b).unwrap());
    assert_eq!(store.imports().unwrap().iter().map(|r| (r.name.as_str(), r.count)).collect::<Vec<_>>(), [("A", 1)]);
}

#[test]
fn import_files_are_only_those_in_the_imports_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1]), ("other", &[1])]);
    let a = store.begin_import("phone", "A", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[hash(dir.path(), "lib", 1)]).unwrap();
    let files = store.import_files(a).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].1, dir.path().join("lib").join(DAY).join("p1.png"));
}

#[test]
fn forgetting_an_import_forgets_its_photos_imported_and_empty_albums() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1])]);
    let h = hash(dir.path(), "lib", 1);
    let a = store.begin_import("photos", "Photos Library", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, std::slice::from_ref(&h)).unwrap();
    store.remember_photos_imported(&[("abc".into(), h.clone())]).unwrap();
    let theirs = store.create_album("Trip").unwrap();
    store.add_to_album(theirs, std::slice::from_ref(&h)).unwrap();
    store.tag_album_import(theirs, a).unwrap();
    let mine = store.create_album("Mine").unwrap();
    store.add_to_album(mine, std::slice::from_ref(&h)).unwrap();

    let ids: Vec<_> = store.import_files(a).unwrap().into_iter().map(|(id, _)| id).collect();
    store.mark_gone(&ids).unwrap();
    store.forget_import(a).unwrap();
    assert!(store.imports().unwrap().is_empty());
    assert!(store.photos_imported().unwrap().is_empty());
    assert_eq!(store.albums().unwrap().into_iter().map(|x| x.name).collect::<Vec<_>>(), ["Mine"]);
}

#[test]
fn an_import_view_shows_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1, 2, 3])]);
    let a = store.begin_import("folder", "Card", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[hash(dir.path(), "lib", 1), hash(dir.path(), "lib", 3)]).unwrap();
    let mut shown: Vec<_> = store.page_sorted(&View::Import(a), Sort::Newest, 0, 50).unwrap().into_iter().map(|r| r.file.rel_path).collect();
    shown.sort();
    assert_eq!(shown, ["2024/2024-05-01/p1.png", "2024/2024-05-01/p3.png"]);
}

#[test]
fn a_photo_says_which_import_brought_it() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1, 2])]);
    let a = store.begin_import("phone", "Jamie’s iPhone", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[hash(dir.path(), "lib", 1)]).unwrap();
    assert_eq!(store.import_of(&hash(dir.path(), "lib", 1)).unwrap().map(|x| x.0), Some("Jamie’s iPhone".to_string()));
    assert_eq!(store.import_of(&hash(dir.path(), "lib", 2)).unwrap(), None);
    store.rename_import(a, "Old phone").unwrap();
    assert_eq!(store.imports().unwrap()[0].name, "Old phone");
}

#[test]
fn migration_backfills_the_photos_and_phone_imports() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = library(dir.path(), &[("lib", &[1, 2, 3])]);
    let (h1, h2) = (hash(dir.path(), "lib", 1), hash(dir.path(), "lib", 2));
    store.remember_photos_imported(&[("abc".into(), h1.clone()), ("phone:IMG_1.HEIC:9:0".into(), h2)]).unwrap();
    let trip = store.create_album("Trip").unwrap();
    store.add_to_album(trip, &[h1]).unwrap();
    drop(store);
    let sql = include_str!("../src/store/migrate_23.sql");
    let backfill = &sql[sql.find("-- backfill").expect("a backfill section")..];
    rusqlite::Connection::open(dir.path().join("opal.db")).unwrap().execute_batch(backfill).unwrap();
    let store = Store::open(&dir.path().join("opal.db")).unwrap();
    let mut rows: Vec<_> = store.imports().unwrap().into_iter().map(|r| (r.name, r.kind, r.count)).collect();
    rows.sort();
    assert_eq!(rows, [("Photos Library".to_string(), "photos".to_string(), 1), ("iPhone".to_string(), "phone".to_string(), 1)]);
    // Opal can't tell which of these it copied and which were already the user's: none can be removed.
    let photos = store.imports().unwrap().into_iter().find(|r| r.kind == "photos").unwrap();
    assert_eq!(photos.folder, None);
    assert!(store.import_files(photos.id).unwrap().is_empty());
}

#[test]
fn import_files_are_only_those_inside_the_folder_it_copied_into() {
    // The import folder sits inside a bigger library folder (Pictures/Opal inside Pictures): the user's own copy
    // elsewhere in Pictures is not the import's.
    let dir = tempfile::tempdir().unwrap();
    let pics = dir.path().join("Pictures");
    write_png(&pics.join("Opal").join(DAY).join("p1.png"), 8, 8, 1);
    write_png(&pics.join("Edits/p1.png"), 8, 8, 1);
    let store = Store::open(&dir.path().join("opal.db")).unwrap();
    store.add_source("Pictures", &pics).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let a = store.begin_import("phone", "A", &src.id, &pics.join("Opal")).unwrap();
    store.add_import_items(a, &[ContentHash::from_file(&pics.join("Edits/p1.png")).unwrap()]).unwrap();
    assert_eq!(store.import_files(a).unwrap().into_iter().map(|(_, p)| p).collect::<Vec<_>>(), [pics.join("Opal").join(DAY).join("p1.png")]);
}

#[test]
fn a_later_copy_inside_the_import_folder_is_not_the_imports() {
    // The user copies an imported photo into another folder inside the import folder: only the import's copy goes.
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1])]);
    let a = store.begin_import("folder", "Card", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[hash(dir.path(), "lib", 1)]).unwrap();
    std::fs::create_dir_all(dir.path().join("lib/Best")).unwrap();
    std::fs::copy(dir.path().join("lib").join(DAY).join("p1.png"), dir.path().join("lib/Best/p1.png")).unwrap();
    let source = store.list_sources().unwrap().remove(0);
    scan_source(&store, &source, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    assert_eq!(store.import_files(a).unwrap().into_iter().map(|(_, p)| p).collect::<Vec<_>>(), [dir.path().join("lib").join(DAY).join("p1.png")]);
}

#[test]
fn an_import_shows_before_its_photos_are_scanned() {
    let dir = tempfile::tempdir().unwrap();
    let (store, src) = library(dir.path(), &[("lib", &[1])]);
    let a = store.begin_import("phone", "A", &src[0], &dir.path().join("lib")).unwrap();
    store.add_import_items(a, &[ContentHash::from_bytes(b"not scanned yet")]).unwrap();
    assert_eq!(store.imports().unwrap().iter().map(|r| r.count).collect::<Vec<_>>(), [1]);
}
