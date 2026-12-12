//! XMP sidecars: what Opal writes, read back, and what it keeps of what other apps wrote.
mod common;
use std::path::Path;

use opal_core::library::xmp::{parse, region_in_file, render, sidecar_for, OpalProps, Props, Region};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xmp").join(name)).unwrap()
}

fn full() -> Props {
    Props {
        rating: Some(4),
        tags: vec!["Mom & Dad".into(), "Café".into(), "日本".into(), "a<b".into()],
        note: Some("line one\nline \"two\"".into()),
        regions: vec![Region { name: "Maya".into(), rect: [0.1, 0.2, 0.3, 0.4] }],
        size: Some((4032, 3024)),
        opal: OpalProps { favorite: true, flag: 1, stars: 0, turns: 3, crop: Some([0.1, 0.1, 0.8, 0.8]), adjust: Some([0.2, -0.1, 0.0, 0.5]) },
    }
}

fn close(x: &[f32], y: &[f32]) -> bool {
    x.len() == y.len() && x.iter().zip(y).all(|(p, q)| (p - q).abs() < 1e-4)
}

/// Equal, with floats within 1e-4 (they are written with limited digits).
fn assert_same(a: &Props, b: &Props) {
    assert_eq!((a.rating, &a.tags, &a.note, a.size), (b.rating, &b.tags, &b.note, b.size));
    assert_eq!(a.regions.len(), b.regions.len());
    for (r, s) in a.regions.iter().zip(&b.regions) {
        assert_eq!(r.name, s.name);
        assert!(close(&r.rect, &s.rect), "{:?} vs {:?}", r.rect, s.rect);
    }
    assert_eq!((a.opal.favorite, a.opal.flag, a.opal.turns), (b.opal.favorite, b.opal.flag, b.opal.turns));
    assert_eq!(a.opal.crop.is_some(), b.opal.crop.is_some());
    assert!(a.opal.crop.zip(b.opal.crop).is_none_or(|(x, y)| close(&x, &y)));
    assert!(a.opal.adjust.zip(b.opal.adjust).is_none_or(|(x, y)| close(&x, &y)));
}

#[test]
fn new_packet_round_trips() {
    let p = full();
    let text = render(None, &p);
    assert!(text.contains("Mom &amp; Dad") && text.contains("a&lt;b"), "text is escaped:\n{text}");
    assert_same(&parse(&text), &p);
    assert_same(&parse(&render(None, &Props::default())), &Props::default());
}

#[test]
fn keeps_foreign_properties() {
    for (name, kept) in [
        ("lightroom.xmp", &["crs:Exposure2012=\"+0.35\"", "<rdf:li>Places|Old tag</rdf:li>", "photoshop:DateCreated=\"2023-07-14T18:22:05.12\"", "xmp:CreatorTool="][..]),
        ("darktable.CR2.xmp", &["darktable:operation=\"exposure\"", "xmpMM:DerivedFrom=\"IMG_0001.CR2\"", "<darktable:history>"][..]),
        ("digikam.JPG.xmp", &["<digiKam:TagsList>", "<rdf:li>People/Sam</rdf:li>", "digiKam:ColorLabel=\"0\"", "<?xpacket end=\"w\"?>"][..]),
    ] {
        let p = full();
        let out = render(Some(&fixture(name)), &p);
        for k in kept {
            assert!(out.contains(k), "{name} lost {k}:\n{out}");
        }
        assert_same(&parse(&out), &p);
        assert!(!out.contains("Old tag</rdf:li>\n    </rdf:Bag>\n   </dc:subject>"), "old dc:subject replaced");
    }
}

#[test]
fn replaces_not_duplicates() {
    let once = render(Some(&fixture("lightroom.xmp")), &full());
    let twice = render(Some(&once), &full());
    assert_eq!(twice.matches("xmp:Rating").count(), 2, "one open and one close tag:\n{twice}");
    assert_eq!(twice.matches("<dc:subject>").count(), 1);
    assert_eq!(twice.matches("<mwg-rs:Regions").count(), 1);
    assert_eq!(twice.matches("xmlns:dc=").count(), 1);
    assert_eq!(once, twice, "rendering is stable");
}

#[test]
fn empty_props_remove_only_opals_properties() {
    let out = render(Some(&fixture("digikam.JPG.xmp")), &Props::default());
    assert!(!out.contains("xmp:Rating") && !out.contains("dc:description"), "{out}");
    assert!(out.contains("<digiKam:TagsList>"));
    assert_eq!(parse(&out).regions.len(), 1, "faces digiKam tagged are kept while Opal has none");
}

#[test]
fn regions_opal_wrote_go_when_the_names_do() {
    let mine = render(Some(&fixture("lightroom.xmp")), &full());
    let gone = render(Some(&mine), &Props { regions: vec![], ..full() });
    assert!(!gone.contains("mwg-rs:Regions") && !gone.contains("opal:Regions"), "{gone}");
    let theirs = render(Some(&fixture("digikam.JPG.xmp")), &full());
    assert_same(&parse(&theirs), &full()); // Opal's names replace another app's when it has some
}

