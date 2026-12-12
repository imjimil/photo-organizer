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
