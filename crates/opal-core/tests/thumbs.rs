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
    let tiny = img(100, 100, |x, _| if (40..60).contains(&x) { [200, 10, 10] } else { [0, 0, 0] });
    assert_eq!(trim_borders(&tiny).dimensions(), (100, 100));
}
