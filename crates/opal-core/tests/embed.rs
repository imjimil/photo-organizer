mod common;
use std::path::{Path, PathBuf};

use opal_core::embed::{cosine, FakeTextEmbedder, ImageEmbedder, TextEmbedder};
use opal_core::models::{load_image_embedder, load_text_embedder, ModelConfig};

fn fake() -> FakeTextEmbedder {
    FakeTextEmbedder { dim: 64 }
}

#[test]
fn fake_text_similar_words_closer() {
    let e = fake();
    let a = e.embed_query("lost my mother").unwrap();
    let b = &e.embed_documents(&["my mother is lost"]).unwrap()[0];
    let c = &e.embed_documents(&["pizza recipe"]).unwrap()[0];
    assert!(cosine(&a, b) > cosine(&a, c));
}

#[test]
fn model_config_parses_eval_models_toml() {
    let cfg = ModelConfig::load(&repo().join("eval/models.toml")).unwrap();
    assert!(cfg.text_embedder.dim > 0 && cfg.image_embedder.dim > 0);
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn models_dir() -> PathBuf {
    PathBuf::from(std::env::var("OPAL_MODELS_DIR").expect("set OPAL_MODELS_DIR"))
}

fn real() -> (Box<dyn TextEmbedder>, Box<dyn ImageEmbedder>) {
    let cfg = ModelConfig::load(&repo().join("eval/models.toml")).unwrap();
    (load_text_embedder(&cfg, &models_dir()).unwrap(), load_image_embedder(&cfg, &models_dir()).unwrap())
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn real_text_embedder_semantics() {
    let (t, _) = real();
    let q = t.embed_query("taking a jog after my mom died").unwrap();
    let d = t.embed_documents(&["Grief is love with nowhere to go", "Best pizza in town"]).unwrap();
    assert!(cosine(&q, &d[0]) > cosine(&q, &d[1]));
    assert_eq!(q.len(), t.dim());
    assert!((q.iter().map(|x| x * x).sum::<f32>().sqrt() - 1.0).abs() < 1e-3);
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn real_text_matches_python() {
    let (t, _) = real();
    let parity: Vec<(String, Vec<f32>)> =
        serde_json::from_str(&std::fs::read_to_string(repo().join("eval/bakeoff/.cache/parity.json")).unwrap()).unwrap();
    for (text, want) in parity {
        let got = &t.embed_documents(&[text.as_str()]).unwrap()[0];
        assert!(cosine(got, &want) > 0.999, "{text}: {}", cosine(got, &want));
    }
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn real_siglip_text_to_image() {
    let (_, i) = real();
    let dir = tempfile::tempdir().unwrap();
    let (red, blue) = (dir.path().join("red.png"), dir.path().join("blue.png"));
    image::RgbImage::from_pixel(64, 64, image::Rgb([220, 20, 20])).save(&red).unwrap();
    image::RgbImage::from_pixel(64, 64, image::Rgb([20, 20, 220])).save(&blue).unwrap();
    let v = i.embed_images(&[red.as_path(), blue.as_path()]);
    let cfg = ModelConfig::load(&repo().join("eval/models.toml")).unwrap();
    let q = opal_core::models::load_image_text_embedder(&cfg, &models_dir()).unwrap().embed_text("a red square").unwrap();
    assert!(cosine(&q, v[0].as_ref().unwrap()) > cosine(&q, v[1].as_ref().unwrap()));
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn siglip_bad_image_is_per_item_error() {
    let (_, i) = real();
    let dir = tempfile::tempdir().unwrap();
    let (good, bad) = (dir.path().join("g.png"), dir.path().join("b.png"));
    common::write_png(&good, 32, 32, 1);
    std::fs::write(&bad, b"").unwrap();
    let v = i.embed_images(&[good.as_path(), Path::new(&bad)]);
    assert!(v[0].is_ok() && v[1].is_err());
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn split_embedders_share_model_id() {
    let cfg = ModelConfig::load(&repo().join("eval/models.toml")).unwrap();
    let vision = load_image_embedder(&cfg, &models_dir()).unwrap();
    let text = opal_core::models::load_image_text_embedder(&cfg, &models_dir()).unwrap();
    assert_eq!(vision.model_id(), text.model_id());
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn real_queries_read_as_their_moods() {
    use opal_core::search::mood::{read_moods, MOODS};
    let (t, _) = real();
    let moods: Vec<Vec<f32>> = MOODS.iter().map(|m| t.embed_query(m.words).unwrap()).collect();
    let read = |q: &str| read_moods(&t.embed_query(q).unwrap(), &moods, 0.42).first().map(|m| MOODS[m.0].name);
    assert_eq!(read("blurry sunset after worst day you had"), Some("exhausted"));
    assert_eq!(read("missing someone who is gone"), Some("grief"));
    for q in ["a bicycle", "a train", "PRESTO card discounts Toronto"] {
        assert_eq!(read(q), None, "{q}");
    }
}
