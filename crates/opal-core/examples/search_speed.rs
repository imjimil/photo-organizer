//! How long a search takes in a big library, without the models: random vectors, the shipped sizes.
//! Usage: cargo run --release -p opal-core --example search_speed [photos]
use std::time::Instant;

use opal_core::embed::{ImageTextEmbedder, TextEmbedder};
use opal_core::error::Result;
use opal_core::models::Ranking;
use opal_core::search::mood::MOODS;
use opal_core::search::{parse, SearchEngine, Tuning};
use opal_core::store::{ImageFile, Store};
use opal_core::types::{ContentHash, VecKind};

/// A unit vector that is always the same for the same seed.
fn random(mut seed: u64, dim: usize) -> Vec<f32> {
    let v: Vec<f32> = (0..dim)
        .map(|_| {
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (seed ^ (seed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32 - 0.5
        })
        .collect();
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    v.into_iter().map(|x| x / n).collect()
}

struct Model(&'static str, usize);

impl Model {
    /// "mood N" is exactly halfway between three moods, so it reads as all three.
    fn read(&self, q: &str) -> Vec<f32> {
        let seed = |t: &str| t.bytes().fold(7u64, |h, b| h.wrapping_mul(1_099_511_628_211) ^ u64::from(b));
        let Some(n) = q.strip_prefix("mood ").and_then(|n| n.parse::<usize>().ok()) else { return random(seed(q), self.1) };
        let near: Vec<Vec<f32>> = (0..3).map(|i| random(seed(MOODS[(n + i) % MOODS.len()].words), self.1)).collect();
        let v: Vec<f32> = (0..self.1).map(|d| near.iter().map(|m| m[d]).sum()).collect();
        let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.into_iter().map(|x| x / len).collect()
    }
}

impl TextEmbedder for Model {
    fn model_id(&self) -> &str {
        self.0
    }
    fn dim(&self) -> usize {
        self.1
    }
    fn embed_documents(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.read(t)).collect())
    }
    fn embed_query(&self, q: &str) -> Result<Vec<f32>> {
        Ok(self.read(q))
    }
}

impl ImageTextEmbedder for Model {
    fn model_id(&self) -> &str {
        self.0
    }
    fn dim(&self) -> usize {
        self.1
    }
    fn embed_text(&self, q: &str) -> Result<Vec<f32>> {
        Ok(self.read(q))
    }
}

fn main() -> Result<()> {
    let photos: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(100_000);
    let file = std::env::temp_dir().join("opal-search-speed.db");
    let made = file.exists(); // kept between runs: filling it takes ten minutes at 100,000
    let store = Store::open(&file)?;
    let src = store.add_source("lib", std::path::Path::new("/lib"))?;
    let (text, look) = (Model("txt", 768), Model("img", 1152));
    store.ensure_vec_table(VecKind::Image, "img", 1152)?;
    store.ensure_vec_table(VecKind::TextQuote, "txt", 768)?;
    for i in if made { 0..0 } else { 0..photos } {
        let h = ContentHash::from_bytes(&i.to_le_bytes());
        store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: format!("{}{i}.jpg", if i % 1000 == 0 { "rare/" } else { "" }), content_hash: h.clone(), size: 1, mtime: i as i64, width: Some(1), height: Some(1) })?;
        store.put_vector(VecKind::Image, "img", &h, &random(i as u64, 1152))?;
        // One in five has words, as in a library with screenshots and quotes.
        let words = if i % 5 == 0 { format!("a page of some twenty different words number {i} so that what it says is allowed to count when someone searches for it") } else { String::new() };
        store.put_ocr(&h, "fake", &words)?;
        if !words.is_empty() {
            store.put_vector(VecKind::TextQuote, "txt", &h, &random(!(i as u64), 768))?;
        }
    }
    let t = Instant::now();
    let tuning = Tuning::load(&store, &text, &look, Ranking { words_floor: Some(0.25), mood_floor: Some(0.42) })?;
    let engine = SearchEngine { store: &store, text: &text, image_text: &look, tuning: &tuning };
    engine.search(&parse("first"), 600)?;
    println!("{photos} photos; first search, reading the vectors: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    for (name, limit) in [("plain", 600), ("mood", 600), ("filter", 600)] {
        let mut ms = Vec::new();
        for i in 0..25 {
            let t = Instant::now();
            engine.search(&parse(&format!("{} {i}{}", if name == "mood" { "mood" } else { "sunrise" }, if name == "filter" { " in:rare" } else { "" })), limit)?;
            ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        ms.sort_by(f64::total_cmp);
        println!("{name:<6} p50 {:>4.0} ms  p95 {:>4.0} ms", ms[12], ms[23]);
    }
    println!("delete {} when done", file.display());
    Ok(())
}
