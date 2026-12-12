//! The text reader: Vision on the Mac, Windows OCR, ocrs on Linux. ocrs needs its models: set OPAL_OCR_MODELS to a
//! folder laid out as the app downloads them (`ocrs/text-detection.onnx`, ...); without it the Linux tests skip. On the
//! Mac, `OPAL_OCR=ocrs cargo test -p opal-core --features ocrs --test ocr` runs these against ocrs.
use std::path::PathBuf;

mod common;
use opal_core::ocr::{native_ocr, Ocr};

fn engine() -> Option<Box<dyn Ocr>> {
    let dir = std::env::var_os("OPAL_OCR_MODELS").map(PathBuf::from).unwrap_or_default();
    match native_ocr(&dir) {
        Ok(o) => Some(o),
        Err(e) if std::env::var_os("OPAL_OCR_MODELS").is_none() && !cfg!(any(target_os = "macos", windows)) => {
            eprintln!("skipped, no OPAL_OCR_MODELS: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

macro_rules! ocr {
    () => {
        match engine() {
            Some(o) => o,
            None => return,
        }
    };
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn normalized(ocr: &dyn Ocr, name: &str) -> String {
    let text = ocr.recognize(&fixture(name)).unwrap().text;
    text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn native_ocr_reads_rendered_text() {
    let o = ocr!();
    assert!(normalized(o.as_ref(), "keep_going.png").contains("keep going"), "{}", normalized(o.as_ref(), "keep_going.png"));
    assert!(normalized(o.as_ref(), "sun_will_rise.png").contains("the sun will rise"), "{}", normalized(o.as_ref(), "sun_will_rise.png"));
}

#[test]
fn native_ocr_blank_image_is_empty_not_error() {
    assert!(normalized(ocr!().as_ref(), "blank.png").is_empty());
}

#[test]
fn native_ocr_huge_image_is_downscaled() {
    ocr!().recognize(&fixture("wide.png")).unwrap();
}

#[test]
fn native_ocr_missing_file_is_error() {
    assert!(ocr!().recognize(&fixture("nope.png")).is_err());
}

#[test]
fn native_ocr_reads_a_photo_stored_sideways() {
    // Phones store portrait shots sideways with EXIF orientation 6 ("turn 90° clockwise to view").
    let upright = image::open(fixture("keep_going.png")).unwrap().to_rgb8();
    let stored = image::imageops::rotate270(&upright);
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sideways.jpg");
    common::write_image_with_exif(&p, &stored, &[common::short(exif::Tag::Orientation, 6)]);
    let text = ocr!().recognize(&p).unwrap().text.to_lowercase();
    assert!(text.split_whitespace().collect::<Vec<_>>().join(" ").contains("keep going"), "read {text:?}");
}

/// "KEEP GOING" in the top quarter of a tall white page.
fn text_on_top() -> image::RgbImage {
    let words = image::open(fixture("keep_going.png")).unwrap().to_rgb8();
    let mut page = image::RgbImage::from_pixel(words.width(), words.height() * 4, image::Rgb([255, 255, 255]));
    image::imageops::overlay(&mut page, &words, 0, 0);
    page
}

fn assert_on_top(lines: &[opal_core::ocr::TextLine]) {
    let line = lines.iter().find(|l| l.text.to_lowercase().replace(' ', "").contains("keepgoing")).unwrap_or_else(|| panic!("no line in {lines:?}"));
    assert!(line.y >= 0.0 && line.y + line.h <= 0.3, "line should sit in the top quarter: {line:?}");
    assert!(line.h > 0.03 && line.w > 0.3 && line.x >= 0.0 && line.x + line.w <= 1.0, "{line:?}");
}

#[test]
fn native_ocr_places_lines_on_the_upright_image() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("page.png");
    text_on_top().save(&p).unwrap();
    assert_on_top(&ocr!().recognize(&p).unwrap().lines);

    // Stored sideways (EXIF orientation 6): boxes are still in the upright picture the viewer shows.
    let p = dir.path().join("page-sideways.jpg");
    common::write_image_with_exif(&p, &image::imageops::rotate270(&text_on_top()), &[common::short(exif::Tag::Orientation, 6)]);
    assert_on_top(&ocr!().recognize(&p).unwrap().lines);
}
