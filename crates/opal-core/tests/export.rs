//! Export: copies of photos, as they are or with their edits, sized, named and with or without metadata.
mod common;
use std::path::{Path, PathBuf};

use common::{ascii, rational, write_jpeg_with_exif, write_png};
use exif::Tag;
use opal_core::jobs::{estimate, export, ExportOptions, Format, Naming};
use opal_core::library::{scan_source, xmp, CancelToken};
use opal_core::store::{ImageRow, Store};

struct Lib {
    dir: tempfile::TempDir,
    store: Store,
}

impl Lib {
    /// A library of the files `make` writes under `lib/`, scanned.
    fn new(make: impl FnOnce(&Path)) -> Lib {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("lib");
        std::fs::create_dir_all(&root).unwrap();
        make(&root);
        let store = Store::open_in_memory().unwrap();
        store.add_source("lib", &root).unwrap();
        let src = store.list_sources().unwrap().remove(0);
        scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
        Lib { dir, store }
    }
    fn row(&self, rel: &str) -> ImageRow {
        self.store.recent_images(100).unwrap().into_iter().find(|r| r.file.rel_path == rel).unwrap_or_else(|| panic!("{rel} not in the library"))
    }
    fn dest(&self) -> PathBuf {
        let d = self.dir.path().join("out");
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn export(&self, rels: &[&str], opts: &ExportOptions) -> Vec<PathBuf> {
        let ids: Vec<_> = rels.iter().map(|r| self.row(r).id).collect();
        let report = export(&self.store, &ids, opts, &self.dest(), &CancelToken::new(), &|_, _| {}).unwrap();
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        report.written
    }
}

fn jpeg() -> ExportOptions {
    ExportOptions { format: Format::Jpeg { quality: 90 }, long_edge: None, edits: true, location: true, metadata: true, naming: Naming::Original, live_video: true, raw: false }
}

fn names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

fn size(p: &Path) -> (u32, u32) {
    image::image_dimensions(p).unwrap()
}

fn exif_of(p: &Path) -> Option<exif::Exif> {
    exif::Reader::new().read_from_container(&mut std::io::BufReader::new(std::fs::File::open(p).unwrap())).ok()
}

#[test]
fn names_never_collide() {
    let lib = Lib::new(|root| {
        write_png(&root.join("a/IMG_1.png"), 20, 20, 1);
        write_png(&root.join("b/IMG_1.png"), 20, 20, 2);
    });
    let out = lib.export(&["a/IMG_1.png", "b/IMG_1.png"], &jpeg());
    assert_eq!(names(&out), ["IMG_1.jpg", "IMG_1 (2).jpg"]);
}

#[test]
fn existing_file_is_kept() {
    let lib = Lib::new(|root| write_png(&root.join("IMG_1.png"), 20, 20, 1));
    std::fs::write(lib.dest().join("IMG_1.jpg"), b"mine").unwrap();
    let out = lib.export(&["IMG_1.png"], &jpeg());
    assert_eq!(names(&out), ["IMG_1 (2).jpg"]);
    assert_eq!(std::fs::read(lib.dest().join("IMG_1.jpg")).unwrap(), b"mine");
    assert!(std::fs::read_dir(lib.dest()).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".opal-part")), "no half-written files left");
}

#[test]
fn jpeg_size_and_quality() {
    let lib = Lib::new(|root| {
        // Noise, so quality makes a difference to the size.
        let img = image::RgbImage::from_fn(400, 200, |x, y| image::Rgb([((x * 7) ^ (y * 13)) as u8, (x * y) as u8, (x + y * 3) as u8]));
        img.save(root.join("big.png")).unwrap();
    });
    let small = lib.export(&["big.png"], &ExportOptions { long_edge: Some(100), ..jpeg() });
    assert_eq!(size(&small[0]), (100, 50));
    let whole = lib.export(&["big.png"], &ExportOptions { long_edge: Some(1000), ..jpeg() });
    assert_eq!(size(&whole[0]), (400, 200), "never made larger than it is");
    let low = lib.export(&["big.png"], &ExportOptions { format: Format::Jpeg { quality: 40 }, ..jpeg() });
    assert!(std::fs::metadata(&low[0]).unwrap().len() < std::fs::metadata(&whole[0]).unwrap().len());
}

#[test]
fn edits_are_applied() {
    let lib = Lib::new(|root| write_png(&root.join("wide.png"), 400, 200, 1));
    let h = lib.row("wide.png").file.content_hash;
    lib.store.turn(std::slice::from_ref(&h), 1).unwrap();
    lib.store.set_crop(std::slice::from_ref(&h), Some([0.0, 0.0, 0.5, 1.0])).unwrap();
    // Turned a quarter, the picture is 200×400; the crop is the left half of that.
    assert_eq!(size(&lib.export(&["wide.png"], &jpeg())[0]), (100, 400));
    assert_eq!(size(&lib.export(&["wide.png"], &ExportOptions { edits: false, ..jpeg() })[0]), (400, 200));
}

