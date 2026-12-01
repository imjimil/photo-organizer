mod common;
use common::write_png;
use opal_core::error::Error;
use opal_core::library::{ensure_thumbnail, scan_source, CancelToken};
use opal_core::store::{Source, Store};
use opal_core::types::Stage;

fn setup() -> (tempfile::TempDir, Store, Source) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    for i in 0..3 {
        write_png(&root.join(format!("q{i}.png")), 8, 8, i);
    }
    std::fs::write(root.join("notes.txt"), "hi").unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    (dir, store, src)
}

fn scan(store: &Store, src: &Source) -> opal_core::library::ScanReport {
    scan_source(store, src, &src.path.with_file_name("thumbs"), &CancelToken::new()).unwrap()
}

#[test]
fn scan_adds_images_and_ignores_non_images() {
    let (_d, store, src) = setup();
    assert_eq!(scan(&store, &src).added, 3);
}

#[test]
fn rescan_unchanged_skips_hashing() {
    let (_d, store, src) = setup();
    scan(&store, &src);
    let r = scan(&store, &src);
    assert_eq!((r.unchanged, r.added), (3, 0));
}

#[test]
fn rename_reuses_hash() {
    let (_d, store, src) = setup();
    scan(&store, &src);
    let h = opal_core::types::ContentHash::from_file(&src.path.join("q0.png")).unwrap();
    store.mark_done(Stage::Ocr, &h, "fake").unwrap();
    std::fs::rename(src.path.join("q0.png"), src.path.join("renamed.png")).unwrap();
    let r = scan(&store, &src);
    assert_eq!((r.moved_or_copied, r.missing), (1, 1));
    let rows = store.images_for_hash(&h).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].file.rel_path, "renamed.png");
    assert!(store.pending(Stage::Ocr, "fake", 10).unwrap().iter().all(|w| w.content_hash != h));
}

#[test]
fn copy_into_second_source_shares_hash() {
    let (d, store, src) = setup();
    scan(&store, &src);
    let other = d.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(src.path.join("q1.png"), other.join("copy.png")).unwrap();
    store.add_source("other", &other).unwrap();
    let src_b = store.list_sources().unwrap().remove(1);
    assert_eq!(scan(&store, &src_b).moved_or_copied, 1);
    let h = opal_core::types::ContentHash::from_file(&other.join("copy.png")).unwrap();
    assert_eq!(store.images_for_hash(&h).unwrap().len(), 2);
    let pending: Vec<_> = store.pending(Stage::Ocr, "fake", 100).unwrap().into_iter().filter(|w| w.content_hash == h).collect();
    assert_eq!(pending.len(), 1);
}

#[test]
fn broken_files_fail_without_stopping_scan() {
    let (_d, store, src) = setup();
    std::fs::write(src.path.join("broken.png"), b"").unwrap();
    let good = std::fs::read(src.path.join("q2.png")).unwrap();
    std::fs::write(src.path.join("half.png"), &good[..good.len() / 3]).unwrap();
    let r = scan(&store, &src);
    assert_eq!((r.added, r.failed), (5, 2));
    let reasons: Vec<_> = store.failures().unwrap().into_iter().map(|f| f.reason).collect();
    assert!(reasons.iter().any(|r| r.contains("broken.png")));
    assert!(reasons.iter().any(|r| r.contains("half.png")));
}

#[test]
fn missing_root_marks_offline_not_deleted() {
    let (_d, store, src) = setup();
    scan(&store, &src);
    let before = store.visible_hashes().unwrap();
    std::fs::rename(&src.path, src.path.with_file_name("unplugged")).unwrap();
    let r = scan(&store, &src);
    assert_eq!(r.missing, 0);
    assert!(!store.list_sources().unwrap()[0].online);
    std::fs::rename(src.path.with_file_name("unplugged"), &src.path).unwrap();
    scan(&store, &src);
    assert_eq!(store.visible_hashes().unwrap(), before);
}

#[test]
fn cancel_stops_early() {
    let (_d, store, src) = setup();
    let c = CancelToken::new();
    c.cancel();
    assert!(matches!(scan_source(&store, &src, &src.path.with_file_name("thumbs"), &c), Err(Error::Cancelled)));
}

#[test]
fn thumbnail_is_cached_and_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let img = dir.path().join("big.png");
    write_png(&img, 1200, 600, 7);
    let h = opal_core::types::ContentHash::from_file(&img).unwrap();
    let t = ensure_thumbnail(&dir.path().join("thumbs"), &h, &img, 512).unwrap();
    assert_eq!(image::image_dimensions(&t).unwrap(), (512, 256));
    let modified = std::fs::metadata(&t).unwrap().modified().unwrap();
    let t2 = ensure_thumbnail(&dir.path().join("thumbs"), &h, &img, 512).unwrap();
    assert_eq!((t2.clone(), std::fs::metadata(&t2).unwrap().modified().unwrap()), (t, modified));
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_reported_and_scan_continues() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, store, src) = setup();
    let locked = src.path.join("locked.png");
    write_png(&locked, 8, 8, 9);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let r = scan(&store, &src);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!((r.added, r.failed), (3, 1));
    assert!(r.errors.iter().any(|(rel, why)| rel == "locked.png" && !why.is_empty()));
    assert!(store.list_sources().unwrap()[0].last_scan_at.is_some(), "scan completed");
}

#[test]
fn identical_copies_in_one_scan_all_index() {
    let (_d, store, src) = setup();
    for i in 0..24 {
        write_png(&src.path.join(format!("d{i}/same.png")), 64, 64, 200);
    }
    let r = scan(&store, &src);
    assert_eq!(r.failed, 0, "{:?}", store.failures().unwrap());
    assert!(store.failures().unwrap().is_empty());
}

#[test]
fn heic_is_marked_failed_not_ignored() {
    let (_d, store, src) = setup();
    std::fs::write(src.path.join("IMG_0001.HEIC"), b"not really heic").unwrap();
    let r = scan(&store, &src);
    assert_eq!(r.failed, 1);
    assert!(store.failures().unwrap().iter().any(|f| f.stage == Stage::Ocr));
}

#[test]
fn rescan_regenerates_missing_thumbnail() {
    let (_d, store, src) = setup();
    let thumbs = src.path.with_file_name("thumbs");
    scan(&store, &src);
    let row = store.library_page(0, 1).unwrap().remove(0);
    let path = opal_core::library::thumbnail_path(&thumbs, &row.file.content_hash);
    assert!(store.thumb_size(&row.file.content_hash).unwrap().is_some());
    std::fs::remove_file(&path).unwrap();
    scan(&store, &src);
    assert!(path.exists());
}
