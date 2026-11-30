use std::path::Path;

use image::imageops::FilterType;
use ort::value::Tensor;
use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

use super::onnx::{model_err, output_index, OnnxSession};
use super::{normalize, ImageEmbedder, ImageTextEmbedder};
use crate::error::{Error, Result};
use crate::models::ImageModelConfig;

const BATCH: usize = 16;

fn model_id(cfg: &ImageModelConfig) -> String {
    format!("{}@{}", cfg.hf_repo, cfg.vision_onnx)
}

/// SigLIP image tower (~1.7 GB). Loaded only while the image stage of indexing runs.
pub(crate) struct SiglipVision {
    id: String,
    cfg: ImageModelConfig,
    vision: OnnxSession,
}

/// SigLIP text tower (~2.8 GB), for searching images by description.
pub(crate) struct SiglipText {
    id: String,
    cfg: ImageModelConfig,
    text: OnnxSession,
    tokenizer: Tokenizer,
}

impl SiglipText {
    pub fn load(cfg: &ImageModelConfig, dir: &Path) -> Result<Self> {
        let mut tokenizer = Tokenizer::from_file(dir.join(&cfg.tokenizer_file)).map_err(model_err)?;
        let pad_id = tokenizer.get_padding().map(|p| p.pad_id).unwrap_or(0);
        tokenizer.with_padding(Some(PaddingParams { strategy: PaddingStrategy::Fixed(cfg.text_max_tokens), pad_id, ..Default::default() }));
        tokenizer
            .with_truncation(Some(TruncationParams { max_length: cfg.text_max_tokens, ..Default::default() }))
            .map_err(model_err)?;
        Ok(Self { id: model_id(cfg), text: OnnxSession::load(&dir.join(&cfg.text_onnx))?, tokenizer, cfg: cfg.clone() })
    }
}

impl SiglipVision {
    pub fn load(cfg: &ImageModelConfig, dir: &Path) -> Result<Self> {
        Ok(Self { id: model_id(cfg), vision: OnnxSession::load(&dir.join(&cfg.vision_onnx))?, cfg: cfg.clone() })
    }

    /// Resize to the model square (bicubic), scale to [-1, 1], CHW.
    fn pixels(&self, path: &Path) -> Result<Vec<f32>> {
        let s = self.cfg.image_size;
        let img = image::open(path).map_err(|e| Error::Image(format!("{}: {e}", path.display())))?;
        let rgb = img.resize_exact(s, s, FilterType::CatmullRom).to_rgb8();
        let n = (s * s) as usize;
        let mut chw = vec![0.0f32; 3 * n];
        for (i, p) in rgb.pixels().enumerate() {
            for c in 0..3 {
                chw[c * n + i] = p[c] as f32 / 127.5 - 1.0;
            }
        }
        Ok(chw)
    }

    fn run_vision(&self, batch: Vec<f32>, b: usize) -> Result<Vec<Vec<f32>>> {
        let s = self.cfg.image_size as usize;
        let mut session = self.vision.lock();
        let idx = output_index(&session, &["image_embeds", "pooler_output"]);
        let input = Tensor::from_array(([b, 3, s, s], batch)).map_err(model_err)?;
        let outputs = session.run(vec![("pixel_values", ort::session::SessionInputValue::from(input))]).map_err(model_err)?;
        let (shape, data) = outputs[idx].try_extract_tensor::<f32>().map_err(model_err)?;
        let d = *shape.last().unwrap_or(&0) as usize;
        Ok((0..b).map(|r| normalize(data[r * d..(r + 1) * d].to_vec())).collect())
    }
}

impl ImageEmbedder for SiglipVision {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.cfg.dim
    }
    fn embed_images(&self, paths: &[&Path]) -> Vec<Result<Vec<f32>>> {
        let mut out: Vec<Result<Vec<f32>>> = Vec::with_capacity(paths.len());
        for chunk in paths.chunks(BATCH) {
            let decoded: Vec<Result<Vec<f32>>> = chunk.iter().map(|p| self.pixels(p)).collect();
            let ok: Vec<usize> = decoded.iter().enumerate().filter(|(_, d)| d.is_ok()).map(|(i, _)| i).collect();
            let mut vectors = match ok.is_empty() {
                true => Ok(vec![]),
                false => {
                    let flat = ok.iter().flat_map(|&i| decoded[i].as_ref().unwrap().iter().copied()).collect();
                    self.run_vision(flat, ok.len())
                }
            };
            let mut next = 0;
            for d in decoded {
                out.push(match (d, &mut vectors) {
                    (Err(e), _) => Err(e),
                    (Ok(_), Ok(v)) => {
                        next += 1;
                        Ok(std::mem::take(&mut v[next - 1]))
                    }
                    (Ok(_), Err(e)) => Err(Error::Model(e.to_string())),
                });
            }
        }
        out
    }
}

impl ImageTextEmbedder for SiglipText {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.cfg.dim
    }
    fn embed_text(&self, q: &str) -> Result<Vec<f32>> {
        let q = if self.cfg.lowercase_text { q.to_lowercase() } else { q.to_string() };
        let enc = self.tokenizer.encode(q, true).map_err(model_err)?;
        let ids: Vec<i64> = enc.get_ids().iter().map(|&i| i as i64).collect();
        let mut session = self.text.lock();
        let idx = output_index(&session, &["text_embeds", "pooler_output"]);
        let input = Tensor::from_array(([1, ids.len()], ids)).map_err(model_err)?;
        let outputs = session.run(vec![("input_ids", ort::session::SessionInputValue::from(input))]).map_err(model_err)?;
        let (_, data) = outputs[idx].try_extract_tensor::<f32>().map_err(model_err)?;
        Ok(normalize(data.to_vec()))
    }
}