#[test]
fn location_on_and_off() {
    let lib = Lib::new(|root| {
        write_jpeg_with_exif(
            &root.join("trip.jpg"),
            40,
            30,
            &[ascii(Tag::GPSLatitudeRef, "S"), rational(Tag::GPSLatitude, &[(33, 1), (51, 1), (3576, 100)]), ascii(Tag::GPSLongitudeRef, "E"), rational(Tag::GPSLongitude, &[(151, 1), (12, 1), (3060, 100)])],
        )
    });
    let with = lib.export(&["trip.jpg"], &jpeg());
    let facts = opal_core::library::meta::read(&with[0]).facts;
    assert!((facts.lat.unwrap() + 33.8599).abs() < 1e-3 && (facts.lon.unwrap() - 151.2085).abs() < 1e-3, "{:?} {:?}", facts.lat, facts.lon);
    let without = lib.export(&["trip.jpg"], &ExportOptions { location: false, ..jpeg() });
    let e = exif_of(&without[0]);
    assert!(e.is_none_or(|e| e.get_field(Tag::GPSLatitude, exif::In::PRIMARY).is_none()), "no location");
}

#[test]
fn metadata_embeds_xmp() {
    let lib = Lib::new(|root| write_jpeg_with_exif(&root.join("p.jpg"), 40, 30, &[ascii(Tag::DateTimeOriginal, "2023:07:14 15:04:05")]));
    let h = lib.row("p.jpg").file.content_hash;
    lib.store.set_rating(std::slice::from_ref(&h), 4).unwrap();
    lib.store.add_tags(std::slice::from_ref(&h), &["beach", "Café"]).unwrap();
    lib.store.set_note(&h, "line one\nline two").unwrap();
    let out = lib.export(&["p.jpg"], &jpeg());
    let bytes = std::fs::read(&out[0]).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let packet = &text[text.find("<x:xmpmeta").expect("an XMP packet")..text.find("</x:xmpmeta>").unwrap() + 12];
    let p = xmp::parse(packet);
    assert_eq!((p.rating, p.tags, p.note.as_deref()), (Some(4), vec!["beach".to_string(), "Café".to_string()], Some("line one\nline two")));
    assert_eq!(opal_core::library::meta::read(&out[0]).taken_at, lib.row("p.jpg").taken_at, "the date taken goes along");

    let bare = lib.export(&["p.jpg"], &ExportOptions { metadata: false, location: false, ..jpeg() });
    let bytes = std::fs::read(&bare[0]).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("xmpmeta") && exif_of(&bare[0]).is_none(), "nothing about the photo");
}

#[test]
fn original_is_byte_identical() {
    let lib = Lib::new(|root| write_jpeg_with_exif(&root.join("p.jpg"), 40, 30, &[ascii(Tag::DateTimeOriginal, "2023:07:14 15:04:05")]));
    let h = lib.row("p.jpg").file.content_hash;
    lib.store.set_crop(std::slice::from_ref(&h), Some([0.0, 0.0, 0.5, 0.5])).unwrap();
    let out = lib.export(&["p.jpg"], &ExportOptions { format: Format::Original, ..jpeg() });
    assert_eq!(std::fs::read(&out[0]).unwrap(), std::fs::read(lib.row("p.jpg").abs_path).unwrap());
}

#[test]
fn live_photo_still_and_optionally_video() {
    let lib = Lib::new(|root| {
        write_jpeg_with_exif(&root.join("IMG_0001.jpg"), 20, 20, &[ascii(Tag::DateTimeOriginal, "2023:07:14 15:04:05")]);
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip.mp4"), root.join("IMG_0001.MOV")).unwrap();
    });
    assert!(lib.row("IMG_0001.jpg").live.is_some(), "the fixture is a Live Photo");
    assert_eq!(names(&lib.export(&["IMG_0001.jpg"], &jpeg())), ["IMG_0001.jpg", "IMG_0001.MOV"]);
    // The next export's still is "IMG_0001 (2)", and its motion takes the same name.
    assert_eq!(names(&lib.export(&["IMG_0001.jpg"], &jpeg())), ["IMG_0001 (2).jpg", "IMG_0001 (2).MOV"]);
    assert_eq!(names(&lib.export(&["IMG_0001.jpg"], &ExportOptions { live_video: false, ..jpeg() })), ["IMG_0001 (3).jpg"]);
    // The motion file carries the place too, and can't be stripped here: without location, it stays behind.
    assert_eq!(names(&lib.export(&["IMG_0001.jpg"], &ExportOptions { location: false, ..jpeg() })), ["IMG_0001 (4).jpg"]);
}

