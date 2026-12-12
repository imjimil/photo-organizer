//! Keeping XMP sidecars up to date, and getting a library back from them.
mod common;
use std::path::Path;

use opal_core::jobs::write_sidecars;
use opal_core::library::xmp::{parse, sidecar_for};
use opal_core::library::{scan_source, CancelToken};
use opal_core::store::{Flag, Source, Store};
use opal_core::types::ContentHash;

fn source(store: &Store, dir: &Path, name: &str) -> Source {
    let id = store.add_source(name, dir).unwrap();
    store.list_sources().unwrap().into_iter().find(|s| s.id == id).unwrap()
}

fn scan(store: &Store, src: &Source) {
    scan_source(store, src, &src.path.with_file_name(format!("thumbs-{}", src.name)), &CancelToken::new()).unwrap();
}

fn hash(store: &Store, rel: &str) -> ContentHash {
    store.recent_images(100).unwrap().into_iter().find(|r| r.file.rel_path == rel).unwrap().file.content_hash
}

fn read(photo: &Path) -> opal_core::library::xmp::Props {
    parse(&std::fs::read_to_string(sidecar_for(photo)).unwrap_or_else(|e| panic!("no sidecar for {photo:?}: {e}")))
}

#[test]
fn writes_for_every_copy() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    common::write_png(&a.join("x.png"), 8, 8, 3);
    std::fs::create_dir_all(&b).unwrap();
    std::fs::copy(a.join("x.png"), b.join("copy.png")).unwrap();
    let store = Store::open_in_memory().unwrap();
    let (sa, sb) = (source(&store, &a, "a"), source(&store, &b, "b"));
    scan(&store, &sa);
    scan(&store, &sb);
    let h = hash(&store, "x.png");
    store.set_rating(std::slice::from_ref(&h), 4).unwrap();
    store.add_tags(std::slice::from_ref(&h), &["beach"]).unwrap();
    let report = write_sidecars(&store, &CancelToken::new()).unwrap();
    assert_eq!((report.written, report.failed.len()), (2, 0));
    for photo in [a.join("x.png"), b.join("copy.png")] {
        let p = read(&photo);
        assert_eq!((p.rating, p.tags), (Some(4), vec!["beach".to_string()]));
    }
    assert_eq!(store.xmp_dirty_count().unwrap(), 0);
    assert_eq!(write_sidecars(&store, &CancelToken::new()).unwrap().written, 0, "nothing left to do");
}

#[cfg(unix)]
#[test]
fn read_only_folder_reports_and_continues() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    common::write_png(&a.join("x.png"), 8, 8, 3);
    std::fs::create_dir_all(&b).unwrap();
    std::fs::copy(a.join("x.png"), b.join("x.png")).unwrap();
    let store = Store::open_in_memory().unwrap();
    let (sa, sb) = (source(&store, &a, "a"), source(&store, &b, "b"));
    scan(&store, &sa);
    scan(&store, &sb);
    store.set_rating(&[hash(&store, "x.png")], 2).unwrap();
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o555)).unwrap();
    let report = write_sidecars(&store, &CancelToken::new()).unwrap();
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(report.written, 1);
    assert_eq!(report.failed.len(), 1);
    assert!(report.failed[0].1.ends_with("x.png.xmp"), "{:?}", report.failed);
    assert_eq!(read(&b.join("x.png")).rating, Some(2));
}

#[test]
fn reject_keeps_its_stars() {
    let dir = tempfile::tempdir().unwrap();
    common::write_png(&dir.path().join("lib/x.png"), 8, 8, 1);
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, &dir.path().join("lib"), "lib");
    scan(&store, &src);
    let h = hash(&store, "x.png");
    store.set_rating(std::slice::from_ref(&h), 3).unwrap();
    store.set_flag(std::slice::from_ref(&h), Flag::Reject).unwrap();
    write_sidecars(&store, &CancelToken::new()).unwrap();
    let p = read(&dir.path().join("lib/x.png"));
    assert_eq!((p.rating, p.opal.flag, p.opal.stars), (Some(-1), -1, 3), "Lightroom's -1, with Opal's stars kept");
}

