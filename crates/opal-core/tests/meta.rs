mod common;
use chrono::{Local, NaiveDate, TimeZone};
use common::{ascii, rational, short, write_jpeg_with_exif, write_png};
use exif::Tag;
use opal_core::library::decode;
use opal_core::library::meta::{self, date_from_name, TakenFrom};

fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> i64 {
    Local.from_local_datetime(&NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(h, mi, s).unwrap()).earliest().unwrap().timestamp()
}

#[test]
fn file_names_from_phones_and_screenshot_tools_carry_their_date() {
    let at = |y, mo, d, h, mi, s| Some(NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(h, mi, s).unwrap());
    assert_eq!(date_from_name("Screenshot 2024-05-01 at 10.12.33.png"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("Screenshot 2024-05-01 at 10.12.33 PM.png"), at(2024, 5, 1, 22, 12, 33));
    assert_eq!(date_from_name("IMG_20240501_101233.jpg"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("PXL_20240501_101233123.jpg"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("WhatsApp Image 2024-05-01 at 10.12.33.jpeg"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("Screenshot_20240501-101233_Chrome.jpg"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("2024-05-01 10-12-33.png"), at(2024, 5, 1, 10, 12, 33));
    assert_eq!(date_from_name("2026-08-26_7677981004396629255_01.jpg"), at(2026, 8, 26, 12, 0, 0), "digits after a date are not always a time");
    assert_eq!(date_from_name("trip 2019-08-14.jpg"), at(2019, 8, 14, 12, 0, 0), "a date alone means midday");
}

#[test]
fn file_names_without_a_real_date_have_none() {
    for name in ["IMG_1234.jpg", "quote.png", "2024-13-45 10-12-33.png", "IMG_20241301_101233.jpg", "0000-00-00.png", "1850-01-01.png"] {
        assert_eq!(date_from_name(name), None, "{name}");
    }
}

#[test]
fn exif_gives_capture_time_with_its_offset_camera_and_place() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("photo.jpg");
    write_jpeg_with_exif(
        &p,
        40,
        20,
        &[
            ascii(Tag::Make, "FUJIFILM"),
            ascii(Tag::Model, "X100V"),
            ascii(Tag::LensModel, "23mm F2"),
            ascii(Tag::DateTimeOriginal, "2023:07:14 18:30:05"),
            ascii(Tag::OffsetTimeOriginal, "+02:00"),
            rational(Tag::FNumber, &[(18, 10)]),
            rational(Tag::ExposureTime, &[(1, 250)]),
            short(Tag::PhotographicSensitivity, 160),
            rational(Tag::FocalLength, &[(23, 1)]),
            ascii(Tag::GPSLatitudeRef, "S"),
            rational(Tag::GPSLatitude, &[(33, 1), (51, 1), (3576, 100)]),
            ascii(Tag::GPSLongitudeRef, "E"),
            rational(Tag::GPSLongitude, &[(151, 1), (12, 1), (3060, 100)]),
            short(Tag::Orientation, 6),
        ],
    );
    let m = meta::read(&p);
    assert_eq!(m.taken_at, Some(1_689_352_205), "18:30:05 at +02:00 is 16:30:05 UTC");
    assert_eq!(m.taken_from, Some(TakenFrom::Exif));
    let f = m.facts;
    assert_eq!((f.make.as_deref(), f.model.as_deref(), f.lens.as_deref()), (Some("FUJIFILM"), Some("X100V"), Some("23mm F2")));
    assert_eq!((f.f_number, f.exposure.as_deref(), f.iso, f.focal_mm), (Some(1.8), Some("1/250"), Some(160), Some(23.0)));
    let (lat, lon) = (f.lat.unwrap(), f.lon.unwrap());
    assert!((lat + 33.8599).abs() < 1e-3 && (lon - 151.2085).abs() < 1e-3, "{lat},{lon}");
    assert_eq!(f.orientation, 6);
}

#[test]
fn exif_time_without_offset_is_read_in_local_time() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("old.jpg");
    write_jpeg_with_exif(&p, 8, 8, &[ascii(Tag::DateTimeOriginal, "2011:02:03 04:05:06")]);
    assert_eq!(meta::read(&p).taken_at, Some(local(2011, 2, 3, 4, 5, 6)));
}

#[test]
fn camera_zero_dates_are_ignored_and_the_name_is_used() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("IMG_20200102_030405.jpg");
    write_jpeg_with_exif(&p, 8, 8, &[ascii(Tag::DateTimeOriginal, "0000:00:00 00:00:00")]);
    let m = meta::read(&p);
    assert_eq!((m.taken_at, m.taken_from), (Some(local(2020, 1, 2, 3, 4, 5)), Some(TakenFrom::Name)));
}

#[test]
fn images_without_exif_or_a_dated_name_have_no_capture_time() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("quote.png");
    write_png(&p, 8, 8, 1);
    let m = meta::read(&p);
    assert_eq!((m.taken_at, m.taken_from, m.facts.orientation), (None, None, 1));
    assert_eq!(meta::read(&dir.path().join("missing.jpg")).taken_at, None, "unreadable files have no facts, not an error");
}

#[test]
fn decoding_turns_rotated_photos_upright() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("portrait.jpg");
    // Stored 40x20 (left half red); orientation 6 means "rotate 90° clockwise to display".
    write_jpeg_with_exif(&p, 40, 20, &[short(Tag::Orientation, 6)]);
    let img = decode::open(&p).unwrap().to_rgb8();
    assert_eq!(img.dimensions(), (20, 40));
    assert_eq!(decode::dimensions(&p).unwrap(), (20, 40));
    // After a clockwise turn the stored left (red) half is on top.
    let top = img.get_pixel(10, 5).0;
    assert!(top[0] > 200 && top[2] < 60, "top is {top:?}");
}

#[test]
fn meta_reads_sidecar_note_and_opal() {
    use opal_core::library::xmp::{render, OpalProps, Props};
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("a.png");
    write_png(&photo, 4, 4, 1);
    let p = Props { rating: Some(3), tags: vec!["lake".into()], note: Some("At the lake".into()), opal: OpalProps { turns: 1, flag: 1, ..Default::default() }, ..Default::default() };
    std::fs::write(dir.path().join("a.png.xmp"), render(None, &p).unwrap()).unwrap();
    let m = meta::read(&photo);
    assert_eq!((m.xmp_rating, m.xmp_keywords.clone(), m.xmp_note.as_deref()), (Some(3), vec!["lake".to_string()], Some("At the lake")));
    let o = m.xmp_opal.expect("Opal's own values");
    assert_eq!((o.turns, o.flag), (1, 1));
}

#[test]
fn jpeg_beside_a_raw_reads_its_own_sidecar() {
    use opal_core::library::xmp::{render, Props};
    let dir = tempfile::tempdir().unwrap();
    let jpeg = dir.path().join("IMG_1.jpg");
    write_png(&jpeg, 4, 4, 1);
    std::fs::write(dir.path().join("IMG_1.CR2"), b"raw").unwrap();
    std::fs::write(dir.path().join("IMG_1.xmp"), render(None, &Props { rating: Some(1), ..Default::default() }).unwrap()).unwrap();
    std::fs::write(dir.path().join("IMG_1.jpg.xmp"), render(None, &Props { rating: Some(4), ..Default::default() }).unwrap()).unwrap();
    assert_eq!(meta::read(&jpeg).xmp_rating, Some(4), "IMG_1.xmp is the RAW's");
}
