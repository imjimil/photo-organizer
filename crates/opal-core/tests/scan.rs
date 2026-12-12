mod common;
use common::write_png;
use opal_core::error::Error;
use opal_core::library::{scan_source, CancelToken};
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
    let root = dir.path().join("lib");
    write_png(&root.join("big.png"), 3000, 1500, 7);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    let thumbs = dir.path().join("thumbs");
    scan_source(&store, &src, &thumbs, &CancelToken::new()).unwrap();
    let h = opal_core::types::ContentHash::from_file(&root.join("big.png")).unwrap();
    let t = opal_core::library::thumbnail_path(&thumbs, &h);
    let edge = opal_core::library::THUMB_EDGE;
    assert_eq!(image::image_dimensions(&t).unwrap(), (edge, edge / 2));
    let modified = std::fs::metadata(&t).unwrap().modified().unwrap();
    scan_source(&store, &src, &thumbs, &CancelToken::new()).unwrap();
    assert_eq!(std::fs::metadata(&t).unwrap().modified().unwrap(), modified, "made once");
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
    // More than one scan batch (256): a copy in a later batch reuses the thumbnail an earlier batch wrote.
    for i in 0..300 {
        write_png(&src.path.join(format!("d{i}/same.png")), 64, 64, 200);
    }
    let r = scan(&store, &src);
    assert_eq!(r.added + r.moved_or_copied, 303);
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
    let row = store.page_sorted(&opal_core::store::View::All, opal_core::store::Sort::Newest, 0, 1).unwrap().remove(0);
    let path = opal_core::library::thumbnail_path(&thumbs, &row.file.content_hash);
    assert!(store.thumb_size(&row.file.content_hash).unwrap().is_some());
    std::fs::remove_file(&path).unwrap();
    scan(&store, &src);
    assert!(path.exists());
}

fn exif_lib() -> (tempfile::TempDir, Store, Source) {
    use common::{ascii, short, write_jpeg_with_exif};
    use exif::Tag;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    write_jpeg_with_exif(
        &root.join("old.jpg"),
        40,
        20,
        &[ascii(Tag::Model, "X100V"), ascii(Tag::DateTimeOriginal, "2011:02:03 04:05:06"), ascii(Tag::OffsetTimeOriginal, "+00:00"), short(Tag::Orientation, 6)],
    );
    write_png(&root.join("Screenshot 2015-06-07 at 08.09.10.png"), 8, 8, 1);
    write_png(&root.join("plain.png"), 8, 8, 2);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    (dir, store, src)
}

#[test]
fn timeline_orders_by_capture_time_then_modified_time() {
    use opal_core::store::{Sort, View};
    let (_d, store, src) = exif_lib();
    scan(&store, &src);
    let rows = store.page_sorted(&View::All, Sort::Newest, 0, 10).unwrap();
    let names: Vec<&str> = rows.iter().map(|r| r.file.rel_path.as_str()).collect();
    assert_eq!(names, ["plain.png", "Screenshot 2015-06-07 at 08.09.10.png", "old.jpg"], "plain.png has only today's modified time");
    assert_eq!(rows[2].taken_at, Some(1_296_705_906));
    assert_eq!(rows[0].taken_at, None);
    let facts = store.facts(&rows[2].file.content_hash).unwrap().unwrap();
    assert_eq!((facts.model.as_deref(), facts.orientation), (Some("X100V"), 6));
}

#[test]
fn rotated_photos_get_upright_sizes_and_thumbnails() {
    let (_d, store, src) = exif_lib();
    scan(&store, &src);
    let row = store.page_sorted(&opal_core::store::View::All, opal_core::store::Sort::Oldest, 0, 1).unwrap().remove(0);
    assert_eq!(row.file.rel_path, "old.jpg");
    assert_eq!((row.file.width, row.file.height), (Some(20), Some(40)));
    let (tw, th) = row.thumb.unwrap();
    assert!(th > tw, "thumbnail {tw}x{th} is not portrait");
}

