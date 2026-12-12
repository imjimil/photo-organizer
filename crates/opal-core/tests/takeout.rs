//! Google Takeout: sidecar names, the values they carry, and album folders.
mod common;

use std::path::Path;

use common::{ascii, write_jpeg_with_exif, write_png};
use exif::Tag;
use opal_core::library::takeout::{albums, read, sidecar};
use opal_core::library::{scan_source, CancelToken};
use opal_core::store::Store;

fn touch(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A Takeout JSON: taken 2019-01-01 00:00 UTC, in Paris, a favorite, with a description.
const JSON: &str = r#"{"title":"x.jpg","description":"Our first day","photoTakenTime":{"timestamp":"1546300800","formatted":"Jan 1, 2019"},
  "geoData":{"latitude":48.8566,"longitude":2.3522,"altitude":35.0},"favorited":true}"#;

#[test]
fn finds_every_sidecar_name_google_uses() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let cases = [
        ("a.jpg", "a.jpg.json"),
        ("b.jpg", "b.jpg.supplemental-metadata.json"),
        ("c.jpg", "c.jpg.suppl.json"),
        ("image(1).jpg", "image.jpg(1).json"),
        ("d(2).jpg", "d.jpg.supplemental-metadata(2).json"),
        ("e-edited.jpg", "e.jpg.json"),
        // A long name, cut short by Google's 51-character limit.
        ("PXL_20230615_183045123.NIGHT.ORIGINAL_DONOTEDIT.jpg", "PXL_20230615_183045123.NIGHT.ORIGINAL_DONOTEDI.json"),
    ];
    for (photo, json) in cases {
        touch(&r.join(photo), "");
        touch(&r.join(json), JSON);
    }
    touch(&r.join("image.jpg"), "");
    for (photo, json) in cases {
        assert_eq!(sidecar(&r.join(photo)).as_deref(), Some(r.join(json).as_path()), "{photo}");
    }
    // image.jpg's own sidecar is not image(1)'s.
    assert_eq!(sidecar(&r.join("image.jpg")), None);
    assert_eq!(sidecar(&r.join("missing.jpg")), None);
}

#[test]
fn reads_the_values_and_ignores_the_null_island() {
    let m = read(JSON).unwrap();
    assert_eq!(m.taken_at, Some(1_546_300_800));
    assert_eq!(m.geo, Some((48.8566, 2.3522)));
    assert!(m.favorited);
    assert_eq!(m.description.as_deref(), Some("Our first day"));
    let none = read(r#"{"photoTakenTime":{"timestamp":"0"},"geoData":{"latitude":0.0,"longitude":0.0},"description":"  "}"#).unwrap();
    assert_eq!((none.taken_at, none.geo, none.favorited, none.description), (None, None, false, None));
    assert!(read("not json").is_none());
}

#[test]
fn takeout_fills_only_what_the_file_does_not_say() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("Takeout/Google Photos/Photos from 2019");
    // No EXIF: everything comes from Takeout.
    write_png(&root.join("bare.png"), 16, 16, 1);
    touch(&root.join("bare.png.json"), JSON);
    // EXIF date and GPS: those stay; Takeout adds the favorite and note.
    write_jpeg_with_exif(&root.join("shot.jpg"), 16, 16, &[ascii(Tag::DateTimeOriginal, "2020:05:06 07:08:09")]);
    touch(&root.join("shot.jpg.json"), JSON);
    let store = Store::open_in_memory().unwrap();
    store.add_source("t", &d.path().join("Takeout")).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &d.path().join("thumbs"), &CancelToken::new()).unwrap();
    let rows = store.recent_images(10).unwrap();
    let row = |n: &str| rows.iter().find(|r| r.file.rel_path.ends_with(n)).unwrap();

    let bare = row("bare.png");
    assert_eq!(bare.taken_at, Some(1_546_300_800));
    let f = store.facts(&bare.file.content_hash).unwrap().unwrap();
    assert_eq!((f.lat, f.lon), (Some(48.8566), Some(2.3522)));
    assert!(store.is_favorite(&bare.file.content_hash).unwrap());
    assert_eq!(store.note(&bare.file.content_hash).unwrap().as_deref(), Some("Our first day"));

    let shot = row("shot.jpg");
    assert_ne!(shot.taken_at, Some(1_546_300_800), "the camera's own date wins");
    assert!(store.is_favorite(&shot.file.content_hash).unwrap());

    // Unfavorited in Opal, it stays so through a rescan.
    store.set_favorite(std::slice::from_ref(&bare.file.content_hash), false).unwrap();
    scan_source(&store, &src, &d.path().join("thumbs"), &CancelToken::new()).unwrap();
    assert!(!store.is_favorite(&bare.file.content_hash).unwrap());
}

#[test]
fn album_folders_are_the_ones_with_metadata_json() {
    let d = tempfile::tempdir().unwrap();
    let gp = d.path().join("Takeout/Google Photos");
    write_png(&gp.join("Photos from 2019/a.png"), 8, 8, 1);
    write_png(&gp.join("Paris trip/a.png"), 8, 8, 1);
    write_png(&gp.join("Paris trip/b.png"), 8, 8, 2);
    touch(&gp.join("Paris trip/b.png.json"), JSON);
    touch(&gp.join("Paris trip/metadata.json"), r#"{"title":"Paris trip","description":""}"#);
    write_png(&gp.join("Untitled(3)/c.png"), 8, 8, 3);
    touch(&gp.join("Untitled(3)/metadata.json"), r#"{"title":""}"#);
    let found = albums(d.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "Paris trip");
    let mut names: Vec<_> = found[0].1.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["a.png", "b.png"]);
}
