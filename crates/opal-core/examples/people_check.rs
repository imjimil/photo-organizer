//! Indexes a folder with the real face models and prints who it found, by file name prefix (LFW-style
//! `First_Last_0001.jpg`): `cargo run --release --example people_check -- yunet.onnx sface.onnx folder`.
use std::collections::BTreeMap;
use std::path::Path;

use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::faces::FaceNets;
use opal_core::jobs::{FacePass, Gate, Tier1};
use opal_core::library::{scan_source, CancelToken};
use opal_core::ocr::FakeOcr;
use opal_core::store::Store;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [det, rec, folder] = &args[..] else { panic!("usage: people_check <yunet.onnx> <sface.onnx> <folder>") };
    let work = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", Path::new(folder)).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &work.path().join("thumbs"), &CancelToken::new()).unwrap();
    let nets = FaceNets::load(Path::new(det), Path::new(rec)).unwrap();
    let crops = work.path().join("faces");
    let (text, image) = (FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    let t = std::time::Instant::now();
    let stats = Tier1 { store: &store, ocr: &FakeOcr(Default::default()), text: &text, image: &image, faces: Some(FacePass { finder: &nets, crops: &crops }), gate: &|| Gate::Go }
        .run(&CancelToken::new(), &|_| {})
        .unwrap();
    println!("{} photos read for faces in {:.1}s", stats.faces_read, t.elapsed().as_secs_f32());
    for p in store.people().unwrap() {
        let mut who: BTreeMap<String, usize> = BTreeMap::new();
        for id in store.person_images(p.id).unwrap() {
            let row = store.image(id).unwrap().unwrap();
            let name = row.file.rel_path.rsplit_once('_').map_or("?", |x| x.0).to_string();
            *who.entry(name).or_default() += 1;
        }
        println!("person {} ({} photos): {who:?}", p.id, p.photos);
    }
}