#[test]
fn rows_from_older_versions_are_probed_once_and_rotated_ones_reanalyzed() {
    use opal_core::store::ImageFile;
    use opal_core::types::ContentHash;
    let (_d, store, src) = exif_lib();
    // An older Opal indexed old.jpg (no metadata, sideways vectors) and the file has not changed since.
    let p = src.path.join("old.jpg");
    let meta = std::fs::metadata(&p).unwrap();
    let mtime = meta.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let h = ContentHash::from_file(&p).unwrap();
    store
        .upsert_image(&ImageFile { source_id: src.id.clone(), rel_path: "old.jpg".into(), content_hash: h.clone(), size: meta.len(), mtime, width: Some(40), height: Some(20) })
        .unwrap();
    store.mark_done(Stage::ImageEmbed, &h, "siglip").unwrap();
    store.mark_done(Stage::Ocr, &h, "vision").unwrap();

    let r = scan(&store, &src);
    assert_eq!(r.unchanged, 1);
    let row = store.images_for_hash(&h).unwrap().remove(0);
    assert_eq!(row.taken_at, Some(1_296_705_906));
    assert_eq!((row.file.width, row.file.height), (Some(20), Some(40)), "upright size replaces the sideways one");
    let pending = |stage| store.pending(stage, if stage == Stage::Ocr { "vision" } else { "siglip" }, 10).unwrap().iter().any(|w| w.content_hash == h);
    assert!(pending(Stage::ImageEmbed), "sideways image vector is redone");
    assert!(!pending(Stage::Ocr), "text reading already handled orientation");

    store.mark_done(Stage::ImageEmbed, &h, "siglip").unwrap();
    scan(&store, &src);
    assert!(!pending(Stage::ImageEmbed), "probed once, not on every scan");
}

#[test]
fn timeline_months_count_each_month_newest_first() {
    use opal_core::store::View;
    let (_d, store, src) = exif_lib();
    scan(&store, &src);
    let months = store.months(&View::All).unwrap();
    assert_eq!(months.len(), 3, "{months:?}");
    assert_eq!(months[1], ("2015-06".to_string(), 1));
    assert_eq!(months[2], ("2011-02".to_string(), 1));
    assert_eq!(months.iter().map(|m| m.1).sum::<usize>(), store.stats("txt", "img").unwrap().images);
    assert_eq!(store.months(&View::Folder(src.id.clone())).unwrap(), months);
}

const XMP_ATTR: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description xmp:Rating="4" xmlns:xmp="http://ns.adobe.com/xap/1.0/"/></rdf:RDF></x:xmpmeta>"#;

#[test]
fn lightroom_ratings_come_in_from_sidecars_and_embedded_xmp() {
    use opal_core::store::Flag;
    let (dir, store, src) = setup();
    // Sidecar named like Lightroom (photo.xmp) and like darktable (photo.png.xmp).
    std::fs::write(src.path.join("q0.xmp"), XMP_ATTR).unwrap();
    std::fs::write(src.path.join("q1.png.xmp"), XMP_ATTR.replace(r#"xmp:Rating="4""#, r#"xmp:Rating="-1""#)).unwrap();
    // Embedded: a JPEG with an XMP APP1 segment right after its start marker.
    let jpg = dir.path().join("plain.jpg");
    common::write_jpeg_with_exif(&jpg, 8, 8, &[common::ascii(exif::Tag::Make, "X")]);
    let bytes = std::fs::read(&jpg).unwrap();
    let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    payload.extend_from_slice(b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF><rdf:Description><xmp:Rating>2</xmp:Rating></rdf:Description></rdf:RDF></x:xmpmeta>");
    let mut out = bytes[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&bytes[2..]);
    std::fs::write(src.path.join("q9.jpg"), out).unwrap();
    scan(&store, &src);

    let marks = |name: &str| {
        let r = store.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == name).unwrap();
        (r.rating, r.flag)
    };
    assert_eq!(marks("q0.png"), (4, Flag::None));
    assert_eq!(marks("q1.png"), (0, Flag::Reject), "Lightroom writes rejects as rating -1");
    assert_eq!(marks("q9.jpg"), (2, Flag::None));
    assert_eq!(marks("q2.png"), (0, Flag::None));

    // What the user sets in Opal wins over the file on later scans.
    let h = store.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == "q0.png").unwrap().file.content_hash;
    store.set_rating(&[h], 1).unwrap();
    std::fs::write(src.path.join("q0.png"), std::fs::read(src.path.join("q0.png")).unwrap()).unwrap();
    filetime_bump(&src.path.join("q0.png"));
    scan(&store, &src);
    assert_eq!(marks("q0.png").0, 1);
}

/// Moves a file's modified time forward so the next scan reads it again.
fn filetime_bump(path: &std::path::Path) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
}

