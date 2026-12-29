//! Importing from a camera card or phone folder: copies filed by day, nothing the library holds twice, never
//! an overwrite, and the card left as it was.
mod common;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use common::{ascii, write_jpeg_with_exif, write_png};
use exif::Tag;
use opal_core::library::{import, scan_source, CancelToken};
use opal_core::store::Store;

fn set_mtime(p: &Path, secs: u64) {
    std::fs::File::options().write(true).open(p).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
}

fn files(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    out.sort();
    out
}

#[test]
fn a_card_is_copied_in_by_day_once() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, card) = (dir.path().join("lib"), dir.path().join("card"));
    write_png(&lib.join("old.png"), 8, 8, 1);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &lib).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();

    std::fs::create_dir_all(card.join("DCIM/100APPLE")).unwrap();
    std::fs::copy(lib.join("old.png"), card.join("DCIM/100APPLE/again.png")).unwrap(); // already in the library
    let taken = [ascii(Tag::DateTimeOriginal, "2023:07:14 18:30:05")];
    write_jpeg_with_exif(&card.join("DCIM/100APPLE/IMG_0001.JPG"), 8, 8, &taken);
    std::fs::copy(env!("CARGO_MANIFEST_DIR").to_string() + "/tests/fixtures/clip.mp4", card.join("DCIM/100APPLE/IMG_0001.MOV")).unwrap();
    write_png(&card.join("DCIM/100APPLE/scan.png"), 8, 8, 2);
    set_mtime(&card.join("DCIM/100APPLE/scan.png"), 1_600_000_000); // 2020-09-13, no capture date inside
    write_jpeg_with_exif(&card.join("DCIM/101APPLE/IMG_0001.JPG"), 9, 9, &taken); // same name, other picture
    std::fs::write(card.join("DCIM/notes.txt"), "not a photo").unwrap();
    let before = files(&card);

    let report = import(&store, &card, &lib, &CancelToken::new(), &|_, _| {}).unwrap();
    assert_eq!((report.copied, report.already), (4, 1), "{report:?}");
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let day = |y: &str, d: &str| format!("{y}/{d}");
    let (summer, scan) = (day("2023", "2023-07-14"), day("2020", "2020-09-13"));
    assert_eq!(
        files(&lib),
        [
            format!("{scan}/scan.png"),
            format!("{summer}/IMG_0001 (2).JPG"),
            format!("{summer}/IMG_0001.JPG"),
            format!("{summer}/IMG_0001.MOV"),
            "old.png".to_string(),
        ]
    );
    let copied = lib.join(&scan).join("scan.png");
    assert_eq!(std::fs::metadata(&copied).unwrap().modified().unwrap(), UNIX_EPOCH + Duration::from_secs(1_600_000_000), "keeps the file's date");
    assert_eq!(files(&card), before, "the card is left as it was");

    // Again, before the library is rescanned: nothing new, nothing doubled.
    let again = import(&store, &card, &lib, &CancelToken::new(), &|_, _| {}).unwrap();
    assert_eq!((again.copied, again.already), (0, 5));
}

#[test]
fn a_stopped_import_keeps_what_it_copied_and_says_it_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, card) = (dir.path().join("lib"), dir.path().join("card"));
    std::fs::create_dir_all(&lib).unwrap();
    for i in 0..4u8 {
        write_png(&card.join(format!("p{i}.png")), 8, 8, i * 40);
    }
    let store = Store::open_in_memory().unwrap();
    let cancel = CancelToken::new();
    let report = import(&store, &card, &lib, &cancel, &|done, _| {
        if done == 2 {
            cancel.cancel();
        }
    })
    .unwrap();
    assert!(report.stopped);
    assert_eq!(report.copied, 2);
    assert_eq!(files(&lib).len(), 2, "whole files only: {:?}", files(&lib));
}

#[test]
fn import_reports_the_content_it_copied() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, card) = (dir.path().join("lib"), dir.path().join("card"));
    write_png(&lib.join("old.png"), 8, 8, 1);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &lib).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    std::fs::create_dir_all(&card).unwrap();
    std::fs::copy(lib.join("old.png"), card.join("again.png")).unwrap();
    write_png(&card.join("a.png"), 8, 8, 2);
    write_png(&card.join("b.png"), 8, 8, 3);
    let report = import(&store, &card, &lib, &CancelToken::new(), &|_, _| {}).unwrap();
    let mut got = report.hashes.clone();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    let mut want = vec![opal_core::types::ContentHash::from_file(&card.join("a.png")).unwrap(), opal_core::types::ContentHash::from_file(&card.join("b.png")).unwrap()];
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, want);
}

#[test]
fn an_import_is_named_for_the_card_or_folder_it_came_from() {
    use opal_core::library::import_label;
    assert_eq!(import_label(Path::new("/Volumes/EOS_DIGITAL/DCIM")), ("card", "EOS_DIGITAL".to_string()));
    assert_eq!(import_label(Path::new("/Volumes/Untitled")), ("card", "Untitled".to_string()));
    assert_eq!(import_label(Path::new("/Users/a/Desktop/Trip/DCIM")), ("card", "Trip".to_string()));
    assert_eq!(import_label(Path::new("/Users/a/Desktop/Trip")), ("folder", "Trip".to_string()));
}

#[test]
fn free_space_reads_the_disk_a_folder_is_on() {
    let dir = tempfile::tempdir().unwrap();
    assert!(opal_core::library::free_space(dir.path()).is_some_and(|n| n > 0));
}

#[test]
fn a_folder_is_surveyed_before_it_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    write_png(&dir.path().join("a.png"), 8, 8, 1);
    write_png(&dir.path().join("sub/b.png"), 8, 8, 2);
    std::fs::write(dir.path().join("notes.txt"), "not a photo").unwrap();
    let bytes = std::fs::metadata(dir.path().join("a.png")).unwrap().len() + std::fs::metadata(dir.path().join("sub/b.png")).unwrap().len();
    assert_eq!(opal_core::library::survey(dir.path()), (2, bytes));
}

#[test]
fn photos_moved_to_the_trash_are_imported_again() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, card) = (dir.path().join("lib"), dir.path().join("card"));
    write_png(&card.join("a.png"), 8, 8, 2);
    std::fs::create_dir_all(&lib).unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &lib).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    assert_eq!(import(&store, &card, &lib, &CancelToken::new(), &|_, _| {}).unwrap().copied, 1);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    for f in files(&lib) {
        std::fs::remove_file(lib.join(f)).unwrap();
    }
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    assert_eq!(import(&store, &card, &lib, &CancelToken::new(), &|_, _| {}).unwrap().copied, 1);
}

/// Someone wipes the card once an import says all is in: a folder it could not open has to be told.
#[cfg(unix)]
#[test]
fn a_folder_that_would_not_open_is_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (to, card) = (dir.path().join("lib"), dir.path().join("card"));
    write_png(&card.join("a.png"), 8, 8, 1);
    write_png(&card.join("locked/b.png"), 8, 8, 2);
    let lock = |mode| std::fs::set_permissions(card.join("locked"), std::fs::Permissions::from_mode(mode)).unwrap();
    lock(0o000);
    let report = import(&Store::open_in_memory().unwrap(), &card, &to, &CancelToken::new(), &|_, _| {}).unwrap();
    lock(0o755);
    assert_eq!((report.copied, report.failed.len()), (1, 1));
    assert_eq!(report.failed[0].0, card.join("locked"));
}
