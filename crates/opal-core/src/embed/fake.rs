use std::path::Path;

use super::{normalize, ImageEmbedder, ImageTextEmbedder, TextEmbedder};
use crate::error::{Error, Result};
use crate::types::ContentHash;

fn bucket(word: &str, dim: usize) -> usize {
    let h = ContentHash::from_bytes(word.as_bytes()).0;
    usize::from_str_radix(&h[..8], 16).unwrap_or(0) % dim
}

/// Bag-of-words hashing embedder: texts sharing words get close vectors.
pub struct FakeTextEmbedder {
    pub dim: usize,
}

impl FakeTextEmbedder {
    fn embed(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0.0; self.dim];
        for w in text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            v[bucket(w, self.dim)] += 1.0;
        }
        v[0] += 1e-3; // never all-zero
        normalize(v)
    }
}

impl TextEmbedder for FakeTextEmbedder {
    fn model_id(&self) -> &str {
        "fake-text"
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_documents(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.embed(t)).collect())
    }
    fn embed_query(&self, q: &str) -> Result<Vec<f32>> {
        Ok(self.embed(q))
    }
}

/// Image vectors derived from file bytes; text queries hash like `FakeTextEmbedder`.
/// A file whose name contains a word maps that word's bucket, so `embed_text(word)` finds it.
pub struct FakeImageEmbedder {
    pub dim: usize,
}

impl ImageEmbedder for FakeImageEmbedder {
    fn model_id(&self) -> &str {
        "fake-image"
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_images(&self, paths: &[&Path]) -> Vec<Result<Vec<f32>>> {
        paths
            .iter()
            .map(|p| {
                let bytes = std::fs::read(p)?;
                if bytes.is_empty() {
                    return Err(Error::Image(format!("empty file {}", p.display())));
                }
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                Ok(FakeTextEmbedder { dim: self.dim }.embed(&stem.replace(['_', '-'], " ")))
            })
            .collect()
    }
}

impl ImageTextEmbedder for FakeImageEmbedder {
    fn model_id(&self) -> &str {
        "fake-image"
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_text(&self, q: &str) -> Result<Vec<f32>> {
        Ok(FakeTextEmbedder { dim: self.dim }.embed(q))
    }
}
