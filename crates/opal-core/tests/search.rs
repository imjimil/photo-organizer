mod common;
use std::collections::HashMap;
use std::time::Instant;

use common::write_png;
use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::jobs::Tier1;
use opal_core::library::{scan_source, CancelToken};
use opal_core::models::Ranking;
use opal_core::ocr::FakeOcr;
use opal_core::search::{parse, rrf, Hit, SearchEngine, Tuning};
use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, VecKind};

/// The fake models have no measured floors, like a folder of custom ones.
const PLAIN: Ranking = Ranking { words_floor: None, mood_floor: None };

struct Lib {
    _dir: tempfile::TempDir,
    store: Store,
    text: FakeTextEmbedder,
    image: FakeImageEmbedder,
}

impl Lib {
    fn new(files: &[(&str, Option<&str>)]) -> Lib {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("lib");
        let mut ocr = HashMap::new();
        for (i, (rel, text)) in files.iter().enumerate() {
            let p = root.join(rel);
            write_png(&p, 4, 4, i as u8);
            ocr.insert(p, text.map(|t| t.to_string()).or(Some(String::new())));
        }
        Lib::index(dir, &root, ocr)
    }

    /// Scans and indexes `root` (files already written) with fake models.
    fn index(dir: tempfile::TempDir, root: &std::path::Path, ocr: HashMap<std::path::PathBuf, Option<String>>) -> Lib {
        let store = Store::open_in_memory().unwrap();
        store.add_source("lib", root).unwrap();
        let src = store.list_sources().unwrap().remove(0);
        scan_source(&store, &src, &dir.path().join("t"), &CancelToken::new()).unwrap();
        let (text, image) = (FakeTextEmbedder { dim: 64 }, FakeImageEmbedder { dim: 64 });
        Tier1 { store: &store, ocr: &FakeOcr(ocr), text: &text, image: &image, faces: None, gate: &|| opal_core::jobs::Gate::Go }.run(&CancelToken::new(), &|_| {}).unwrap();
        Lib { _dir: dir, store, text, image }
    }

    fn search(&self, q: &str) -> Vec<String> {
        let tuning = Tuning::load(&self.store, &self.text, &self.image, PLAIN).unwrap();
        let engine = SearchEngine { store: &self.store, text: &self.text, image_text: &self.image, tuning: &tuning };
        engine.search(&parse(q), 20).unwrap().into_iter().map(|h| h.rel_path).collect()
    }
}

fn corpus() -> Lib {
    Lib::new(&[
        ("grief/mother.png", Some("I lost my mother in spring and the grief stays")),
        ("grief/sun.png", Some("the sun will rise again, hope remains")),
        ("misc/pizza.png", Some("best pizza recipe in town")),
        ("misc/sunset_mood.png", None),
        ("archive/old.png", Some("an old quote about hope")),
    ])
}

#[test]
fn rrf_matches_hand_computed() {
    let (a, b, c) = (ContentHash("a".into()), ContentHash("b".into()), ContentHash("c".into()));
    let fused = rrf(&[(1.0, vec![a.clone(), b.clone()]), (1.0, vec![b.clone(), c])], 60.0);
    assert_eq!(fused[0].0, b);
    assert!((fused[0].1 - (1.0 / 62.0 + 1.0 / 61.0)).abs() < 1e-6);
}

#[test]
fn exact_phrase_ranks_first() {
    let lib = corpus();
    let tuning = Tuning::load(&lib.store, &lib.text, &lib.image, PLAIN).unwrap();
    let engine = SearchEngine { store: &lib.store, text: &lib.text, image_text: &lib.image, tuning: &tuning };
    let hits = engine.search(&parse("\"sun will rise\" hope"), 20).unwrap();
    assert_eq!(hits[0].rel_path, "grief/sun.png");
    assert!(hits[0].kinds.exact);
}

#[test]
fn meaning_query_uses_text_vectors() {
    assert_eq!(corpus().search("mother lost")[0], "grief/mother.png");
}

#[test]
fn text_free_image_found_by_image_vectors() {
    assert!(corpus().search("sunset mood").contains(&"misc/sunset_mood.png".to_string()));
}

