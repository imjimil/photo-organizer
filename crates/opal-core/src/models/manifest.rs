//! Pinned Tier 1 model files (revisions and hashes from the bake-off downloads). Changing a revision changes
//! nothing already indexed: vector model ids depend only on repo and file name.
use super::download::ModelFile;

const GEMMA: &str = "onnx-community/embeddinggemma-300m-ONNX";
const GEMMA_REV: &str = "5090578d9565bb06545b4552f76e6bc2c93e4a66";
const SIGLIP: &str = "onnx-community/siglip2-so400m-patch16-384-ONNX";
const SIGLIP_REV: &str = "29f74e673c298fd07482d8e20138179282001eb7";

const fn f(repo: &'static str, rev: &'static str, path: &'static str, size: u64, sha256: &'static str) -> ModelFile {
    ModelFile { repo, rev, path, size, sha256 }
}

/// Everything search and Tier 1 indexing need (~6.4 GB).
pub const TIER1: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx", 479_932, "ea91fd315a7c152d427d231746f0f811a1ac93beaba656abfdf2b24e091265e4"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx_data", 1_234_521_088, "ef835ae565d8695236652475903078e8ed794c7c35faf1164d78ec3238e8a88d"),
    f(SIGLIP, SIGLIP_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx", 599_026, "1be6a35f94aa0d1aa15024569ccb7637c7157809624922e50e22d746d43745a5"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx_data", 2_831_131_584, "80d50b22c6a56758717e6acdbf03f3e564b3a701d152b6741d8b62181cae7983"),
    f(SIGLIP, SIGLIP_REV, "onnx/vision_model.onnx", 1_713_609_535, "e3f730b2a37c69ac08c2159fe3c7fab97f23fbe3f32319f9953375ba82ecb1e6"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_matches_models_toml_files() {
        let cfg = crate::models::ModelConfig::from_toml(include_str!("../../../../eval/models.toml")).unwrap();
        let has = |repo: &str, path: &str| super::TIER1.iter().any(|f| f.repo == repo && f.path == path);
        let (t, i) = (&cfg.text_embedder, &cfg.image_embedder);
        for (repo, path) in [(&t.hf_repo, &t.onnx_file), (&t.hf_repo, &t.tokenizer_file), (&i.hf_repo, &i.vision_onnx), (&i.hf_repo, &i.text_onnx), (&i.hf_repo, &i.tokenizer_file)] {
            assert!(has(repo, path), "{repo}/{path} not in manifest");
        }
    }
}