#[test]
fn date_time_naming() {
    let lib = Lib::new(|root| {
        write_jpeg_with_exif(&root.join("x.jpg"), 40, 30, &[ascii(Tag::DateTimeOriginal, "2023:07:14 15:04:05")]);
        write_jpeg_with_exif(&root.join("y.jpg"), 40, 30, &[ascii(Tag::DateTimeOriginal, "2023:07:14 15:04:05")]);
    });
    let opts = ExportOptions { naming: Naming::DateTime, ..jpeg() };
    assert_eq!(names(&lib.export(&["x.jpg", "y.jpg"], &opts)), ["2023-07-14 15.04.05.jpg", "2023-07-14 15.04.05 (2).jpg"]);
    let titled = ExportOptions { naming: Naming::Title("Summer".into()), ..jpeg() };
    assert_eq!(names(&lib.export(&["x.jpg", "y.jpg"], &titled)), ["Summer 1.jpg", "Summer 2.jpg"]);
    // A title is a name, never a path, and holds nothing Windows refuses.
    let odd = ExportOptions { naming: Naming::Title("Trip: Lisbon/../x?".into()), ..jpeg() };
    let out = lib.export(&["x.jpg"], &odd);
    assert_eq!(names(&out), ["Trip- Lisbon-..-x- 1.jpg"]);
    assert_eq!(out[0].parent(), Some(lib.dest().as_path()));
}

#[test]
fn videos_are_copied_as_they_are() {
    let lib = Lib::new(|root| {
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip.mp4"), root.join("clip.mp4")).unwrap();
    });
    let out = lib.export(&["clip.mp4"], &jpeg());
    assert_eq!(names(&out), ["clip.mp4"]);
    assert_eq!(std::fs::read(&out[0]).unwrap(), std::fs::read(lib.row("clip.mp4").abs_path).unwrap());
}

#[test]
fn estimate_follows_format_size_and_crop() {
    let lib = Lib::new(|root| {
        write_png(&root.join("a.png"), 400, 200, 1);
        write_png(&root.join("b.png"), 400, 200, 2);
    });
    let ids: Vec<_> = ["a.png", "b.png"].iter().map(|r| lib.row(r).id).collect();
    let bytes = |rel: &str| std::fs::metadata(lib.row(rel).abs_path).unwrap().len();
    let est = |o: &ExportOptions| estimate(&lib.store, &ids, o).unwrap();
    assert_eq!(est(&ExportOptions { format: Format::Original, ..jpeg() }), bytes("a.png") + bytes("b.png"), "originals are their size");
    let full = est(&jpeg());
    assert!(full > 0);
    assert!(est(&ExportOptions { long_edge: Some(200), ..jpeg() }) * 3 < full, "a quarter of the pixels");
    assert!(est(&ExportOptions { format: Format::Jpeg { quality: 60 }, ..jpeg() }) < full);
    let h = lib.row("a.png").file.content_hash;
    lib.store.set_crop(std::slice::from_ref(&h), Some([0.0, 0.0, 0.5, 0.5])).unwrap();
    assert!(est(&jpeg()) < full, "a crop is fewer pixels");
}

#[test]
fn a_raw_pair_exports_its_raw_beside_the_original_when_asked() {
    let lib = Lib::new(|root| {
        write_jpeg_with_exif(&root.join("DSC_0001.JPG"), 20, 20, &[ascii(Tag::Make, "Nikon")]);
        std::fs::write(root.join("DSC_0001.NEF"), b"raw bytes").unwrap();
    });
    assert!(lib.row("DSC_0001.JPG").raw.is_some(), "the fixture is a pair");
    let originals = ExportOptions { format: Format::Original, ..jpeg() };
    assert_eq!(names(&lib.export(&["DSC_0001.JPG"], &originals)), ["DSC_0001.JPG"], "the JPEG by default");
    let both = lib.export(&["DSC_0001.JPG"], &ExportOptions { raw: true, ..originals });
    assert_eq!(names(&both), ["DSC_0001 (2).JPG", "DSC_0001 (2).NEF"]);
    assert_eq!(std::fs::read(&both[1]).unwrap(), b"raw bytes");
    // A converted copy is made from the JPEG; the RAW goes only with originals.
    let converted = lib.export(&["DSC_0001.JPG"], &ExportOptions { raw: true, ..jpeg() });
    assert!(converted.len() == 1 && converted[0].extension().unwrap() == "jpg", "{converted:?}");
}