#[test]
fn filters_apply() {
    let lib = corpus();
    assert!(lib.search("hope in:grief").iter().all(|r| r.starts_with("grief/")));
    assert!(lib.search("hope -in:archive").iter().all(|r| !r.starts_with("archive/")));
    assert!(!lib.search("hope -sun").contains(&"grief/sun.png".to_string()));
    assert!(!lib.search("sunset mood has:text").contains(&"misc/sunset_mood.png".to_string()));
    assert!(lib.search("hope before:2000-01-01").is_empty());
}

#[test]
fn filter_only_lists_recent() {
    assert_eq!(corpus().search("in:misc").len(), 2);
}

#[test]
fn offline_source_excluded() {
    let lib = corpus();
    let src = lib.store.list_sources().unwrap().remove(0);
    lib.store.set_source_online(&src.id, false).unwrap();
    assert!(lib.search("hope").is_empty());
}

#[test]
#[ignore = "perf; run with --release"]
fn latency_under_budget() {
    let store = Store::open_in_memory().unwrap();
    let src = store.add_source("lib", std::path::Path::new("/lib")).unwrap();
    let (text, image) = (FakeTextEmbedder { dim: 256 }, FakeImageEmbedder { dim: 256 });
    store.ensure_vec_table(VecKind::TextQuote, "fake-text", 256).unwrap();
    store.ensure_vec_table(VecKind::Image, "fake-image", 256).unwrap();
    let words = ["hope", "grief", "mother", "sun", "rain", "home", "brother", "love", "god", "words"];
    for i in 0..10_000usize {
        let t = format!("quote {} about {} and {}", i, words[i % 10], words[(i / 10) % 10]);
        let h = ContentHash::from_bytes(t.as_bytes());
        store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: format!("{i}.png"), content_hash: h.clone(), size: 1, mtime: 1, width: None, height: None }).unwrap();
        store.put_ocr(&h, "fake", &t).unwrap();
        store.put_vector(VecKind::TextQuote, "fake-text", &h, &opal_core::embed::TextEmbedder::embed_query(&text, &t).unwrap()).unwrap();
        store.put_vector(VecKind::Image, "fake-image", &h, &opal_core::embed::TextEmbedder::embed_query(&text, &t).unwrap()).unwrap();
    }
    let tuning = Tuning::load(&store, &text, &image, PLAIN).unwrap();
    let engine = SearchEngine { store: &store, text: &text, image_text: &image, tuning: &tuning };
    let mut times: Vec<f64> = (0..50)
        .map(|i| {
            let t = Instant::now();
            engine.search(&parse(&format!("{} feelings", words[i % 10])), 48).unwrap();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("p95 {:.1} ms", times[47]);
    assert!(times[47] < 150.0);
}

#[test]
fn filters_do_not_starve_when_matches_rank_low() {
    let mut files: Vec<(String, Option<&str>)> = (0..250).map(|i| (format!("main/m{i}.png"), Some("hope"))).collect();
    for i in 0..3 {
        files.push((format!("rare/r{i}.png"), Some("hope among many other unrelated words here today")));
    }
    let refs: Vec<(&str, Option<&str>)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let lib = Lib::new(&refs);
    assert_eq!(lib.search("hope in:rare").len(), 3);
}

#[test]
fn date_filters_use_when_the_photo_was_taken() {
    let lib = Lib::new(&[("Screenshot 2019-03-04 at 10.00.00.png", Some("hello")), ("plain.png", Some("hello"))]);
    assert_eq!(lib.search("after:2019-03-01 before:2019-03-10"), ["Screenshot 2019-03-04 at 10.00.00.png"]);
    assert_eq!(lib.search("hello during:2019"), ["Screenshot 2019-03-04 at 10.00.00.png"]);
}

#[test]
fn plain_language_filters_kind_and_camera() {
    use common::{ascii, write_jpeg_with_exif};
    use exif::Tag;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clip.mp4"), root.join("clip.mp4")).unwrap();
    write_png(&root.join("Screenshot_20240501-101233.png"), 8, 8, 1);
    write_jpeg_with_exif(&root.join("street.jpg"), 8, 8, &[ascii(Tag::Make, "FUJIFILM"), ascii(Tag::Model, "X100V")]);
    write_png(&root.join("drawing.png"), 8, 8, 2);
    let ocr = ["Screenshot_20240501-101233.png", "street.jpg", "drawing.png"].iter().map(|n| (root.join(n), Some(String::new()))).collect();
    let lib = Lib::index(dir, &root, ocr);
    let sorted = |q: &str| {
        let mut v = lib.search(q);
        v.sort();
        v
    };
    assert_eq!(sorted("videos"), ["clip.mp4"]);
    assert_eq!(sorted("screenshots"), ["Screenshot_20240501-101233.png"]);
    assert_eq!(sorted("taken with the x100v"), ["street.jpg"]);
    assert_eq!(sorted("photos"), ["Screenshot_20240501-101233.png", "drawing.png", "street.jpg"]);
    assert_eq!(sorted("videos from 2022"), ["clip.mp4"]);
    assert!(sorted("videos from 2021").is_empty());
}

#[test]
fn indexing_keeps_line_boxes() {
    let lib = Lib::new(&[("quote.png", Some("hope remains"))]);
    let h = lib.store.recent_images(1).unwrap().remove(0).file.content_hash;
    assert!(lib.store.ocr_lines(&h).unwrap().is_some(), "boxes stored with the text");
}

#[test]
fn line_boxes_for_older_photos_are_read_on_first_view() {
    use opal_core::ocr::{lines_for, FakeOcr};
    let lib = Lib::new(&[("quote.png", Some("hope remains"))]);
    let row = lib.store.recent_images(1).unwrap().remove(0);
    let h = row.file.content_hash.clone();
    lib.store.put_ocr(&h, "fake", "older text").unwrap(); // indexed before boxes existed: lines unknown
    assert_eq!(lib.store.ocr_lines(&h).unwrap(), None);
    let same = FakeOcr([(row.abs_path.clone(), Some("older text".to_string()))].into());
    lines_for(&lib.store, &same, &h, &row.abs_path).unwrap();
    assert!(lib.store.ocr_lines(&h).unwrap().is_some(), "read once, then kept");

    // Words that no longer match what search knows are shown but not stored.
    lib.store.put_ocr(&h, "fake", "other").unwrap();
    lines_for(&lib.store, &same, &h, &row.abs_path).unwrap();
    assert_eq!(lib.store.ocr_lines(&h).unwrap(), None);
    // No words at all: nothing to read, the engine is not asked.
    lib.store.put_ocr(&h, "fake", "").unwrap();
    let failing = FakeOcr([(row.abs_path.clone(), None)].into());
    assert!(lines_for(&lib.store, &failing, &h, &row.abs_path).unwrap().is_empty());
}

#[test]
fn ratings_and_flags_filter_results() {
    use opal_core::store::Flag;
    let lib = Lib::new(&[("a.png", Some("sun")), ("b.png", Some("sun")), ("c.png", Some("sun"))]);
    let hash = |name: &str| lib.store.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == name).unwrap().file.content_hash;
    lib.store.set_rating(&[hash("a.png")], 5).unwrap();
    lib.store.set_rating(&[hash("b.png")], 3).unwrap();
    lib.store.set_flag(&[hash("c.png")], Flag::Reject).unwrap();
    let mut three = lib.search("3 stars");
    three.sort();
    assert_eq!(three, ["a.png", "b.png"]);
    assert_eq!(lib.search("5 stars"), ["a.png"]);
    assert_eq!(lib.search("rejected"), ["c.png"]);
    assert_eq!(lib.search("\"sun\" flag:reject"), ["c.png"]);
}

