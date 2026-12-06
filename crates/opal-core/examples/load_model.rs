//! Diagnostic: peak memory / speed of loading the configured models through the real code path.
//! `/usr/bin/time -l cargo run --release --example load_model -- <models.toml> <models_dir> text|image`
use std::path::Path;

use opal_core::models::{load_image_embedder, load_text_embedder, ModelConfig};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cfg = ModelConfig::load(Path::new(&a[1])).unwrap();
    let t = std::time::Instant::now();
    match a[3].as_str() {
        "text" => drop(load_text_embedder(&cfg, Path::new(&a[2])).unwrap()),
        _ => drop(load_image_embedder(&cfg, Path::new(&a[2])).unwrap()),
    }
    println!("loaded {} in {:.1}s", a[3], t.elapsed().as_secs_f32());
}
