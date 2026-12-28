//! Bring your own models: a folder with `opal-models.toml` is accepted only when its models load, give
//! vectors of the stated size, and rank obvious matches first.
use opal_core::embed::{FakeImageEmbedder, FakeTextEmbedder};
use opal_core::models::custom::{check_custom, probe, CUSTOM_TOML};

#[test]
fn a_folder_without_the_config_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let err = check_custom(dir.path()).unwrap_err().to_string();
    assert!(err.contains(CUSTOM_TOML), "{err}");
}

#[test]
fn missing_model_files_are_named() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(CUSTOM_TOML), include_str!("../../../eval/models-compact.toml")).unwrap();
    let err = check_custom(dir.path()).unwrap_err().to_string();
    assert!(err.contains("onnx/model_quantized.onnx"), "{err}");
}

#[test]
fn models_that_do_not_rank_matches_first_fail_the_check() {
    let (text, image) = (FakeTextEmbedder { dim: 64 }, FakeImageEmbedder { dim: 64 });
    let err = probe(&text, &image, &image).unwrap_err().to_string();
    assert!(err.contains("did not"), "{err}");
}

#[test]
#[ignore = "needs OPAL_MODELS_DIR"]
fn the_shipped_packs_pass_the_check() {
    let models = std::path::PathBuf::from(std::env::var("OPAL_MODELS_DIR").unwrap());
    for toml in [include_str!("../../../eval/models.toml"), include_str!("../../../eval/models-compact.toml")] {
        std::fs::write(models.join(CUSTOM_TOML), toml).unwrap();
        let r = check_custom(&models);
        std::fs::remove_file(models.join(CUSTOM_TOML)).unwrap();
        r.unwrap();
    }
}

#[test]
fn a_config_from_before_ranking_still_loads() {
    let toml = include_str!("../../../eval/models-compact.toml");
    let old = format!("{}[fusion]\nw_fts = 0.0\nw_text_vec = 1.0\nw_image_vec = 1.0\n", &toml[..toml.find("[ranking]").unwrap()]);
    let cfg = opal_core::models::ModelConfig::from_toml(&old).unwrap();
    assert_eq!((cfg.ranking.words_floor, cfg.ranking.mood_floor), (None, None));
}
