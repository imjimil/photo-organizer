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

#[test]
fn open_max_scales_down_upright() {
    use common::{short, write_jpeg_with_exif};
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("portrait.jpg");
    write_jpeg_with_exif(&p, 400, 200, &[short(exif::Tag::Orientation, 6)]);
    let img = decode::open_max(&p, 100).unwrap();
    assert_eq!((img.width(), img.height()), (50, 100));
    let small = dir.path().join("small.png");
    write_png(&small, 30, 20, 1);
    let img = decode::open_max(&small, 100).unwrap();
    assert_eq!((img.width(), img.height()), (30, 20), "never scales up");
}

#[test]
#[cfg(target_os = "macos")]
fn heic_decodes_at_a_bounded_size_and_reads_its_size_without_decoding() {
    let dir = tempfile::tempdir().unwrap();
    let (png, heic) = (dir.path().join("a.png"), dir.path().join("a.heic"));
    write_png(&png, 400, 200, 7);
    sips(&png, "heic", &heic);
    let img = decode::open_max(&heic, 100).unwrap();
    assert_eq!((img.width(), img.height()), (100, 50));
    assert_eq!(decode::dimensions(&heic).unwrap(), (400, 200));
}

#[test]
fn web_safe_formats_are_shown_as_they_are() {
    for f in ["a.jpg", "a.JPEG", "a.png", "a.gif", "a.webp", "a.avif", "a.bmp"] {
        assert!(decode::web_safe(Path::new(f)), "{f}");
    }
    for f in ["a.cr2", "a.nef", "a.dng", "a.arw"] {
        assert!(!decode::web_safe(Path::new(f)), "{f}");
    }
    // WebKit (macOS) shows HEIC and TIFF itself; WebView2 (Windows) does not.
    assert_eq!(decode::web_safe(Path::new("a.heic")), cfg!(target_os = "macos"));
    assert_eq!(decode::web_safe(Path::new("a.tif")), cfg!(target_os = "macos"));
}

#[test]
fn raw_files_are_listed_and_a_broken_one_is_a_failure_with_a_reason() {
    use opal_core::library::{scan_source, CancelToken, IMAGE_EXTENSIONS};
    for ext in ["dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2"] {
        assert!(IMAGE_EXTENSIONS.contains(&ext), "{ext}");
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("broken.cr2"), b"not really a raw file").unwrap();
    let (store, _) = common::store_with_source(&root);
    let src = store.list_sources().unwrap().remove(0);
    let report = scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    assert_eq!((report.added, report.failed), (1, 1));
    assert!(store.failures().unwrap().iter().all(|f| f.reason.contains("broken.cr2")));
}

#[test]
fn display_copies_are_bounded_jpegs_made_once() {
    use opal_core::library::ensure_display;
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("big.png");
    write_png(&src, 300, 200, 3);
    let h = opal_core::types::ContentHash::from_file(&src).unwrap();
    let out = ensure_display(&dir.path().join("display"), &h, &src, 100).unwrap();
    assert_eq!(out.extension().unwrap(), "jpg");
    assert_eq!(image::image_dimensions(&out).unwrap(), (100, 67));
    let modified = std::fs::metadata(&out).unwrap().modified().unwrap();
    assert_eq!(ensure_display(&dir.path().join("display"), &h, &src, 100).unwrap(), out);
    assert_eq!(std::fs::metadata(&out).unwrap().modified().unwrap(), modified, "made once");
}
