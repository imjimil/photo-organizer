use image::{DynamicImage, GenericImageView, Rgb, RgbImage};
use opal_core::library::trim_borders;

fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| Rgb(f(x, y))))
}

#[test]
fn trim_removes_black_side_bars() {
    // Text-like noise in the white center so it is not "flat".
    let i = img(300, 200, |x, y| if !(60..240).contains(&x) { [0, 0, 0] } else if (x * 7 + y * 3) % 11 == 0 { [20, 20, 20] } else { [250, 250, 250] });
    let t = trim_borders(&i);
    assert_eq!((t.width(), t.height()), (180, 200));
}

#[test]
fn trim_removes_white_top_and_bottom() {
    let i = img(200, 300, |x, y| if !(50..250).contains(&y) { [255, 255, 255] } else { [(x % 200) as u8, 90, (y % 200) as u8] });
    let t = trim_borders(&i);
    assert_eq!((t.width(), t.height()), (200, 200));
}

#[test]
fn trim_keeps_flat_or_mostly_flat_images() {
    let black = img(100, 100, |_, _| [0, 0, 0]);
    assert_eq!(trim_borders(&black).dimensions(), (100, 100));
    // A narrow strip of content is not cropped to a sliver.
    let tiny = img(100, 100, |x, _| if (40..60).contains(&x) { [200, 10, 10] } else { [0, 0, 0] });
    let t = trim_borders(&tiny);
    assert!(t.height() as f32 / t.width() as f32 <= 2.41, "{:?}", t.dimensions());
}

#[test]
fn trim_never_makes_extreme_strips() {
    // A thin text band in a tall white page: trimming fully would give ~6:1; it must stay ≤ 2.4:1.
    let i = img(600, 600, |x, y| if (270..330).contains(&y) && (x * 5 + y) % 3 == 0 { [0, 0, 0] } else { [255, 255, 255] });
    let t = trim_borders(&i);
    let ratio = t.width() as f32 / t.height() as f32;
    assert!(ratio <= 2.41, "ratio {ratio}");
    assert!(t.height() < 600, "still trims some white");
}

#[test]
fn forgetting_content_removes_its_plain_and_edited_copies_only() {
    let dir = tempfile::tempdir().unwrap();
    let (gone, kept) = (opal_core::types::ContentHash::from_bytes(b"a"), opal_core::types::ContentHash::from_bytes(b"b"));
    let plain = opal_core::library::thumbnail_path(dir.path(), &gone);
    let edited = plain.with_file_name(format!("{}-e0123456789abcdef.jpg", gone.0));
    let other = opal_core::library::thumbnail_path(dir.path(), &kept);
    for p in [&plain, &edited, &other] {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"jpeg").unwrap();
    }
    opal_core::library::forget_copies(dir.path(), std::slice::from_ref(&gone));
    assert!(!plain.exists() && !edited.exists());
    assert!(other.exists());
}
