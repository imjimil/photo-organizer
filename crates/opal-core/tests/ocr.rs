use std::path::PathBuf;

mod common;
use opal_core::ocr::native_ocr;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn normalized(name: &str) -> String {
    let text = native_ocr().unwrap().recognize(&fixture(name)).unwrap().text;
    text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn native_ocr_reads_rendered_text() {
    assert!(normalized("keep_going.png").contains("keep going"));
    assert!(normalized("sun_will_rise.png").contains("the sun will rise"));
}

#[test]
fn native_ocr_blank_image_is_empty_not_error() {
    assert!(normalized("blank.png").is_empty());
}

#[test]
fn native_ocr_huge_image_is_downscaled() {
    native_ocr().unwrap().recognize(&fixture("wide.png")).unwrap();
}

#[test]
fn native_ocr_missing_file_is_error() {
    assert!(native_ocr().unwrap().recognize(&fixture("nope.png")).is_err());
}

#[test]
fn native_ocr_reads_a_photo_stored_sideways() {
    // Phones store portrait shots sideways with EXIF orientation 6 ("turn 90° clockwise to view").
    let upright = image::open(fixture("keep_going.png")).unwrap().to_rgb8();
    let stored = image::imageops::rotate270(&upright);
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sideways.jpg");
    common::write_image_with_exif(&p, &stored, &[common::short(exif::Tag::Orientation, 6)]);
    let text = native_ocr().unwrap().recognize(&p).unwrap().text.to_lowercase();
    assert!(text.split_whitespace().collect::<Vec<_>>().join(" ").contains("keep going"), "read {text:?}");
}
