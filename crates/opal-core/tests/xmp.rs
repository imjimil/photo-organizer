//! XMP sidecars: what Opal writes, read back, and what it keeps of what other apps wrote.
use std::path::Path;

use opal_core::library::xmp::{parse, render, sidecar_for, OpalProps, Props, Region};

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
        opal: OpalProps { favorite: true, flag: 1, turns: 3, crop: Some([0.1, 0.1, 0.8, 0.8]), adjust: Some([0.2, -0.1, 0.0, 0.5]) },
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
    assert!(!out.contains("xmp:Rating") && !out.contains("dc:description") && !out.contains("mwg-rs:Regions"), "{out}");
    assert!(out.contains("<digiKam:TagsList>"));
    assert_same(&parse(&out), &Props::default());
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

