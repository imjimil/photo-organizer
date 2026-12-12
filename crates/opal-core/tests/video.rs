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

/// A Windows machine without a video thumbnail handler (CI's Windows Server image) cannot draw frames, and Linux
/// has no video decoder yet: skip there.
fn skip_without_poster<T, E: std::fmt::Display + std::fmt::Debug>(r: Result<T, E>) -> Option<T> {
    match r {
        Err(e) if (cfg!(windows) && e.to_string().contains("cannot show a frame")) || e.to_string().contains("not supported on this platform") => {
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
    let Some(size) = skip_without_poster(decode::dimensions(&fixture("portrait.mov"))) else { return };
    assert_eq!(size, (90, 160));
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

    // Words are read from frames, never from the video file itself (this fake would fail on it).
    let ocr = FakeOcr(HashMap::from([(clip, None)]));
    let (text, image) = (FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    Tier1 { store: &store, ocr: &ocr, text: &text, image: &image, faces: None, gate: &|| Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap();
    assert!(store.failures().unwrap().is_empty(), "{:?}", store.failures().unwrap());
    for (stage, model) in [(Stage::Ocr, "fake"), (Stage::TextEmbed, "fake-text"), (Stage::ImageEmbed, "fake-image")] {
        assert!(store.pending(stage, model, 10).unwrap().is_empty(), "{stage:?} still pending");
    }
    // On the Mac, its moments are looked at too, so it can be found by any of them.
    #[cfg(target_os = "macos")]
    assert!(!store.frame_matches("fake-image", &[1.0; 8], 5).unwrap().is_empty(), "frames stored");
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

#[cfg(target_os = "macos")]
#[test]
fn frames_are_spread_through_the_clip() {
    let clip = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip.mp4"));
    let frames = opal_core::library::decode::video_frames(clip, 8, Some(256)).unwrap();
    assert!(frames.len() >= 2 && frames.len() <= 8, "{} frames", frames.len());
    let times: Vec<f64> = frames.iter().map(|f| f.0).collect();
    assert!(times.windows(2).all(|w| w[0] < w[1]), "in order: {times:?}");
    assert!(frames.iter().all(|(_, img)| img.width().max(img.height()) <= 256));
}

#[test]
fn a_video_is_found_by_its_best_frame() {
    let (store, src) = common::store_with_source(std::path::Path::new("/lib"));
    let clip = common::seed(&store, &src, "clip.mov", b"clip");
    let other = common::seed(&store, &src, "other.mov", b"other");
    let unit = |i: usize| (0..4).map(|d| if d == i { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
    store.put_frames("m", &clip, &[(0.5, unit(0)), (2.5, unit(1))]).unwrap();
    store.put_frames("m", &other, &[(1.0, unit(2))]).unwrap();
    let found = store.frame_matches("m", &unit(1), 10).unwrap();
    assert_eq!(found[0].0, clip, "the clip, by its frame at 2.5 s");
    assert_eq!(found[0].1, 2.5);
    assert_eq!(found.iter().filter(|f| f.0 == clip).count(), 1, "one entry per video: its best moment");
    // Read again: the new frames replace the old.
    store.put_frames("m", &clip, &[(1.0, unit(3))]).unwrap();
    assert!(store.frame_matches("m", &unit(1), 10).unwrap().iter().all(|f| f.0 != clip || f.2 < 0.5));
}
