//! Light and color: one curve per channel and a saturation matrix, the same math the app previews with.
mod common;
use opal_core::library::adjust::{apply, auto, curve, saturation};
use opal_core::library::{scan_source, CancelToken};
use opal_core::store::Store;
use opal_core::types::Stage;

#[test]
fn nothing_adjusted_changes_nothing() {
    for c in 0..3 {
        for v in 0..=255u8 {
            let out = curve(f32::from(v) / 255.0, c, [0.0; 4]);
            assert!((out * 255.0 - f32::from(v)).abs() < 0.01, "{v} → {}", out * 255.0);
        }
    }
    assert_eq!(saturation(0.0)[0], [1.0, 0.0, 0.0]);
}

/// The frontend's `lib/adjust.test.ts` checks the same numbers, so the preview is what gets saved.
#[test]
fn the_curve_matches_the_preview() {
    let a = [0.5, 0.3, 0.0, 0.4];
    let got: Vec<f32> = [(0.5, 0), (0.5, 1), (0.5, 2), (0.1, 0), (0.9, 2)].iter().map(|&(v, c)| (curve(v, c, a) * 10_000.0).round() / 10_000.0).collect();
    assert_eq!(got, [0.6784, 0.6584, 0.6377, 0.0778, 1.0]);
    let m = saturation(-1.0);
    assert!(m.iter().all(|row| (row[0] - 0.2126).abs() < 1e-6 && (row[1] - 0.7152).abs() < 1e-6), "no color: every channel is the luminance");
}

#[test]
fn light_brightens_and_no_color_is_grey() {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 4, image::Rgb([120, 60, 30])));
    let bright = apply(&img, [0.6, 0.0, 0.0, 0.0]).to_rgb8();
    assert!(bright.get_pixel(0, 0).0.iter().zip([120, 60, 30]).all(|(a, b)| *a > b));
    let grey = apply(&img, [0.0, 0.0, -1.0, 0.0]).to_rgb8();
    let p = grey.get_pixel(0, 0).0;
    assert!(p[0] == p[1] && p[1] == p[2], "{p:?}");
}

#[test]
fn adjusting_is_kept_per_photo_and_redoes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    common::write_png(&root.join("a.png"), 20, 10, 3);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let h = store.recent_images(1).unwrap()[0].file.content_hash.clone();
    store.mark_done(Stage::Ocr, &h, "x").unwrap();

    store.set_adjust(std::slice::from_ref(&h), [0.25, -0.5, 0.1, 0.0]).unwrap();
    let row = store.recent_images(1).unwrap().remove(0);
    assert_eq!(row.edit.adjust, [0.25, -0.5, 0.1, 0.0]);
    assert!(!row.edit.is_none());
    assert!(store.pending(Stage::Ocr, "x", 10).unwrap().is_empty(), "the words in a photo don't change with its light");

    let thumbs = dir.path().join("thumbs");
    let one = opal_core::library::ensure_edited(&thumbs, &h, &row.abs_path, row.edit, 64, true).unwrap();
    store.set_adjust(std::slice::from_ref(&h), [0.0; 4]).unwrap();
    let row = store.recent_images(1).unwrap().remove(0);
    assert!(row.edit.is_none(), "all back to zero is no edit");
    let mut edit = row.edit;
    edit.adjust = [0.5, 0.0, 0.0, 0.0];
    assert_ne!(opal_core::library::ensure_edited(&thumbs, &h, &row.abs_path, edit, 64, true).unwrap(), one, "a copy per adjustment");
}

/// A picture from `pixel(x, y)`, 64 × 64.
fn picture(pixel: impl Fn(u32, u32) -> [u8; 3]) -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 64, |x, y| image::Rgb(pixel(x, y))))
}

#[test]
fn auto_brightens_a_dark_picture_and_takes_out_a_blue_cast() {
    let [light, contrast, _, warmth] = auto(&picture(|x, y| { let v = ((x + y) / 2) as u8; [v, v, v.saturating_add(30)] }));
    assert!(light > 0.2, "dark: lighter, got {light}");
    assert!(contrast > 0.1, "flat: more contrast, got {contrast}");
    assert!(warmth > 0.05, "blue cast: warmer, got {warmth}");
}

#[test]
fn auto_leaves_a_well_exposed_neutral_picture_nearly_alone() {
    // Every tone from black to white, evenly. (Grey has no color to add to, so color is not asked about.)
    let [light, contrast, _, warmth] = auto(&picture(|x, y| { let v = ((y * 64 + x) / 16) as u8; [v, v, v] }));
    assert!([light, contrast, warmth].iter().all(|v| v.abs() <= 0.1), "{:?}", [light, contrast, warmth]);
    assert_eq!(auto(&picture(|_, _| [0, 0, 0])).map(|v| v.is_finite()), [true; 4], "black is no trouble");
}
