//! Model configuration (`eval/models.toml` format), loaders, and the pinned download manifest.

pub mod custom;
pub mod download;
mod manifest;

pub use manifest::{choose_pack, Pack, FACES, PACKS, TIER1};

use std::path::Path;

use serde::Deserialize;

use crate::embed::{ImageEmbedder, ImageTextEmbedder, OnnxTextEmbedder, SiglipText, SiglipVision, TextEmbedder};
use crate::error::{Error, Result};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Pooling {
    LastToken,
    Mean,
    Cls,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TextModelConfig {
    pub hf_repo: String,
    pub onnx_file: String,
    pub tokenizer_file: String,
    pub pooling: Pooling,
    pub dim: usize,
    pub max_tokens: usize,
    #[serde(default)]
    pub query_prefix: String,
    #[serde(default)]
    pub doc_prefix: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ImageModelConfig {
    pub hf_repo: String,
    pub vision_onnx: String,
    pub text_onnx: String,
    pub tokenizer_file: String,
    pub image_size: u32,
    pub dim: usize,
    #[serde(default = "default_text_max")]
    pub text_max_tokens: usize,
    #[serde(default)]
    pub lowercase_text: bool,
}

fn default_text_max() -> usize {
    64
}

/// Where this pack's text model starts to mean something, as cosine similarities. Models differ too much to share
/// them, so a folder of custom models may leave both out.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Ranking {
    /// A photo's words count above this. `None`: read from the library.
    #[serde(default)]
    pub words_floor: Option<f32>,
    /// A query has a mood above this. `None`: no moods.
    #[serde(default)]
    pub mood_floor: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModelConfig {
    pub text_embedder: TextModelConfig,
    pub image_embedder: ImageModelConfig,
    #[serde(default)]
    pub ranking: Ranking,
}

impl ModelConfig {
    pub fn load(path: &Path) -> Result<Self> {
        Self::from_toml(&std::fs::read_to_string(path)?).map_err(|e| Error::InvalidInput(format!("{}: {e}", path.display())))
    }

    pub fn from_toml(text: &str) -> Result<Self> {
        toml::from_str(text).map_err(|e| Error::InvalidInput(e.to_string()))
    }

    /// Id the text embedder stores its vectors under (no model load needed).
    pub fn text_model_id(&self) -> String {
        self.text_embedder.model_id()
    }

    /// Id both SigLIP towers report (no model load needed).
    pub fn image_model_id(&self) -> String {
        self.image_embedder.model_id()
    }
}

impl TextModelConfig {
    pub fn model_id(&self) -> String {
        format!("{}@{}", self.hf_repo, self.onnx_file)
    }
}

impl ImageModelConfig {
    pub fn model_id(&self) -> String {
        format!("{}@{}", self.hf_repo, self.vision_onnx)
    }
}

/// Model files live at `<models_dir>/<hf_repo>/<file>`.
pub fn load_text_embedder(cfg: &ModelConfig, models_dir: &Path) -> Result<Box<dyn TextEmbedder>> {
    let c = &cfg.text_embedder;
    Ok(Box::new(OnnxTextEmbedder::load(c, &models_dir.join(&c.hf_repo))?))
}

/// Image tower only (indexing).
pub fn load_image_embedder(cfg: &ModelConfig, models_dir: &Path) -> Result<Box<dyn ImageEmbedder>> {
    let c = &cfg.image_embedder;
    Ok(Box::new(SiglipVision::load(c, &models_dir.join(&c.hf_repo))?))
}

/// Text tower of the image model (search). Same `model_id` as [`load_image_embedder`].
pub fn load_image_text_embedder(cfg: &ModelConfig, models_dir: &Path) -> Result<Box<dyn ImageTextEmbedder>> {
    let c = &cfg.image_embedder;
    Ok(Box::new(SiglipText::load(c, &models_dir.join(&c.hf_repo))?))
}
