//! Embedding models behind traits; ONNX Runtime implementations and deterministic fakes.

mod fake;
pub(crate) mod onnx;
mod siglip;
mod text_onnx;

use std::path::Path;

pub use fake::{FakeImageEmbedder, FakeTextEmbedder};
pub(crate) use siglip::{SiglipText, SiglipVision};
pub(crate) use text_onnx::OnnxTextEmbedder;

use crate::error::Result;

pub trait TextEmbedder: Send + Sync {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    /// L2-normalized document vectors, in input order.
    fn embed_documents(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;
    /// L2-normalized query vector (applies the model's query instruction).
    fn embed_query(&self, q: &str) -> Result<Vec<f32>>;
}

/// Image tower: only needed while indexing, so it is loaded separately from the text tower.
pub trait ImageEmbedder: Send + Sync {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    /// One result per path, so a bad file fails alone.
    fn embed_images(&self, paths: &[&Path]) -> Vec<Result<Vec<f32>>>;
}

/// Text tower of an image model, for searching images by description. Shares the image tower's `model_id`.
pub trait ImageTextEmbedder: Send + Sync {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    fn embed_text(&self, q: &str) -> Result<Vec<f32>>;
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (norm(a) * norm(b)).max(f32::EPSILON)
}

pub(crate) fn normalize(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::EPSILON);
    v.iter_mut().for_each(|x| *x /= n);
    v
}