#[test]
fn keywords_come_in_from_xmp_unless_the_photo_has_tags() {
    let (_d, store, src) = setup();
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description><dc:subject><rdf:Bag><rdf:li>Beach</rdf:li><rdf:li>Summer &amp; sun</rdf:li></rdf:Bag></dc:subject></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    std::fs::write(src.path.join("q0.xmp"), xmp).unwrap();
    scan(&store, &src);
    let h = store.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == "q0.png").unwrap().file.content_hash;
    assert_eq!(store.tags_for(&h).unwrap(), ["Beach", "Summer & sun"]);
    // Tags edited in Opal are not overwritten when the file is read again.
    store.remove_tag(std::slice::from_ref(&h), "Beach").unwrap();
    filetime_bump(&src.path.join("q0.png"));
    scan(&store, &src);
    assert_eq!(store.tags_for(&h).unwrap(), ["Summer & sun"]);
}

#[cfg(unix)]
#[test]
fn an_unreadable_folder_hides_none_of_its_photos() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, store, src) = setup();
    write_png(&src.path.join("trip/t.png"), 8, 8, 9);
    scan(&store, &src);
    let trip = src.path.join("trip");
    std::fs::set_permissions(&trip, std::fs::Permissions::from_mode(0o000)).unwrap();
    let r = scan(&store, &src);
    std::fs::set_permissions(&trip, std::fs::Permissions::from_mode(0o755)).unwrap(); // let the temp dir be removed
    assert_eq!(r.missing, 0);
    assert_eq!(r.errors.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["trip"]);
    assert_eq!(store.stats("txt", "img").unwrap().images, 4);
}

/// A file that lives only in OneDrive or iCloud Drive is never read (that would download it), and a known photo
/// that the provider moved off the disk is still in the library, not "missing".
#[cfg(windows)]
#[test]
fn cloud_only_files_are_counted_not_downloaded_or_lost() {
    let (_d, store, src) = setup();
    assert_eq!(scan(&store, &src).added, 3);
    let offline = |p: &std::path::Path| assert!(std::process::Command::new("attrib").arg("+O").arg(p).status().unwrap().success());
    offline(&src.path.join("q0.png")); // a known photo, freed up by the provider
    write_png(&src.path.join("new.png"), 8, 8, 9);
    offline(&src.path.join("new.png")); // a new photo that is only in the cloud
    let r = scan(&store, &src);
    assert_eq!((r.added, r.missing, r.cloud_only), (0, 0, 1), "{r:?}");
    assert_eq!(store.recent_images(10).unwrap().len(), 3);
    assert_eq!(store.list_sources().unwrap()[0].cloud_only, 1, "Settings can say so");
}

#[test]
fn a_normal_file_is_not_cloud_only() {
    let (_d, _store, src) = setup();
    let meta = std::fs::metadata(src.path.join("q0.png")).unwrap();
    assert!(!opal_core::library::cloud_only(&meta));
}

#[test]
fn suggested_folders_are_the_ones_that_exist_and_arent_added() {
    use opal_core::library::suggested_folders;
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    for d in ["Pictures", "Library/Mobile Documents/com~apple~CloudDocs", "Library/CloudStorage/Dropbox", "Library/CloudStorage/GoogleDrive-someone@example.com/My Drive", "Library/CloudStorage/OneDrive-Personal"] {
        std::fs::create_dir_all(h.join(d)).unwrap();
    }
    let added = [h.join("Library/CloudStorage/Dropbox")];
    let got: Vec<(String, std::path::PathBuf)> = suggested_folders(h, None, &added).into_iter().map(|f| (f.name, f.path)).collect();
    if cfg!(target_os = "macos") {
        assert_eq!(
            got,
            [
                ("Pictures".to_string(), h.join("Pictures")),
                ("iCloud Drive".to_string(), h.join("Library/Mobile Documents/com~apple~CloudDocs")),
                ("Google Drive".to_string(), h.join("Library/CloudStorage/GoogleDrive-someone@example.com/My Drive")),
                ("OneDrive".to_string(), h.join("Library/CloudStorage/OneDrive-Personal")),
            ]
        );
    }
    // A folder inside one already added is covered by it.
    assert!(suggested_folders(h, None, &[h.to_path_buf()]).is_empty());
}

#[cfg(windows)]
#[test]
fn suggested_folders_on_windows_read_onedrive_from_its_variable() {
    use opal_core::library::suggested_folders;
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    for d in ["Pictures", "Dropbox", "OneDrive - Contoso"] {
        std::fs::create_dir_all(h.join(d)).unwrap();
    }
    let names: Vec<String> = suggested_folders(h, Some(&h.join("OneDrive - Contoso")), &[]).into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["Pictures", "OneDrive", "Dropbox"]);
}
