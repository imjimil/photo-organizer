// Most cases need `sips` to make HEIC fixtures, so they and their helpers are macOS-only.
#![cfg_attr(not(target_os = "macos"), allow(unused_imports, dead_code))]

mod common;
use std::path::Path;

use common::write_png;
use opal_core::library::decode;

fn mean(img: &image::DynamicImage) -> [f64; 3] {
    let rgb = img.to_rgb8();
    let n = (rgb.width() * rgb.height()) as f64;
    let mut m = [0.0; 3];
    for p in rgb.pixels() {
        for c in 0..3 {
            m[c] += p[c] as f64 / n;
        }
    }
    m
}

#[cfg(target_os = "macos")]
fn sips(src: &Path, format: &str, out: &Path) {
    let ok = std::process::Command::new("sips").args(["-s", "format", format]).arg(src).arg("--out").arg(out).output().unwrap();
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
}

#[test]
#[cfg(target_os = "macos")]
fn heic_opens_like_its_png() {
    let dir = tempfile::tempdir().unwrap();
    let (png, heic) = (dir.path().join("a.png"), dir.path().join("a.heic"));
    write_png(&png, 120, 80, 200);
    sips(&png, "heic", &heic);
    let (a, b) = (decode::open(&png).unwrap(), decode::open(&heic).unwrap());
    assert_eq!((b.width(), b.height()), (120, 80));
    assert_eq!(decode::dimensions(&heic).unwrap(), (120, 80));
    for (x, y) in mean(&a).iter().zip(mean(&b)) {
        assert!((x - y).abs() < 8.0, "{:?} vs {:?}", mean(&a), mean(&b));
    }
}

#[test]
fn tiff_opens() {
    let dir = tempfile::tempdir().unwrap();
    let tif = dir.path().join("a.tiff");
    image::RgbImage::from_pixel(30, 20, image::Rgb([10, 200, 30])).save(&tif).unwrap();
    let img = decode::open(&tif).unwrap();
    assert_eq!((img.width(), img.height()), (30, 20));
}

#[test]
#[cfg(target_os = "macos")]
fn scan_indexes_heic() {
    use opal_core::library::{scan_source, thumbnail_path, CancelToken};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    let png = dir.path().join("src.png");
    write_png(&png, 64, 64, 9);
    std::fs::create_dir_all(&root).unwrap();
    sips(&png, "heic", &root.join("photo.heic"));
    let (store, _) = common::store_with_source(&root);
    let src = store.list_sources().unwrap().remove(0);
    let thumbs = dir.path().join("thumbs");
    let report = scan_source(&store, &src, &thumbs, &CancelToken::new()).unwrap();
    assert_eq!((report.added, report.failed), (1, 0));
    let h = &store.recent_images(10).unwrap()[0].file.content_hash;
    assert!(thumbnail_path(&thumbs, h).exists());
}
