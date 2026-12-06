#![allow(dead_code)]
use std::path::Path;

use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, SourceId};

pub fn seed(store: &Store, source: &SourceId, rel: &str, bytes: &[u8]) -> ContentHash {
    let h = ContentHash::from_bytes(bytes);
    store
        .upsert_image(&ImageFile {
            source_id: source.clone(),
            rel_path: rel.into(),
            content_hash: h.clone(),
            size: bytes.len() as u64,
            mtime: 1_700_000_000,
            width: Some(10),
            height: Some(10),
        })
        .unwrap();
    h
}

pub fn store_with_source(dir: &Path) -> (Store, SourceId) {
    let store = Store::open_in_memory().unwrap();
    let id = store.add_source("lib", dir).unwrap();
    (store, id)
}

pub fn write_png(path: &Path, w: u32, h: u32, seed: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(w, h, |x, y| image::Rgb([seed, (x % 256) as u8, (y % 256) as u8]))
        .save(path)
        .unwrap();
}

/// A JPEG whose EXIF block holds `fields` (all in the primary IFD or the ones they name).
pub fn write_jpeg_with_exif(path: &Path, w: u32, h: u32, fields: &[exif::Field]) {
    let img = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([250, 20, 20]) } else { image::Rgb([20, 20, 250]) });
    write_image_with_exif(path, &img, fields);
}

/// `img` stored as a JPEG whose EXIF block holds `fields`.
pub fn write_image_with_exif(path: &Path, img: &image::RgbImage, fields: &[exif::Field]) {
    use image::ImageEncoder;
    let (w, h) = img.dimensions();
    let mut tiff = std::io::Cursor::new(Vec::new());
    let mut writer = exif::experimental::Writer::new();
    for f in fields {
        writer.push_field(f);
    }
    writer.write(&mut tiff, false).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::fs::File::create(path).unwrap(), 90);
    enc.set_exif_metadata(tiff.into_inner()).unwrap();
    enc.write_image(img, w, h, image::ExtendedColorType::Rgb8).unwrap();
}

pub fn ascii(tag: exif::Tag, s: &str) -> exif::Field {
    exif::Field { tag, ifd_num: exif::In::PRIMARY, value: exif::Value::Ascii(vec![s.as_bytes().to_vec()]) }
}

pub fn rational(tag: exif::Tag, v: &[(u32, u32)]) -> exif::Field {
    exif::Field { tag, ifd_num: exif::In::PRIMARY, value: exif::Value::Rational(v.iter().map(|&(num, denom)| exif::Rational { num, denom }).collect()) }
}

pub fn short(tag: exif::Tag, v: u16) -> exif::Field {
    exif::Field { tag, ifd_num: exif::In::PRIMARY, value: exif::Value::Short(vec![v]) }
}
