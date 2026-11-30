use std::path::PathBuf;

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
