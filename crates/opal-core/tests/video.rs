//! Videos sit in the library beside photos: a poster frame stands in for them wherever pixels are needed.
//! Fixtures were made with ffmpeg: a 1 s 160x90 clip with a creation time and location, and the same clip as a
//! phone would store a portrait video (160x90 pixels with a 90° display rotation).
mod common;
use std::collections::HashMap;
use std::path::PathBuf;

use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::jobs::{Gate, Tier1};
use opal_core::library::{decode, is_video, meta, scan_source, CancelToken};
use opal_core::ocr::FakeOcr;
use opal_core::store::Store;
use opal_core::types::Stage;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn videos_are_recognized_by_extension() {
    assert!(is_video(&fixture("clip.mp4")) && is_video(&PathBuf::from("a.MOV")) && is_video(&PathBuf::from("a.m4v")));
    assert!(!is_video(&PathBuf::from("a.jpg")));
}

#[test]
fn video_metadata_gives_capture_time_place_and_duration() {
    let m = meta::read(&fixture("clip.mp4"));
    assert_eq!(m.taken_at, Some(1_654_078_830), "2022-06-01T10:20:30Z");
    let (lat, lon) = (m.facts.lat.unwrap(), m.facts.lon.unwrap());
    assert!((lat - 48.8584).abs() < 1e-3 && (lon - 2.2945).abs() < 1e-3, "{lat},{lon}");
    assert_eq!(m.facts.duration_ms, Some(1000));
}

/// A Windows machine without a video thumbnail handler (CI's Windows Server image) cannot draw frames: skip there.
fn skip_without_poster<T, E: std::fmt::Display + std::fmt::Debug>(r: Result<T, E>) -> Option<T> {
    match r {
        Err(e) if cfg!(windows) && e.to_string().contains("cannot show a frame") => {
            eprintln!("skipped: {e}");
            None
        }
        r => Some(r.unwrap()),
    }
}

#[test]
fn a_poster_frame_stands_in_for_the_pixels() {
    let Some(img) = skip_without_poster(decode::open_max(&fixture("clip.mp4"), 64)) else { return };
    assert_eq!((img.width(), img.height()), (64, 36));
    let rgb = img.to_rgb8();
    assert!(rgb.pixels().any(|p| p.0.iter().any(|&c| c > 60)), "poster frame is not blank");
}

#[test]
fn portrait_videos_are_upright() {
    assert_eq!(decode::dimensions(&fixture("portrait.mov")).unwrap(), (90, 160));
    let Some(img) = skip_without_poster(decode::open_max(&fixture("portrait.mov"), 80)) else { return };
    assert_eq!((img.width(), img.height()), (45, 80));
}

#[test]
fn videos_are_scanned_and_indexed_without_reading_text() {
    if skip_without_poster(decode::open_max(&fixture("clip.mp4"), 8)).is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    std::fs::create_dir_all(&root).unwrap();
    let clip = root.join("clip.mp4");
    std::fs::copy(fixture("clip.mp4"), &clip).unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    let report = scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    assert_eq!((report.added, report.failed), (1, 0));
    let row = store.recent_images(1).unwrap().remove(0);
    assert_eq!((row.file.width, row.file.height), (Some(160), Some(90)));
    assert_eq!(row.duration_ms, Some(1000));
    assert!(row.thumb.is_some());

    // Text recognition is for still images: it must not be asked (this fake would fail) and must not block.
    let ocr = FakeOcr(HashMap::from([(clip, None)]));
    let (text, image) = (FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    Tier1 { store: &store, ocr: &ocr, text: &text, image: &image, faces: None, gate: &|| Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap();
    assert!(store.failures().unwrap().is_empty(), "{:?}", store.failures().unwrap());
    for (stage, model) in [(Stage::Ocr, "fake"), (Stage::TextEmbed, "fake-text"), (Stage::ImageEmbed, "fake-image")] {
        assert!(store.pending(stage, model, 10).unwrap().is_empty(), "{stage:?} still pending");
    }
}

#[test]
fn a_live_photo_is_one_item_with_its_motion_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    std::fs::create_dir_all(root.join("trip")).unwrap();
    common::write_jpeg_with_exif(&root.join("trip/IMG_0001.JPG"), 8, 8, &[common::ascii(exif::Tag::Make, "Apple")]);
    std::fs::copy(fixture("clip.mp4"), root.join("trip/IMG_0001.MOV")).unwrap();
    std::fs::copy(fixture("clip.mp4"), root.join("trip/IMG_0002.MOV")).unwrap(); // an ordinary video
    std::fs::copy(fixture("portrait.mov"), root.join("IMG_0001.MOV")).unwrap(); // same name, other folder
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let mut shown: Vec<(String, Option<PathBuf>)> = store.recent_images(10).unwrap().into_iter().map(|r| (r.file.rel_path, r.live)).collect();
    shown.sort();
    assert_eq!(
        shown,
        [("IMG_0001.MOV".into(), None), ("trip/IMG_0001.JPG".into(), Some(root.join("trip/IMG_0001.MOV"))), ("trip/IMG_0002.MOV".into(), None)]
    );
    assert_eq!(store.stats("txt", "img").unwrap().images, 3, "the motion half is not counted");
}