#[test]
fn tags_filter_results() {
    let lib = Lib::new(&[("a.png", Some("sun")), ("b.png", Some("sun"))]);
    let a = lib.store.recent_images(10).unwrap().into_iter().find(|r| r.file.rel_path == "a.png").unwrap().file.content_hash;
    lib.store.add_tags(&[a], &["Beach"]).unwrap();
    assert_eq!(lib.search("#beach"), ["a.png"]);
    assert_eq!(lib.search("\"sun\" tag:BEACH"), ["a.png"]);
}

#[test]
fn places_filter_by_where_photos_were_taken() {
    use common::{ascii, rational, write_jpeg_with_exif};
    use exif::Tag;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    let gps = |lat: (u32, u32, u32), ns: &str, lon: (u32, u32, u32), ew: &str| {
        vec![
            ascii(Tag::GPSLatitudeRef, ns),
            rational(Tag::GPSLatitude, &[(lat.0, 1), (lat.1, 1), (lat.2, 1)]),
            ascii(Tag::GPSLongitudeRef, ew),
            rational(Tag::GPSLongitude, &[(lon.0, 1), (lon.1, 1), (lon.2, 1)]),
        ]
    };
    write_jpeg_with_exif(&root.join("eiffel.jpg"), 8, 8, &gps((48, 51, 30), "N", (2, 17, 40), "E"));
    write_jpeg_with_exif(&root.join("opera.jpg"), 8, 8, &gps((33, 51, 25), "S", (151, 12, 55), "E"));
    write_png(&root.join("nowhere.png"), 8, 8, 3);
    let ocr = ["eiffel.jpg", "opera.jpg", "nowhere.png"].iter().map(|n| (root.join(n), Some(String::new()))).collect();
    let lib = Lib::index(dir, &root, ocr);
    assert_eq!(lib.search("in paris"), ["eiffel.jpg"]);
    assert_eq!(lib.search("from france"), ["eiffel.jpg"]);
    assert_eq!(lib.search("in australia"), ["opera.jpg"]);
    assert!(lib.search("in japan").is_empty());
}