#[test]
fn reads_other_apps() {
    assert_eq!(parse(&fixture("lightroom.xmp")).rating, Some(-1), "Lightroom reject");
    assert_eq!(parse(&fixture("lightroom.xmp")).tags, vec!["Old tag"]);
    assert_eq!(parse(&fixture("darktable.CR2.xmp")).rating, Some(2));
    let dk = parse(&fixture("digikam.JPG.xmp"));
    assert_eq!((dk.rating, dk.note.as_deref(), dk.size), (Some(5), Some("At the lake"), Some((4000, 3000))));
    assert_eq!(dk.regions.len(), 1);
    assert_eq!(dk.regions[0].name, "Sam");
    let r = dk.regions[0].rect; // centre 0.5,0.4 size 0.2x0.3 → top left 0.4,0.25
    assert!((r[0] - 0.4).abs() < 1e-5 && (r[1] - 0.25).abs() < 1e-5 && (r[2] - 0.2).abs() < 1e-5 && (r[3] - 0.3).abs() < 1e-5, "{r:?}");
}

#[test]
fn sidecar_naming() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(sidecar_for(&d.join("a.CR2")), d.join("a.xmp"), "RAW: Lightroom's name");
    assert_eq!(sidecar_for(&d.join("a.JPG")), d.join("a.JPG.xmp"), "other files keep their extension");
    std::fs::write(d.join("b.xmp"), "").unwrap();
    assert_eq!(sidecar_for(&d.join("b.JPG")), d.join("b.xmp"), "an existing Lightroom sidecar wins");
    std::fs::write(d.join("c.NEF.xmp"), "").unwrap();
    assert_eq!(sidecar_for(&d.join("c.NEF")), d.join("c.NEF.xmp"), "an existing darktable sidecar wins");
    std::fs::write(d.join("e.CR2"), "").unwrap();
    std::fs::write(d.join("e.xmp"), "").unwrap();
    assert_eq!(sidecar_for(&d.join("e.JPG")), d.join("e.JPG.xmp"), "a RAW+JPEG pair's e.xmp belongs to the RAW");
}


/// MWG regions are measured on the stored pixels, before EXIF orientation (exiftool's reading of the MWG
/// guidelines). Checked against the engine's own decoding for all eight orientations: a white block at a known
/// stored place is found upright, then mapped back.
#[test]
fn regions_map_to_stored_pixels_for_every_orientation() {
    let dir = tempfile::tempdir().unwrap();
    let (sw, sh) = (60u32, 40u32);
    let stored = [0.1f32, 0.1, 0.2, 0.3];
    let mut img = image::RgbImage::new(sw, sh);
    for y in 4..16 {
        for x in 6..18 {
            img.put_pixel(x, y, image::Rgb([255, 255, 255]));
        }
    }
    for o in 1..=8u16 {
        let p = dir.path().join(format!("o{o}.jpg"));
        common::write_image_with_exif(&p, &img, &[common::short(exif::Tag::Orientation, o)]);
        let up = opal_core::library::decode::open(&p).unwrap().to_luma8();
        let (w, h) = up.dimensions();
        let bright: Vec<(u32, u32)> = up.enumerate_pixels().filter(|(_, _, px)| px.0[0] > 128).map(|(x, y, _)| (x, y)).collect();
        let (x0, x1) = (bright.iter().map(|b| b.0).min().unwrap(), bright.iter().map(|b| b.0).max().unwrap() + 1);
        let (y0, y1) = (bright.iter().map(|b| b.1).min().unwrap(), bright.iter().map(|b| b.1).max().unwrap() + 1);
        let upright = [x0 as f32 / w as f32, y0 as f32 / h as f32, (x1 - x0) as f32 / w as f32, (y1 - y0) as f32 / h as f32];
        let back = region_in_file(upright, 0, None, o as u8);
        assert!(back.iter().zip(stored).all(|(a, b)| (a - b).abs() < 0.04), "orientation {o}: {back:?}, want {stored:?}");
    }
}

/// A face found in the edited picture (turned, then cropped) maps back through the crop and the turns. The
/// forward turn is `Store::turn`'s: a quarter clockwise maps (x, y, w, h) to (1 - y - h, x, h, w).
#[test]
fn regions_map_back_through_crop_and_turns() {
    let original = [0.2f32, 0.1, 0.3, 0.2];
    for turns in 0..4u8 {
        let mut t = original;
        for _ in 0..turns {
            let [x, y, w, h] = t;
            t = [1.0 - y - h, x, h, w];
        }
        let c = [0.1f32, 0.05, 0.8, 0.9];
        let edited = [(t[0] - c[0]) / c[2], (t[1] - c[1]) / c[3], t[2] / c[2], t[3] / c[3]];
        let back = region_in_file(edited, turns, Some(c), 1);
        assert!(back.iter().zip(original).all(|(a, b)| (a - b).abs() < 1e-5), "turns {turns}: {back:?}");
    }
}
