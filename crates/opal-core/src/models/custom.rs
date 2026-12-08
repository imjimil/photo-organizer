//! Bring your own models: a folder holding `opal-models.toml` (the `eval/models.toml` format) with its files
//! laid out as `<folder>/<hf_repo>/<file>`. Accepted only after [`check_custom`] passes.
// shortcut: vectors are keyed by `<hf_repo>@<file>`, so a custom config that reuses a built-in repo and file name
// with different weights reuses (wrong) stored vectors; key by a file hash if people start doing that.
use std::path::Path;

use super::{load_image_embedder, load_image_text_embedder, load_text_embedder, ModelConfig};
use crate::embed::{cosine, ImageEmbedder, ImageTextEmbedder, TextEmbedder};
use crate::error::{Error, Result};

pub const CUSTOM_TOML: &str = "opal-models.toml";

fn bad(msg: String) -> Error {
    Error::InvalidInput(msg)
}

/// Reads the folder's config and checks every file it names is there.
pub fn load_custom(dir: &Path) -> Result<ModelConfig> {
    let path = dir.join(CUSTOM_TOML);
    if !path.is_file() {
        return Err(bad(format!("This folder has no {CUSTOM_TOML}.")));
    }
    let cfg = ModelConfig::load(&path)?;
    let (t, i) = (&cfg.text_embedder, &cfg.image_embedder);
    for (repo, file) in [(&t.hf_repo, &t.onnx_file), (&t.hf_repo, &t.tokenizer_file), (&i.hf_repo, &i.vision_onnx), (&i.hf_repo, &i.text_onnx), (&i.hf_repo, &i.tokenizer_file)] {
        if !dir.join(repo).join(file).is_file() {
            return Err(bad(format!("Missing {repo}/{file}.")));
        }
    }
    Ok(cfg)
}

/// Loads the models and runs [`probe`]; returns the config to use.
pub fn check_custom(dir: &Path) -> Result<ModelConfig> {
    let cfg = load_custom(dir)?;
    let text = load_text_embedder(&cfg, dir)?;
    let image = load_image_embedder(&cfg, dir)?;
    let image_text = load_image_text_embedder(&cfg, dir)?;
    for (what, got, want) in [("text model", text.dim(), cfg.text_embedder.dim), ("image model", image.dim(), cfg.image_embedder.dim)] {
        if got != want {
            return Err(bad(format!("The {what} gives {got} numbers per vector, the config says {want}.")));
        }
    }
    probe(text.as_ref(), image.as_ref(), image_text.as_ref())?;
    Ok(cfg)
}

/// The best match among `candidates` for each query must be the expected one.
fn ranks(what: &str, queries: &[(Vec<f32>, usize)], candidates: &[Vec<f32>], names: &[&str]) -> Result<()> {
    for (q, want) in queries {
        if candidates.iter().any(|c| c.len() != q.len() || c.iter().any(|x| !x.is_finite())) {
            return Err(bad(format!("The {what} gave vectors of different sizes or invalid numbers.")));
        }
        let score: Vec<f32> = candidates.iter().map(|c| cosine(q, c)).collect();
        let best = (0..score.len()).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(0);
        // A tie is no answer: the expected match must beat every other candidate.
        if best != *want || score.iter().enumerate().any(|(i, s)| i != *want && *s >= score[*want]) {
            return Err(bad(format!("The {what} did not match “{}” first; it chose “{}”.", names[*want], names[best])));
        }
    }
    Ok(())
}

/// Obvious matches the models must rank first: three sentences for the text model, three solid colours for
/// the image model. Catches a wrong tokenizer, prefix, pooling or output, not subtle quality differences.
pub fn probe(text: &dyn TextEmbedder, image: &dyn ImageEmbedder, image_text: &dyn ImageTextEmbedder) -> Result<()> {
    let docs = ["the best pizza recipe in town", "the sun will rise again tomorrow", "my dog is asleep on the sofa"];
    let docs_v = text.embed_documents(&docs)?;
    // No query shares a word with its match: only meaning can find it.
    let queries = [("italian food", 0), ("hope after a dark night", 1), ("a napping puppy", 2)];
    let qv = queries.iter().map(|(q, i)| Ok((text.embed_query(q)?, *i))).collect::<Result<Vec<_>>>()?;
    ranks("text model", &qv, &docs_v, &docs)?;

    // Per probe, not per process: two probes at once (a double click) must not remove each other's pictures.
    static PROBE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = PROBE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("opal-probe-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let colors = [("red", [220, 30, 30]), ("green", [30, 180, 60]), ("blue", [30, 60, 220])];
    let mut paths = Vec::new();
    for (i, (_, rgb)) in colors.iter().enumerate() {
        let p = dir.join(format!("{i}.png")); // neutral names: nothing but the pixels says which is which
        image::RgbImage::from_pixel(64, 64, image::Rgb(*rgb)).save(&p).map_err(|e| Error::Image(e.to_string()))?;
        paths.push(p);
    }
    let refs: Vec<&Path> = paths.iter().map(|p| p.as_path()).collect();
    let images = image.embed_images(&refs).into_iter().collect::<Result<Vec<_>>>();
    let _ = std::fs::remove_dir_all(&dir);
    let images = images?;
    let names = colors.map(|c| c.0);
    let qv = names.iter().enumerate().map(|(i, n)| Ok((image_text.embed_text(&format!("a plain {n} square"))?, i))).collect::<Result<Vec<_>>>()?;
    ranks("image model", &qv, &images, &names)
}