/// Reads "sad" things along one axis and everything else along another, so a test chooses every cosine.
struct Axes;

impl Axes {
    fn read(q: &str) -> Vec<f32> {
        match q {
            "sunset after a sad day" => vec![0.8, 0.6, 0.0, 0.0],
            q if q.contains("sadness") || q.contains("sorrowful") => vec![0.0, 1.0, 0.0, 0.0],
            q if opal_core::search::mood::MOODS.iter().any(|m| m.look == q || m.words == q) => vec![0.0, 0.0, 1.0, 0.0],
            _ => vec![1.0, 0.0, 0.0, 0.0],
        }
    }
}

impl opal_core::embed::TextEmbedder for Axes {
    fn model_id(&self) -> &str {
        "txt"
    }
    fn dim(&self) -> usize {
        4
    }
    fn embed_documents(&self, texts: &[&str]) -> opal_core::error::Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| Axes::read(t)).collect())
    }
    fn embed_query(&self, q: &str) -> opal_core::error::Result<Vec<f32>> {
        Ok(Axes::read(q))
    }
}

impl opal_core::embed::ImageTextEmbedder for Axes {
    fn model_id(&self) -> &str {
        "img"
    }
    fn dim(&self) -> usize {
        4
    }
    fn embed_text(&self, q: &str) -> opal_core::error::Result<Vec<f32>> {
        Ok(Axes::read(q))
    }
}

/// A library whose photos have chosen vectors: `[what was asked, sadness]` cosines, for the look and the words.
struct Chosen {
    store: Store,
    src: opal_core::types::SourceId,
}

impl Chosen {
    /// `n` ordinary photos, `p0`, `p1`, …, with looks that barely differ and no words.
    fn new(n: usize) -> Chosen {
        let (store, src) = common::store_with_source(std::path::Path::new("/lib"));
        store.ensure_vec_table(VecKind::Image, "img", 4).unwrap();
        store.ensure_vec_table(VecKind::TextQuote, "txt", 4).unwrap();
        let c = Chosen { store, src };
        for i in 0..n {
            c.add(&format!("p{i}"), Some([0.01 * (i % 5) as f32, 0.01 * (i % 7) as f32]), None);
        }
        c
    }

    fn add(&self, name: &str, look: Option<[f32; 2]>, words: Option<(&str, [f32; 2])>) {
        let h = common::seed(&self.store, &self.src, name, name.as_bytes());
        let unit = |[a, b]: [f32; 2]| vec![a, b, 0.0, (1.0 - a * a - b * b).sqrt()];
        if let Some(l) = look {
            self.store.put_vector(VecKind::Image, "img", &h, &unit(l)).unwrap();
        }
        self.store.put_ocr(&h, "fake", words.map_or("", |w| w.0)).unwrap();
        if let Some((_, w)) = words {
            self.store.put_vector(VecKind::TextQuote, "txt", &h, &unit(w)).unwrap();
        }
    }