#[test]
fn scan_restores_from_sidecar() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib");
    common::write_png(&lib.join("x.png"), 8, 8, 1);
    common::write_png(&lib.join("y.png"), 8, 8, 2);
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, &lib, "lib");
    scan(&store, &src);
    let (x, y) = (hash(&store, "x.png"), hash(&store, "y.png"));
    store.set_rating(std::slice::from_ref(&x), 3).unwrap();
    store.set_flag(std::slice::from_ref(&x), Flag::Reject).unwrap();
    store.set_favorite(std::slice::from_ref(&y), true).unwrap();
    store.add_tags(std::slice::from_ref(&y), &["Mom & Dad"]).unwrap();
    store.set_note(&y, "At the lake").unwrap();
    store.turn(std::slice::from_ref(&y), 1).unwrap();
    store.set_crop(std::slice::from_ref(&y), Some([0.1, 0.1, 0.5, 0.5])).unwrap();
    store.set_adjust(std::slice::from_ref(&y), [0.25, 0.0, -0.5, 0.0]).unwrap();
    write_sidecars(&store, &CancelToken::new()).unwrap();
    drop(store);

    let fresh = Store::open_in_memory().unwrap();
    let src = source(&fresh, &lib, "lib");
    scan(&fresh, &src);
    let row = |rel: &str| fresh.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == rel).unwrap();
    let (rx, ry) = (row("x.png"), row("y.png"));
    assert_eq!((rx.rating, rx.flag), (3, Flag::Reject));
    assert!(ry.favorite);
    assert_eq!(fresh.tags_for(&y).unwrap(), vec!["Mom & Dad"]);
    assert_eq!(fresh.note(&y).unwrap().as_deref(), Some("At the lake"));
    assert_eq!(ry.edit.turns, 1);
    assert_eq!(ry.edit.crop, Some([0.1, 0.1, 0.5, 0.5]));
    assert_eq!(ry.edit.adjust, [0.25, 0.0, -0.5, 0.0]);
}

#[test]
fn named_faces_become_regions() {
    use opal_core::store::NewFace;
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib");
    for i in 0..3u8 {
        common::write_png(&lib.join(format!("{i}.png")), 40, 20, i * 40);
    }
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, &lib, "lib");
    scan(&store, &src);
    let v = [1.0f32, 0.0, 0.0, 0.0];
    for i in 0..3 {
        store.put_faces(&hash(&store, &format!("{i}.png")), &[NewFace { rect: [0.5, 0.25, 0.25, 0.5], score: 0.9, vector: &v }]).unwrap();
    }
    store.regroup_faces().unwrap();
    write_sidecars(&store, &CancelToken::new()).unwrap();
    assert!(read(&lib.join("0.png")).regions.is_empty(), "unnamed people are not written");
    let p = store.people().unwrap()[0].id;
    store.name_person(p, Some("Maya")).unwrap();
    write_sidecars(&store, &CancelToken::new()).unwrap();
    let props = read(&lib.join("0.png"));
    assert_eq!(props.size, Some((40, 20)));
    assert_eq!(props.regions.len(), 1);
    assert_eq!(props.regions[0].name, "Maya");
    let r = props.regions[0].rect;
    assert!(r.iter().zip([0.5, 0.25, 0.25, 0.5]).all(|(a, b)| (a - b).abs() < 1e-5), "{r:?}");
}

#[test]
fn a_sidecar_it_cannot_read_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    common::write_png(&dir.path().join("x.png"), 8, 8, 3);
    let side = sidecar_for(&dir.path().join("x.png"));
    let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain("<x:xmpmeta/>".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(&side, &utf16).unwrap();
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, dir.path(), "a");
    scan(&store, &src);
    store.set_rating(&[hash(&store, "x.png")], 4).unwrap();
    let report = write_sidecars(&store, &CancelToken::new()).unwrap();
    assert_eq!((report.written, report.failed.len()), (0, 1));
    assert_eq!(std::fs::read(&side).unwrap(), utf16, "untouched");
}

#[test]
fn a_change_while_writing_stays_queued() {
    let dir = tempfile::tempdir().unwrap();
    common::write_png(&dir.path().join("x.png"), 8, 8, 3);
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, dir.path(), "a");
    scan(&store, &src);
    let h = hash(&store, "x.png");
    store.set_rating(std::slice::from_ref(&h), 2).unwrap();
    assert_eq!(store.pending_xmp(10).unwrap(), vec![h.clone()]);
    let written = store.xmp_props(&h).unwrap();
    assert_eq!(store.xmp_dirty_count().unwrap(), 1, "still queued until written");
    store.set_rating(std::slice::from_ref(&h), 5).unwrap(); // while the file was being written
    store.finish_xmp(&h, &written).unwrap();
    assert_eq!(store.xmp_dirty_count().unwrap(), 1, "the newer rating still needs writing");
    store.finish_xmp(&h, &store.xmp_props(&h).unwrap()).unwrap();
    assert_eq!(store.xmp_dirty_count().unwrap(), 0);
}

/// A JPEG with its RAW behind it is one photo: its marks go to the RAW's sidecar too, where Lightroom reads them.
#[test]
fn a_raw_pair_gets_both_sidecars() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib");
    common::write_jpeg_with_exif(&lib.join("DSC_0001.JPG"), 8, 8, &[common::ascii(exif::Tag::Make, "Nikon")]);
    std::fs::write(lib.join("DSC_0001.NEF"), b"not really a raw").unwrap();
    let store = Store::open_in_memory().unwrap();
    let src = source(&store, &lib, "lib");
    scan(&store, &src);
    let h = hash(&store, "DSC_0001.JPG");
    store.set_rating(std::slice::from_ref(&h), 5).unwrap();
    write_sidecars(&store, &CancelToken::new()).unwrap();
    assert_eq!(read(&lib.join("DSC_0001.JPG")).rating, Some(5));
    assert_eq!(read(&lib.join("DSC_0001.NEF")).rating, Some(5), "the RAW's DSC_0001.xmp");
}
