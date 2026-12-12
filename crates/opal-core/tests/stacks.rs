//! RAW+JPEG pairs: a camera's RAW and the JPEG (or HEIC) it wrote beside it are one photo. The JPEG shows, and
//! the RAW waits behind it for the viewer and for export.
mod common;
use std::path::PathBuf;

use common::{seed, store_with_source};

#[test]
fn a_raw_with_a_jpeg_beside_it_is_one_photo() {
    let (store, src) = store_with_source(std::path::Path::new("/lib"));
    seed(&store, &src, "trip/DSC_0001.NEF", b"raw1");
    seed(&store, &src, "trip/DSC_0001.JPG", b"jpg1");
    seed(&store, &src, "trip/DSC_0002.NEF", b"raw2"); // a RAW on its own
    seed(&store, &src, "DSC_0001.NEF", b"raw3"); // same name, other folder
    let mut shown: Vec<(String, Option<PathBuf>)> = store.recent_images(10).unwrap().into_iter().map(|r| (r.file.rel_path, r.raw)).collect();
    shown.sort();
    assert_eq!(
        shown,
        [("DSC_0001.NEF".into(), None), ("trip/DSC_0001.JPG".into(), Some(PathBuf::from("/lib/trip/DSC_0001.NEF"))), ("trip/DSC_0002.NEF".into(), None)]
    );
    assert_eq!(store.stats("t", "i").unwrap().images, 3, "the RAW half is not counted");
}

#[test]
fn raw_finds_pairs_too() {
    let (store, src) = store_with_source(std::path::Path::new("/lib"));
    seed(&store, &src, "DSC_0001.ARW", b"raw1");
    seed(&store, &src, "DSC_0001.jpg", b"jpg1");
    seed(&store, &src, "beach.jpg", b"jpg2");
    let kinds = opal_core::search::kind_counts(&store).unwrap();
    assert_eq!(kinds.iter().find(|k| k.0 == opal_core::search::Kind::Raw).map(|k| k.1), Some(1));
}

// Bursts: shots from one camera, a moment apart, that look alike, stack behind one cover.
mod bursts {
    use super::common::{seed, store_with_source};
    use opal_core::library::meta::{Facts, Meta};
    use opal_core::store::{Flag, Store};
    use opal_core::types::{ContentHash, SourceId, VecKind};

    const M: &str = "img";

    fn shot(s: &Store, src: &SourceId, rel: &str, at: i64, camera: &str, v: [f32; 3]) -> ContentHash {
        let h = seed(s, src, rel, rel.as_bytes());
        let meta = Meta { taken_at: Some(at), facts: Facts { make: Some("Sony".into()), model: Some(camera.into()), ..Default::default() }, ..Default::default() };
        s.set_meta(src, rel, &h, &meta).unwrap();
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        s.put_vector(VecKind::Image, M, &h, &v.map(|x| x / n)).unwrap();
        h
    }

    fn library() -> (Store, SourceId) {
        let (s, src) = store_with_source(std::path::Path::new("/lib"));
        s.ensure_vec_table(VecKind::Image, M, 3).unwrap();
        (s, src)
    }

    fn shown(s: &Store) -> Vec<(String, u32)> {
        let mut v: Vec<_> = s.recent_images(100).unwrap().into_iter().map(|r| (r.file.rel_path, r.burst)).collect();
        v.sort();
        v
    }

    #[test]
    fn a_burst_shows_as_its_cover_with_a_count() {
        let (s, src) = library();
        shot(&s, &src, "a1.jpg", 100, "A7", [1.0, 0.0, 0.0]);
        shot(&s, &src, "a2.jpg", 101, "A7", [1.0, 0.05, 0.0]);
        shot(&s, &src, "a3.jpg", 103, "A7", [1.0, 0.0, 0.05]);
        shot(&s, &src, "later.jpg", 110, "A7", [1.0, 0.0, 0.0]); // 7 s on: another moment
        shot(&s, &src, "other.jpg", 102, "A1", [1.0, 0.0, 0.0]); // another camera
        shot(&s, &src, "away.jpg", 104, "A7", [0.0, 1.0, 0.0]); // a second on, but something else
        assert_eq!(opal_core::jobs::refresh_bursts(&s, M).unwrap(), 1);
        // The files can't be read here, so no sharpness: the first shot is the cover.
        assert_eq!(shown(&s), [("a1.jpg".into(), 3), ("away.jpg".into(), 0), ("later.jpg".into(), 0), ("other.jpg".into(), 0)]);
        assert_eq!(s.stats("t", M).unwrap().images, 4, "the hidden shots aren't counted");
        let members: Vec<String> = s.burst_members(&s.recent_images(100).unwrap().iter().find(|r| r.burst == 3).unwrap().file.content_hash).unwrap().into_iter().map(|r| r.file.rel_path).collect();
        assert_eq!(members, ["a1.jpg", "a2.jpg", "a3.jpg"], "in the order they were taken");
        let behind = s.burst_members(&s.recent_images(100).unwrap().iter().find(|r| r.burst == 3).unwrap().file.content_hash).unwrap().remove(1);
        assert!(s.image(behind.id).unwrap().is_some(), "a shot behind the cover can still be opened and marked");
    }

