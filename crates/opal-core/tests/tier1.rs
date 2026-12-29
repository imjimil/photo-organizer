mod common;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::write_png;
use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder, TextEmbedder};
use opal_core::error::Result;
use opal_core::jobs::Tier1;
use opal_core::library::{scan_source, CancelToken};
use opal_core::ocr::{FakeOcr, Ocr, OcrText};
use opal_core::store::Store;
use opal_core::types::{Stage, VecKind};

struct Counting<'a>(&'a dyn Ocr, AtomicUsize);
impl Ocr for Counting<'_> {
    fn engine_id(&self) -> &str {
        "counting"
    }
    fn recognize(&self, p: &Path) -> Result<OcrText> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.recognize(p)
    }
}

struct Renamed(FakeTextEmbedder, &'static str);
impl TextEmbedder for Renamed {
    fn model_id(&self) -> &str {
        self.1
    }
    fn dim(&self) -> usize {
        self.0.dim
    }
    fn embed_documents(&self, t: &[&str]) -> Result<Vec<Vec<f32>>> {
        self.0.embed_documents(t)
    }
    fn embed_query(&self, q: &str) -> Result<Vec<f32>> {
        self.0.embed_query(q)
    }
}

/// 10 images; even ones carry text.
fn library() -> (tempfile::TempDir, Store, FakeOcr, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    let mut map = HashMap::new();
    let mut paths = vec![];
    for i in 0..10u8 {
        let p = root.join(format!("img{i}.png"));
        write_png(&p, 4, 4, i);
        if i % 2 == 0 {
            map.insert(p.clone(), Some(format!("quote number {i} about hope")));
        }
        paths.push(p);
    }
    let store = Store::open_in_memory().unwrap();
    store.add_source("lib", &root).unwrap();
    let src = store.list_sources().unwrap().remove(0);
    scan_source(&store, &src, &dir.path().join("thumbs"), &CancelToken::new()).unwrap();
    (dir, store, FakeOcr(map), paths)
}

fn run(store: &Store, ocr: &dyn Ocr, text: &dyn TextEmbedder, cancel: &CancelToken, stop_after: Option<usize>) -> Result<opal_core::jobs::Tier1Stats> {
    let image = FakeImageEmbedder { dim: 16 };
    let t = Tier1 { store, ocr, text, image: &image, faces: None, gate: &|| opal_core::jobs::Gate::Go };
    t.run(cancel, &|p| {
        if stop_after.is_some_and(|n| p.stage == Stage::Ocr && p.done >= n) {
            cancel.cancel();
        }
    })
}

#[test]
fn run_indexes_everything() {
    let (_d, store, ocr, _) = library();
    let s = run(&store, &ocr, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!((s.ocr, s.image_embedded, s.text_embedded, s.failed), (10, 10, 5, 0));
    let q = FakeTextEmbedder { dim: 16 }.embed_query("hope").unwrap();
    assert_eq!(store.knn(VecKind::TextQuote, "fake-text", &q, 20).unwrap().len(), 5);
    assert_eq!(store.knn(VecKind::Image, "fake-image", &q, 20).unwrap().len(), 10);
}

#[test]
fn resume_does_not_redo_work() {
    let (_d, store, ocr, _) = library();
    let counting = Counting(&ocr, AtomicUsize::new(0));
    let first = run(&store, &counting, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), Some(4));
    assert!(matches!(first, Err(opal_core::error::Error::Cancelled)));
    run(&store, &counting, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(counting.1.load(Ordering::SeqCst), 10);
}

#[test]
fn failing_image_does_not_stop_batch() {
    let (_d, store, mut ocr, paths) = library();
    ocr.0.insert(paths[3].clone(), None);
    let s = run(&store, &ocr, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!((s.ocr, s.failed), (9, 1));
    assert!(store.failures().unwrap().iter().any(|f| f.stage == Stage::Ocr));
}

#[test]
fn model_change_reembeds() {
    let (_d, store, ocr, _) = library();
    let counting = Counting(&ocr, AtomicUsize::new(0));
    run(&store, &counting, &Renamed(FakeTextEmbedder { dim: 16 }, "a"), &CancelToken::new(), None).unwrap();
    let s = run(&store, &counting, &Renamed(FakeTextEmbedder { dim: 16 }, "b"), &CancelToken::new(), None).unwrap();
    assert_eq!(s.text_embedded, 5);
    assert_eq!(counting.1.load(Ordering::SeqCst), 10);
}

#[test]
fn shared_hash_processed_once() {
    let (d, store, ocr, paths) = library();
    let other = d.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(&paths[0], other.join("copy.png")).unwrap();
    store.add_source("other", &other).unwrap();
    let src = store.list_sources().unwrap().remove(1);
    scan_source(&store, &src, &d.path().join("thumbs"), &CancelToken::new()).unwrap();
    let counting = Counting(&ocr, AtomicUsize::new(0));
    run(&store, &counting, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(counting.1.load(Ordering::SeqCst), 10);
}

struct Broken;
impl TextEmbedder for Broken {
    fn model_id(&self) -> &str {
        "broken"
    }
    fn dim(&self) -> usize {
        16
    }
    fn embed_documents(&self, _: &[&str]) -> Result<Vec<Vec<f32>>> {
        Err(opal_core::error::Error::Model("boom".into()))
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
        Err(opal_core::error::Error::Model("boom".into()))
    }
}

/// A model that won't load is not the photos' fault: they stay waiting for the next run, the rest of indexing
/// still finishes, and the run reports the model's error so the app can say what's wrong.
#[test]
fn text_model_error_leaves_items_waiting_and_finishes_the_rest() {
    let (_d, store, ocr, _) = library();
    let e = run(&store, &ocr, &Broken, &CancelToken::new(), None).unwrap_err();
    assert!(e.to_string().contains("boom"), "{e}");
    assert!(store.failures().unwrap().is_empty(), "{:?}", store.failures().unwrap());
    assert_eq!(store.pending(Stage::TextEmbed, "broken", 100).unwrap().len(), 5);
    assert!(store.pending(Stage::ImageEmbed, "fake-image", 100).unwrap().is_empty(), "image search still indexed");
}

struct NoVision;
impl opal_core::embed::ImageEmbedder for NoVision {
    fn model_id(&self) -> &str {
        "no-vision"
    }
    fn dim(&self) -> usize {
        16
    }
    fn embed_images(&self, paths: &[&Path]) -> Vec<Result<Vec<f32>>> {
        paths.iter().map(|_| Err(opal_core::error::Error::Model("Operation not permitted".into()))).collect()
    }
}

#[test]
fn image_model_error_leaves_photos_waiting() {
    let (_d, store, ocr, _) = library();
    let t = Tier1 { store: &store, ocr: &ocr, text: &FakeTextEmbedder { dim: 16 }, image: &NoVision, faces: None, gate: &|| opal_core::jobs::Gate::Go };
    let e = t.run(&CancelToken::new(), &|_| {}).unwrap_err();
    assert!(e.to_string().contains("Operation not permitted"), "{e}");
    assert!(store.failures().unwrap().is_empty(), "not 10 failed photos");
    assert_eq!(store.pending(Stage::ImageEmbed, "no-vision", 100).unwrap().len(), 10);
    assert!(store.pending(Stage::TextEmbed, "fake-text", 100).unwrap().is_empty());
}

#[test]
fn text_search_is_ready_before_image_embedding() {
    let (_d, store, ocr, _) = library();
    let image = FakeImageEmbedder { dim: 16 };
    let text = FakeTextEmbedder { dim: 16 };
    let order = std::sync::Mutex::new(Vec::<Stage>::new());
    Tier1 { store: &store, ocr: &ocr, text: &text, image: &image, faces: None, gate: &|| opal_core::jobs::Gate::Go }
        .run(&CancelToken::new(), &|p| {
            let mut o = order.lock().unwrap();
            if o.last() != Some(&p.stage) {
                o.push(p.stage);
            }
        })
        .unwrap();
    assert_eq!(*order.lock().unwrap(), vec![Stage::Ocr, Stage::TextEmbed, Stage::ImageEmbed]);
}

#[test]
fn file_gone_mid_index_stays_pending_not_failed() {
    let (_d, store, mut ocr, paths) = library();
    let bytes = std::fs::read(&paths[1]).unwrap();
    std::fs::remove_file(&paths[1]).unwrap(); // drive unplugged after scan
    ocr.0.insert(paths[1].clone(), None);
    let s = run(&store, &ocr, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(s.failed, 0, "{:?}", store.failures().unwrap());
    std::fs::write(&paths[1], bytes).unwrap(); // replugged
    ocr.0.remove(&paths[1]);
    let s = run(&store, &ocr, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!((s.ocr, s.image_embedded, s.failed), (1, 1, 0));
}

#[test]
fn tier1_waits_while_gated() {
    use opal_core::jobs::Gate;
    let (_d, store, ocr, _) = library();
    let (text, image) = (FakeTextEmbedder { dim: 16 }, FakeImageEmbedder { dim: 16 });
    let calls = AtomicUsize::new(0);
    let gate = || if calls.fetch_add(1, Ordering::SeqCst) < 2 { Gate::Wait("x") } else { Gate::Go };
    let paused = std::sync::Mutex::new(Vec::new());
    let s = Tier1 { store: &store, ocr: &ocr, text: &text, image: &image, faces: None, gate: &gate }
        .run(&CancelToken::new(), &|p| paused.lock().unwrap().push((p.paused, p.done)))
        .unwrap();
    let paused = paused.into_inner().unwrap();
    let last = paused.iter().rposition(|p| p.0 == Some("x")).expect("reported the wait");
    // The wait is cleared as soon as the gate opens, before the batch runs (a model load can take minutes).
    assert_eq!(paused.get(last + 1), Some(&(None, paused[last].1)));
    assert_eq!((s.ocr, s.image_embedded), (10, 10));
}

/// Reads like `FakeOcr` but reports a fallback engine, as Apple Vision does when its accurate model fails.
struct Degraded<'a>(&'a FakeOcr);
impl Ocr for Degraded<'_> {
    fn degraded(&self) -> bool {
        true
    }
    /// Same primary id as `Counting`, so only the recorded fallback engine can make the second run redo work.
    fn engine_id(&self) -> &str {
        "counting"
    }
    fn recognize(&self, p: &Path) -> Result<OcrText> {
        let mut t = self.0.recognize(p)?;
        t.engine = Some("counting-fast");
        Ok(t)
    }
}

#[test]
fn fallback_ocr_is_redone_when_primary_engine_works_again() {
    let (_d, store, ocr, _) = library();
    let s = run(&store, &Degraded(&ocr), &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(s.ocr, 10); // searchable right away with the fallback text
    let counting = Counting(&ocr, AtomicUsize::new(0));
    run(&store, &counting, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(counting.1.load(Ordering::SeqCst), 10);
}

/// Counts calls but, like Vision after its accurate model failed, reports itself degraded.
struct DegradedCounting<'a>(&'a FakeOcr, AtomicUsize);
impl Ocr for DegradedCounting<'_> {
    fn engine_id(&self) -> &str {
        "counting"
    }
    fn degraded(&self) -> bool {
        true
    }
    fn recognize(&self, p: &Path) -> Result<OcrText> {
        self.1.fetch_add(1, Ordering::SeqCst);
        let mut t = self.0.recognize(p)?;
        t.engine = Some("counting-fast");
        Ok(t)
    }
}

#[test]
fn degraded_ocr_does_not_redo_fallback_text() {
    let (_d, store, ocr, _) = library();
    run(&store, &DegradedCounting(&ocr, AtomicUsize::new(0)), &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    let again = DegradedCounting(&ocr, AtomicUsize::new(0));
    run(&store, &again, &FakeTextEmbedder { dim: 16 }, &CancelToken::new(), None).unwrap();
    assert_eq!(again.1.load(Ordering::SeqCst), 0);
}

/// Fails if asked to read anything: stands for a text model that must not load.
struct Untouchable;
impl TextEmbedder for Untouchable {
    fn model_id(&self) -> &str {
        "untouchable"
    }
    fn dim(&self) -> usize {
        16
    }
    fn embed_documents(&self, _: &[&str]) -> Result<Vec<Vec<f32>>> {
        panic!("the text model was asked to read")
    }
    fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
        panic!("the text model was asked to read")
    }
}

#[test]
fn photos_without_words_never_wake_the_text_model() {
    let (_d, store, _, _) = library();
    let image = FakeImageEmbedder { dim: 16 };
    let no_words = FakeOcr(HashMap::new());
    let stats = Tier1 { store: &store, ocr: &no_words, text: &Untouchable, image: &image, faces: None, gate: &|| opal_core::jobs::Gate::Go }
        .run(&CancelToken::new(), &|_| {})
        .unwrap();
    assert_eq!(stats.text_embedded, 0);
    assert!(store.pending(Stage::TextEmbed, "untouchable", 10).unwrap().is_empty());
}

/// The fake image model under another name.
struct Bigger(FakeImageEmbedder);
impl opal_core::embed::ImageEmbedder for Bigger {
    fn model_id(&self) -> &str {
        "bigger"
    }
    fn dim(&self) -> usize {
        self.0.dim
    }
    fn embed_images(&self, paths: &[&Path]) -> Vec<Result<Vec<f32>>> {
        self.0.embed_images(paths)
    }
}

#[test]
fn switching_models_keeps_the_old_one_searching_until_the_new_one_has_seen_everything() {
    use opal_core::types::VecKind;
    let (_d, store, ocr, _) = library();
    let text = FakeTextEmbedder { dim: 16 };
    run(&store, &ocr, &text, &CancelToken::new(), None).unwrap();
    let hashes = store.visible_hashes().unwrap();
    let bigger = Bigger(FakeImageEmbedder { dim: 16 });
    let gate = || opal_core::jobs::Gate::Go;
    let t = Tier1 { store: &store, ocr: &ocr, text: &text, image: &bigger, faces: None, gate: &gate };

    // Stopped half way: the old model is untouched, and what the new one did is kept.
    let stop = CancelToken::new();
    let first = |p: opal_core::jobs::Progress| if p.done > 0 { stop.cancel() };
    assert!(t.run_next(&stop, &first).is_err());
    let left = store.pending(Stage::ImageNext, "bigger", 100).unwrap().len();
    assert!(left > 0 && left < hashes.len(), "{left} left");
    assert!(store.pending(Stage::ImageEmbed, "fake-image", 100).unwrap().is_empty());
    assert_eq!(store.stats("fake-text", "fake-image").unwrap().image_done, hashes.len());
    store.purge_orphans(0).unwrap();
    assert!(hashes.iter().any(|h| store.vector(VecKind::Image, "bigger", h).unwrap().is_some()), "cleanup keeps work under way");

    // Finished: the new model takes over and the old one's vectors go.
    let s = t.run_next(&CancelToken::new(), &|_| {}).unwrap();
    assert_eq!(s.image_embedded, left);
    assert!(store.pending(Stage::ImageEmbed, "bigger", 100).unwrap().is_empty());
    assert_eq!(store.stats("fake-text", "bigger").unwrap().image_done, hashes.len());
    store.purge_orphans(0).unwrap();
    assert!(hashes.iter().all(|h| store.vector(VecKind::Image, "fake-image", h).unwrap().is_none()));
}
