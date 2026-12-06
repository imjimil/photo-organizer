//! Pinned Tier 1 model files (revisions and hashes from the bake-off downloads). Changing a revision changes
//! nothing already indexed: vector model ids depend only on repo and file name.
use super::download::ModelFile;

const GEMMA: &str = "onnx-community/embeddinggemma-300m-ONNX";
const GEMMA_REV: &str = "5090578d9565bb06545b4552f76e6bc2c93e4a66";
const SIGLIP: &str = "onnx-community/siglip2-so400m-patch16-384-ONNX";
const SIGLIP_REV: &str = "29f74e673c298fd07482d8e20138179282001eb7";
const SIGLIP_BASE: &str = "onnx-community/siglip2-base-patch16-384-ONNX";
const SIGLIP_BASE_REV: &str = "99f5d40afb5331b81eecee4bb02c360fbb9cdf8a";

const fn f(repo: &'static str, rev: &'static str, path: &'static str, size: u64, sha256: &'static str) -> ModelFile {
    ModelFile { repo, rev, path, size, sha256 }
}

/// Everything search and Tier 1 indexing need with the Best pack (~6.4 GB).
pub const TIER1: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx", 479_932, "ea91fd315a7c152d427d231746f0f811a1ac93beaba656abfdf2b24e091265e4"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx_data", 1_234_521_088, "ef835ae565d8695236652475903078e8ed794c7c35faf1164d78ec3238e8a88d"),
    f(SIGLIP, SIGLIP_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx", 599_026, "1be6a35f94aa0d1aa15024569ccb7637c7157809624922e50e22d746d43745a5"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx_data", 2_831_131_584, "80d50b22c6a56758717e6acdbf03f3e564b3a701d152b6741d8b62181cae7983"),
    f(SIGLIP, SIGLIP_REV, "onnx/vision_model.onnx", 1_713_609_535, "e3f730b2a37c69ac08c2159fe3c7fab97f23fbe3f32319f9953375ba82ecb1e6"),
];

/// The Compact pack: the same text model, SigLIP 2 Base for images (~2.8 GB).
const COMPACT_FILES: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx", 479_932, "ea91fd315a7c152d427d231746f0f811a1ac93beaba656abfdf2b24e091265e4"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx_data", 1_234_521_088, "ef835ae565d8695236652475903078e8ed794c7c35faf1164d78ec3238e8a88d"),
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "onnx/text_model.onnx", 1_129_469_657, "d28c21c7f12c38b0ec43aacb7ce2228fba6bd6b20641802ef2b29809ece46af8"),
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "onnx/vision_model.onnx", 372_975_112, "49ae4958b1098ca995e929d646f7be05a69c65e6344beae07d58c6598ffc5210"),
];

const ZOO: &str = "opencv/opencv_zoo";
const ZOO_REV: &str = "d4938dfc9d4ec5d098bfa33e98b3f3345a236586";

/// People, whatever the search pack (~39 MB): YuNet finds faces (MIT), SFace tells who they are (Apache 2.0).
pub const FACES: &[ModelFile] = &[
    f(ZOO, ZOO_REV, "models/face_detection_yunet/face_detection_yunet_2023mar.onnx", 232_589, "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"),
    f(ZOO, ZOO_REV, "models/face_recognition_sface/face_recognition_sface_2021dec.onnx", 38_696_353, "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79"),
];

/// A set of search models the app can download and switch between. Measured in `eval/bakeoff-report.md`.
#[derive(Debug, PartialEq)]
pub struct Pack {
    pub id: &'static str,
    pub name: &'static str,
    /// One line for Settings: what choosing it means.
    pub summary: &'static str,
    toml: &'static str,
    pub files: &'static [ModelFile],
}

impl Pack {
    pub fn config(&self) -> crate::error::Result<super::ModelConfig> {
        super::ModelConfig::from_toml(self.toml)
    }

    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

/// Best first: the order packs are offered in, and preferred when several are already downloaded.
pub const PACKS: &[Pack] = &[
    Pack {
        id: "best",
        name: "Best",
        summary: "Finds the most, especially photos by feeling. Needs 16 GB of memory to run well.",
        toml: include_str!("../../../../eval/models.toml"),
        files: TIER1,
    },
    Pack {
        id: "compact",
        name: "Compact",
        summary: "Lighter and about three times faster to index. Finds a little less by feeling.",
        toml: include_str!("../../../../eval/models-compact.toml"),
        files: COMPACT_FILES,
    },
];

/// The pack to use: the one the user chose, else one already downloaded, else what this machine runs well
/// (Best needs ~4.6 GB at its peak, too much beside everything else on a machine under 16 GB).
pub fn choose_pack(saved: Option<&str>, downloaded: impl Fn(&Pack) -> bool, total_memory: u64) -> &'static Pack {
    if let Some(p) = PACKS.iter().find(|p| Some(p.id) == saved) {
        return p;
    }
    if let Some(p) = PACKS.iter().find(|p| downloaded(p)) {
        return p;
    }
    let big = total_memory >= 15 << 30; // a "16 GB" machine reports a little under 16 GiB on some systems
    PACKS.iter().find(|p| p.id == if big { "best" } else { "compact" }).expect("both packs exist")
}

#[cfg(test)]
mod tests {
    use super::{choose_pack, PACKS};

    #[test]
    fn every_pack_downloads_the_files_its_config_names() {
        for pack in PACKS {
            let cfg = pack.config().unwrap();
            let has = |repo: &str, path: &str| pack.files.iter().any(|f| f.repo == repo && f.path == path);
            let (t, i) = (&cfg.text_embedder, &cfg.image_embedder);
            for (repo, path) in [(&t.hf_repo, &t.onnx_file), (&t.hf_repo, &t.tokenizer_file), (&i.hf_repo, &i.vision_onnx), (&i.hf_repo, &i.text_onnx), (&i.hf_repo, &i.tokenizer_file)] {
                assert!(has(repo, path), "{}: {repo}/{path} not in its files", pack.id);
            }
        }
    }

    #[test]
    fn the_choice_follows_saved_then_downloaded_then_memory() {
        const GB: u64 = 1 << 30;
        let none = |_: &super::Pack| false;
        assert_eq!(choose_pack(None, none, 8 * GB).id, "compact");
        assert_eq!(choose_pack(None, none, 16 * GB).id, "best");
        // Someone who already downloaded Best keeps it on a small machine; an explicit choice wins over both.
        assert_eq!(choose_pack(None, |p| p.id == "best", 8 * GB).id, "best");
        assert_eq!(choose_pack(Some("compact"), |p| p.id == "best", 32 * GB).id, "compact");
        assert_eq!(choose_pack(Some("gone"), none, 32 * GB).id, "best", "unknown saved ids are ignored");
    }
}
