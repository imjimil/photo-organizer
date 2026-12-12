use std::path::Path;

use ort::value::Tensor;
use tokenizers::{Tokenizer, TruncationParams};

use super::onnx::{has_input, model_err, output_index, OnnxSession};
use super::{normalize, TextEmbedder};
use crate::error::Result;
use crate::models::{Pooling, TextModelConfig};

/// Texts per run, grouped by length so little padding is computed (`by_length`).
const BATCH: usize = 8;

/// Runs `run` over `texts` in batches of `batch`, shortest first, so each batch pads to a similar length; the
/// results come back in `texts`' order.
fn by_length<T: AsRef<str>>(texts: &[T], batch: usize, mut run: impl FnMut(&[&str]) -> Result<Vec<Vec<f32>>>) -> Result<Vec<Vec<f32>>> {
    let mut order: Vec<usize> = (0..texts.len()).collect();
    order.sort_by_key(|&i| texts[i].as_ref().len());
    let mut out = vec![Vec::new(); texts.len()];
    for idx in order.chunks(batch) {
        let chunk: Vec<&str> = idx.iter().map(|&i| texts[i].as_ref()).collect();
        for (&i, v) in idx.iter().zip(run(&chunk)?) {
            out[i] = v;
        }
    }
    Ok(out)
}

pub(crate) struct OnnxTextEmbedder {
    id: String,
    cfg: TextModelConfig,
    session: OnnxSession,
    tokenizer: Tokenizer,
    pad_id: i64,
}

impl OnnxTextEmbedder {
    pub fn load(cfg: &TextModelConfig, dir: &Path) -> Result<Self> {
        let mut tokenizer = Tokenizer::from_file(dir.join(&cfg.tokenizer_file)).map_err(model_err)?;
        tokenizer
            .with_truncation(Some(TruncationParams { max_length: cfg.max_tokens, ..Default::default() }))
            .map_err(model_err)?;
        let pad_id = tokenizer.get_padding().map(|p| p.pad_id as i64).unwrap_or(0);
        tokenizer.with_padding(None);
        Ok(Self {
            id: cfg.model_id(),
            session: OnnxSession::load(&dir.join(&cfg.onnx_file))?,
            tokenizer,
            pad_id,
            cfg: cfg.clone(),
        })
    }

    fn run(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let enc = self.tokenizer.encode_batch(texts.to_vec(), true).map_err(model_err)?;
        let (b, t) = (enc.len(), enc.iter().map(|e| e.len()).max().unwrap_or(1).max(1));
        let mut ids = vec![self.pad_id; b * t];
        let mut mask = vec![0i64; b * t];
        let mut pos = vec![0i64; b * t];
        let mut lens = Vec::with_capacity(b);
        for (r, e) in enc.iter().enumerate() {
            for (c, &id) in e.get_ids().iter().enumerate() {
                ids[r * t + c] = id as i64;
                mask[r * t + c] = 1;
                pos[r * t + c] = c as i64;
            }
            lens.push(e.len().max(1));
        }
        let mut session = self.session.lock();
        let mut inputs: Vec<(&str, ort::session::SessionInputValue)> = vec![
            ("input_ids", Tensor::from_array(([b, t], ids)).map_err(model_err)?.into()),
            ("attention_mask", Tensor::from_array(([b, t], mask.clone())).map_err(model_err)?.into()),
        ];
        if has_input(&session, "position_ids") {
            inputs.push(("position_ids", Tensor::from_array(([b, t], pos)).map_err(model_err)?.into()));
        }
        if has_input(&session, "token_type_ids") {
            inputs.push(("token_type_ids", Tensor::from_array(([b, t], vec![0i64; b * t])).map_err(model_err)?.into()));
        }
        let out_idx = output_index(&session, &["sentence_embedding", "last_hidden_state"]);
        let outputs = session.run(inputs).map_err(model_err)?;
        let (shape, data) = outputs[out_idx].try_extract_tensor::<f32>().map_err(model_err)?;
        let d = *shape.last().unwrap_or(&0) as usize;
        let rows = (0..b).map(|r| {
            if shape.len() == 2 {
                return data[r * d..(r + 1) * d].to_vec();
            }
            let token = |c: usize| &data[(r * t + c) * d..(r * t + c + 1) * d];
            match self.cfg.pooling {
                Pooling::Cls => token(0).to_vec(),
                Pooling::LastToken => token(lens[r] - 1).to_vec(),
                Pooling::Mean => {
                    let mut acc = vec![0.0; d];
                    for c in 0..lens[r] {
                        acc.iter_mut().zip(token(c)).for_each(|(a, x)| *a += x);
                    }
                    acc.iter().map(|x| x / lens[r] as f32).collect()
                }
            }
        });
        Ok(rows.map(normalize).collect())
    }
}

impl TextEmbedder for OnnxTextEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.cfg.dim
    }
    fn embed_documents(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let docs: Vec<String> = texts.iter().map(|t| format!("{}{t}", self.cfg.doc_prefix)).collect();
        by_length(&docs, BATCH, |chunk| self.run(&chunk.iter().map(|t| t.to_string()).collect::<Vec<_>>()))
    }
    fn embed_query(&self, q: &str) -> Result<Vec<f32>> {
        Ok(self.run(&[format!("{}{q}", self.cfg.query_prefix)])?.remove(0))
    }
}

#[cfg(test)]
mod tests {
    use super::by_length;

    #[test]
    fn batches_hold_similar_lengths_and_results_keep_their_order() {
        let texts = ["a much longer text here", "b", "ccc", "dd", "a long one"];
        // Each "embedding" is the text's length, so order is easy to check.
        let out = by_length(&texts, 2, |chunk| {
            let lens: Vec<usize> = chunk.iter().map(|t| t.len()).collect();
            assert!(lens.windows(2).all(|w| w[0] <= w[1]), "a batch is sorted by length: {lens:?}");
            Ok(lens.iter().map(|&n| vec![n as f32]).collect())
        })
        .unwrap();
        assert_eq!(out, texts.iter().map(|t| vec![t.len() as f32]).collect::<Vec<_>>());
    }
}