    fn search(&self, q: &str, limit: usize) -> Vec<Hit> {
        let ranking = Ranking { words_floor: Some(0.25), mood_floor: Some(0.42) };
        let tuning = Tuning::load(&self.store, &Axes, &Axes, ranking).unwrap();
        SearchEngine { store: &self.store, text: &Axes, image_text: &Axes, tuning: &tuning }.search(&parse(q), limit).unwrap()
    }
}

const QUOTE: &str = "twenty words that say something about grief and how the house stays quiet long after everyone else has gone back home";

fn place(hits: &[Hit], name: &str) -> usize {
    hits.iter().position(|h| h.rel_path == name).unwrap_or_else(|| panic!("{name} not found"))
}

#[test]
fn a_sign_does_not_outrank_the_thing_itself() {
    let lib = Chosen::new(60);
    lib.add("cat", Some([0.3, 0.0]), None);
    lib.add("sign", Some([0.0, 0.0]), Some(("MY DOG", [1.0, 0.0])));
    let hits = lib.search("something furry", 100);
    assert_eq!(hits[0].rel_path, "cat");
    assert!(hits[0].strong && hits[0].kinds.image_vec);
    assert!(hits.iter().all(|h| h.rel_path != "sign" || (!h.strong && !h.kinds.text_vec)));
}

#[test]
fn a_sign_that_says_the_word_is_found() {
    let lib = Chosen::new(60);
    lib.add("sign", Some([-0.3, 0.0]), Some(("STARBUCKS", [0.0, 0.0]))); // looks less like the query than most

    lib.add("half", Some([0.02, 0.0]), Some(("COFFEE", [0.0, 0.0])));
    let hits = lib.search("starbucks", 100);
    assert_eq!(hits[0].rel_path, "sign");
    assert!(hits[0].strong && hits[0].kinds.fts);
    assert!(!lib.search("starbucks coffee", 100)[0].strong, "every word has to be there");
}

#[test]
fn a_quote_is_found_by_its_meaning() {
    let lib = Chosen::new(60);
    lib.add("quote", Some([0.02, 0.0]), Some((QUOTE, [0.6, 0.0])));
    let hits = lib.search("missing people", 100);
    assert_eq!(hits[0].rel_path, "quote");
    assert!(hits[0].kinds.text_vec && !hits[0].kinds.exact);
}

#[test]
fn a_mood_lifts_what_feels_like_it() {
    let lib = Chosen::new(60);
    lib.add("sunset", Some([0.2, 0.0]), None);
    lib.add("sad sunset", Some([0.2, 0.2]), None);
    lib.add("sad quote", Some([0.02, 0.02]), Some((QUOTE, [0.2, 0.7])));
    let hits = lib.search("sunset after a sad day", 100);
    assert_eq!(hits[0].rel_path, "sad sunset");
    assert!(hits[0].kinds.mood);
    let sunset = &hits[place(&hits, "sunset")];
    assert!(!sunset.kinds.mood);
    assert!(place(&hits, "sad quote") < hits.iter().position(|h| h.rel_path.starts_with('p')).unwrap_or(hits.len()));
    assert!(lib.search("sunset", 100).iter().all(|h| !h.kinds.mood), "a plain search has no mood");
}

#[test]
fn photos_without_a_look_yet_are_found_by_their_words() {
    let lib = Chosen::new(60);
    lib.add("new", None, Some((QUOTE, [0.7, 0.0])));
    let hits = lib.search("missing people", 100);
    assert_eq!(hits[0].rel_path, "new");
    assert!(hits[0].score.is_finite());
}

#[test]
fn filters_do_not_starve_results() {
    let lib = Chosen::new(260);
    for i in 0..40 {
        lib.add(&format!("keep/k{i}"), Some([-0.5, 0.0]), None);
    }
    let hits = lib.search("sunset in:keep", 20);
    assert_eq!(hits.len(), 12, "nothing there is a sunset: the closest dozen");
    assert!(hits.iter().all(|h| h.rel_path.starts_with("keep/")));
}

