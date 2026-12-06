//! Turning a photo: Opal's own pixels (thumbnail, what the models read) follow; the file is never touched.
mod common;
use std::path::Path;
use std::sync::Mutex;

use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::jobs::{Gate, Tier1};
use opal_core::library::{decode, scan_source, CancelToken};
use opal_core::ocr::{Ocr, OcrText};
use opal_core::store::Store;
use opal_core::types::Stage;

/// Records the size of every image it is asked to read.
#[derive(Default)]
struct Seen(Mutex<Vec<(u32, u32)>>);

impl Ocr for Seen {
    fn engine_id(&self) -> &str {
        "seen"
    }
    fn recognize(&self, path: &Path) -> opal_core::error::Result<OcrText> {
        self.0.lock().unwrap().push(decode::dimensions(path).unwrap());
        Ok(OcrText::default())
    }
}

#[test]
fn a_turned_photo_is_read_upright_again_and_its_file_is_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    common::write_png(&root.join("wide.png"), 40, 20, 5);
    let original = std::fs::read(root.join("wide.png")).unwrap();
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let (seen, text, image) = (Seen::default(), FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    let index = || Tier1 { store: &store, ocr: &seen, text: &text, image: &image, faces: None, gate: &|| Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap();
    index();
    let h = store.recent_images(1).unwrap()[0].file.content_hash.clone();

    assert_eq!(store.turn(std::slice::from_ref(&h), 1).unwrap(), [1]);
    assert_eq!(store.turn(std::slice::from_ref(&h), -2).unwrap(), [3], "turns wrap around");
    let row = store.recent_images(1).unwrap().remove(0);
    assert_eq!(row.edit.turns, 3);
    for (stage, model) in [(Stage::Ocr, "seen"), (Stage::TextEmbed, "fake-text"), (Stage::ImageEmbed, "fake-image")] {
        assert_eq!(store.pending(stage, model, 10).unwrap().len(), usize::from(stage != Stage::TextEmbed), "{stage:?} is redone");
    }
    index();
    assert_eq!(*seen.0.lock().unwrap(), [(40, 20), (20, 40)], "read as it was, then turned");
    assert!(store.pending(Stage::ImageEmbed, "fake-image", 10).unwrap().is_empty());
    assert_eq!(std::fs::read(root.join("wide.png")).unwrap(), original);
}

#[test]
fn a_crop_is_read_as_cut_and_turns_with_the_photo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    common::write_png(&root.join("wide.png"), 40, 20, 5);
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    let (seen, text, image) = (Seen::default(), FakeTextEmbedder { dim: 8 }, FakeImageEmbedder { dim: 8 });
    let index = || Tier1 { store: &store, ocr: &seen, text: &text, image: &image, faces: None, gate: &|| Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap();
    index();
    let h = store.recent_images(1).unwrap()[0].file.content_hash.clone();

    store.set_crop(std::slice::from_ref(&h), Some([0.0, 0.0, 0.25, 1.0])).unwrap(); // the left quarter: 10 × 20
    assert_eq!(store.recent_images(1).unwrap()[0].edit.crop, Some([0.0, 0.0, 0.25, 1.0]));
    index();
    store.turn(std::slice::from_ref(&h), 1).unwrap(); // the left quarter is now the top quarter of a 20 × 40 picture
    let edit = store.recent_images(1).unwrap()[0].edit;
    assert_eq!((edit.turns, edit.crop), (1, Some([0.0, 0.0, 1.0, 0.25])));
    index();
    store.set_crop(std::slice::from_ref(&h), None).unwrap();
    index();
    assert_eq!(*seen.0.lock().unwrap(), [(40, 20), (10, 20), (20, 10), (20, 40)]);
}