    #[test]
    fn the_pick_is_the_cover() {
        let (s, src) = library();
        shot(&s, &src, "a1.jpg", 100, "A7", [1.0, 0.0, 0.0]);
        let second = shot(&s, &src, "a2.jpg", 101, "A7", [1.0, 0.05, 0.0]);
        opal_core::jobs::refresh_bursts(&s, M).unwrap();
        s.set_flag(std::slice::from_ref(&second), Flag::Pick).unwrap();
        assert_eq!(shown(&s), [("a2.jpg".into(), 2)], "picking a shot makes it the cover at once");
        opal_core::jobs::refresh_bursts(&s, M).unwrap();
        assert_eq!(shown(&s), [("a2.jpg".into(), 2)], "and finding bursts again keeps it");
    }

    #[test]
    fn stacking_off_shows_every_shot() {
        let (s, src) = library();
        shot(&s, &src, "a1.jpg", 100, "A7", [1.0, 0.0, 0.0]);
        shot(&s, &src, "a2.jpg", 101, "A7", [1.0, 0.05, 0.0]);
        opal_core::jobs::refresh_bursts(&s, M).unwrap();
        s.set_setting(opal_core::jobs::STACK_BURSTS, "0").unwrap();
        assert_eq!(opal_core::jobs::refresh_bursts(&s, M).unwrap(), 0);
        assert_eq!(shown(&s), [("a1.jpg".into(), 0), ("a2.jpg".into(), 0)]);
    }

    #[test]
    fn deleting_the_cover_brings_the_rest_back() {
        let (s, src) = library();
        shot(&s, &src, "a1.jpg", 100, "A7", [1.0, 0.0, 0.0]);
        shot(&s, &src, "a2.jpg", 101, "A7", [1.0, 0.05, 0.0]);
        opal_core::jobs::refresh_bursts(&s, M).unwrap();
        let cover = s.recent_images(10).unwrap()[0].id.clone();
        s.mark_gone(&[cover]).unwrap();
        assert_eq!(shown(&s).into_iter().map(|r| r.0).collect::<Vec<_>>(), ["a2.jpg"]);
    }

    #[test]
    fn sharpness_prefers_detail() {
        let sharp = image::DynamicImage::ImageLuma8(image::GrayImage::from_fn(64, 64, |x, y| image::Luma([if (x / 2 + y / 2) % 2 == 0 { 0 } else { 255 }])));
        let soft = image::DynamicImage::ImageLuma8(image::GrayImage::from_fn(64, 64, |x, _| image::Luma([(x * 4) as u8])));
        assert!(opal_core::jobs::sharpness(&sharp) > opal_core::jobs::sharpness(&soft));
    }
}

mod kept {
    use super::common::{seed, store_with_source};
    use opal_core::library::meta::{Facts, Meta};
    use opal_core::types::VecKind;

    /// A shot the user favorited or put in an album is theirs to see: it never waits behind a cover.
    #[test]
    fn a_favorite_or_album_shot_is_never_hidden() {
        let (s, src) = store_with_source(std::path::Path::new("/lib"));
        s.ensure_vec_table(VecKind::Image, "img", 3).unwrap();
        let mut hs = vec![];
        for (i, rel) in ["a1.jpg", "a2.jpg", "a3.jpg"].iter().enumerate() {
            let h = seed(&s, &src, rel, rel.as_bytes());
            let meta = Meta { taken_at: Some(100 + i as i64), facts: Facts { model: Some("A7".into()), ..Default::default() }, ..Default::default() };
            s.set_meta(&src, rel, &h, &meta).unwrap();
            s.put_vector(VecKind::Image, "img", &h, &[1.0, 0.0, 0.0]).unwrap();
            hs.push(h);
        }
        opal_core::jobs::refresh_bursts(&s, "img").unwrap();
        s.set_favorite(std::slice::from_ref(&hs[1]), true).unwrap();
        let album = s.create_album("Trip").unwrap();
        s.add_to_album(album, std::slice::from_ref(&hs[2])).unwrap();
        let mut shown: Vec<String> = s.recent_images(10).unwrap().into_iter().map(|r| r.file.rel_path).collect();
        shown.sort();
        assert_eq!(shown, ["a1.jpg", "a2.jpg", "a3.jpg"]);
    }
}