#[test]
fn what_has_nothing_to_do_with_the_search_is_not_a_weaker_match() {
    let lib = Chosen::new(300);
    for i in 0..15 {
        lib.add(&format!("sunset{i}"), Some([0.4, 0.0]), None);
    }
    let hits = lib.search("sunset", 200);
    assert_eq!(hits.len(), 15);
    assert!(hits.iter().all(|h| h.strong));
}

#[test]
fn a_library_of_one_photo_is_searched() {
    let lib = Chosen::new(0);
    assert!(lib.search("sunset", 10).is_empty());
    lib.add("only", Some([0.2, 0.0]), None);
    let hits = lib.search("sunset", 10);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].score.is_finite());
}

#[test]
fn photos_indexed_after_the_first_search_are_found_too() {
    let lib = Chosen::new(60);
    assert_ne!(lib.search("sunset", 100)[0].rel_path, "later"); // search has now read the library into memory
    lib.add("later", Some([0.4, 0.0]), None);
    assert_eq!(lib.search("sunset", 100)[0].rel_path, "later");
    lib.add("later", Some([-0.4, 0.0]), None); // looked at again, after an edit
    assert!(lib.search("sunset", 100).iter().all(|h| h.rel_path != "later"));
}

#[test]
fn words_that_changed_stop_counting() {
    let lib = Chosen::new(60);
    lib.add("quote", Some([0.02, 0.0]), Some((QUOTE, [0.7, 0.0])));
    assert!(lib.search("missing people", 100)[0].kinds.text_vec);
    let h = ContentHash::from_bytes(b"quote");
    lib.store.put_ocr(&h, "fake", "").unwrap();
    assert!(lib.search("missing people", 100).iter().all(|h| !h.kinds.text_vec));
}

#[test]
fn punctuation_does_not_hide_a_sign() {
    let lib = Chosen::new(60);
    lib.add("sign", Some([0.0, 0.0]), Some(("DON’T PANIC", [0.0, 0.0])));
    for q in ["panic", "panic!", "don't panic", "don’t panic"] {
        let hits = lib.search(q, 100);
        assert!(hits[0].rel_path == "sign" && hits[0].strong, "{q}");
    }
}

#[test]
fn a_filter_reaches_the_lowest_ranked_photos() {
    let lib = Chosen::new(1500);
    for i in 0..40 {
        lib.add(&format!("keep/k{i}"), Some([-0.5, 0.0]), None);
    }
    let hits = lib.search("sunset in:keep", 20);
    assert_eq!(hits.len(), 12);
    assert!(hits.iter().all(|h| h.rel_path.starts_with("keep/")));
}

#[test]
fn searching_while_indexing_never_locks_up() {
    use std::sync::{mpsc, Arc};
    use std::time::Duration;
    let lib = Chosen::new(1500);
    lib.add("quote", Some([0.02, 0.0]), Some((QUOTE, [0.6, 0.0])));
    lib.search("sunset", 10);
    let store = Arc::new(lib.store);
    let (done, finished) = mpsc::channel();
    let until = Instant::now() + Duration::from_secs(2);
    let (s, d) = (store.clone(), done.clone());
    std::thread::spawn(move || {
        let h = ContentHash::from_bytes(b"p1");
        while Instant::now() < until {
            s.put_vector(VecKind::Image, "img", &h, &[0.0, 0.0, 0.0, 1.0]).unwrap();
        }
        d.send(()).unwrap();
    });
    std::thread::spawn(move || {
        let tuning = Tuning::load(&store, &Axes, &Axes, PLAIN).unwrap();
        while Instant::now() < until {
            SearchEngine { store: &store, text: &Axes, image_text: &Axes, tuning: &tuning }.search(&parse("sunset"), 1).unwrap();
        }
        done.send(()).unwrap();
    });
    for _ in 0..2 {
        finished.recv_timeout(Duration::from_secs(20)).expect("search and indexing wait for each other");
    }
}
