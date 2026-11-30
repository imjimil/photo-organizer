//! Diagnostic: image/text vectors from the configured SigLIP as JSON, for parity checks against Python.
//! `cargo run --release --example embed_probe -- <models.toml> <models_dir> <img>... -- <query>...`
use std::path::Path;

use opal_core::models::{load_image_embedder, load_image_text_embedder, ModelConfig};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cfg = ModelConfig::load(Path::new(&a[0])).unwrap();
    let m = load_image_embedder(&cfg, Path::new(&a[1])).unwrap();
    let t = load_image_text_embedder(&cfg, Path::new(&a[1])).unwrap();
    let split = a.iter().position(|s| s == "--").unwrap_or(a.len());
    let imgs: Vec<&Path> = a[2..split].iter().map(Path::new).collect();
    let iv: Vec<Vec<f32>> = m.embed_images(&imgs).into_iter().map(|r| r.unwrap()).collect();
    let tv: Vec<Vec<f32>> = a.get(split + 1..).unwrap_or_default().iter().map(|q| t.embed_text(q).unwrap()).collect();
    println!("{}", serde_json::json!({ "images": iv, "texts": tv }));
}
