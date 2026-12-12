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

/// Everything search and Tier 1 indexing need with the Best pack (~1.5 GB): int8 files, which search as well as
/// the full-size ones on the eval set and index images faster (`eval/indexing-speed.md`).
pub const TIER1: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    GEMMA_INT8,
    GEMMA_INT8_DATA,
    f(SIGLIP, SIGLIP_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model_int8.onnx", 711_126_655, "96bb04c4987f7e0d35ae64c4ef1a3121f833c2d0ad95faaae223c59dbbdd639c"),
    f(SIGLIP, SIGLIP_REV, "onnx/vision_model_int8.onnx", 433_701_623, "7b015bfdf140d7d13d74c7fc4b00553b65747620c0a8f11d0f7cbd4cad772cc5"),
];

const GEMMA_INT8: ModelFile = f(GEMMA, GEMMA_REV, "onnx/model_quantized.onnx", 567_874, "172efde319fe1542dc41f31be6154910b05b78f7a861c265c4600eec906bd6d8");
const GEMMA_INT8_DATA: ModelFile = f(GEMMA, GEMMA_REV, "onnx/model_quantized.onnx_data", 308_890_624, "705626e28e4c23c82ade34566b4197d97f534c12275fa406dfb71e9937d388c0");

/// Best before Phase C, full size (~6.4 GB): still used where it's downloaded.
const BEST_FP32: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx", 479_932, "ea91fd315a7c152d427d231746f0f811a1ac93beaba656abfdf2b24e091265e4"),
    f(GEMMA, GEMMA_REV, "onnx/model.onnx_data", 1_234_521_088, "ef835ae565d8695236652475903078e8ed794c7c35faf1164d78ec3238e8a88d"),
    f(SIGLIP, SIGLIP_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx", 599_026, "1be6a35f94aa0d1aa15024569ccb7637c7157809624922e50e22d746d43745a5"),
    f(SIGLIP, SIGLIP_REV, "onnx/text_model.onnx_data", 2_831_131_584, "80d50b22c6a56758717e6acdbf03f3e564b3a701d152b6741d8b62181cae7983"),
    f(SIGLIP, SIGLIP_REV, "onnx/vision_model.onnx", 1_713_609_535, "e3f730b2a37c69ac08c2159fe3c7fab97f23fbe3f32319f9953375ba82ecb1e6"),
];

/// The Compact pack: the same text model, SigLIP 2 Base for images (~1.8 GB).
const COMPACT_FILES: &[ModelFile] = &[
    f(GEMMA, GEMMA_REV, "tokenizer.json", 20_323_312, "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47"),
    GEMMA_INT8,
    GEMMA_INT8_DATA,
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "tokenizer.json", 34_363_039, "cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322"),
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "onnx/text_model.onnx", 1_129_469_657, "d28c21c7f12c38b0ec43aacb7ce2228fba6bd6b20641802ef2b29809ece46af8"),
    f(SIGLIP_BASE, SIGLIP_BASE_REV, "onnx/vision_model.onnx", 372_975_112, "49ae4958b1098ca995e929d646f7be05a69c65e6344beae07d58c6598ffc5210"),
];

/// Compact before Phase C (full-size text model): still used where it's downloaded.
const COMPACT_FP32: &[ModelFile] = &[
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
    /// A pack's earlier, full-size files: used where they're downloaded, never offered.
    pub legacy_of: Option<&'static str>,
    /// Measured on the quote eval set and an M-series Mac with 16 GB (eval/indexing-speed.md), for Settings:
    /// how much it finds next to Best (nDCG@10 as a share of Best's), photos it looks at per minute, and its
    /// peak memory while indexing.
    pub finds_pct: u8,
    pub photos_per_min: u32,
    pub peak_gb: f32,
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
        legacy_of: None,
        finds_pct: 100,  // 0.733 nDCG@10
        photos_per_min: 100, // image step 1.5 to 2.0 photos/s
        peak_gb: 4.6,
    },
    Pack {
        id: "compact",
        name: "Compact",
        summary: "For Macs and PCs with 8 GB of memory, and about three times faster to index. Finds a little less by feeling.",
        toml: include_str!("../../../../eval/models-compact.toml"),
        files: COMPACT_FILES,
        legacy_of: None,
        finds_pct: 90,   // 0.658 nDCG@10
        photos_per_min: 280, // image step 4.0 to 5.9 photos/s
        peak_gb: 3.8,
    },
    Pack { id: "best-fp32", name: "Best", summary: "", toml: include_str!("../../../../eval/models-fp32.toml"), files: BEST_FP32, legacy_of: Some("best"), finds_pct: 100, photos_per_min: 70, peak_gb: 5.1 },
    Pack { id: "compact-fp32", name: "Compact", summary: "", toml: include_str!("../../../../eval/models-compact-fp32.toml"), files: COMPACT_FP32, legacy_of: Some("compact"), finds_pct: 91, photos_per_min: 340, peak_gb: 4.5 },
];

/// The pack to use: the one the user chose, else one already downloaded, else what this machine runs well
/// (Best needs ~4.6 GB at its peak, too much beside everything else on a machine under 16 GB).
pub fn choose_pack(saved: Option<&str>, downloaded: impl Fn(&Pack) -> bool, total_memory: u64) -> &'static Pack {
    if let Some(p) = PACKS.iter().find(|p| Some(p.id) == saved) {
        // Chosen before it moved to int8, with only the full-size files here: those keep serving.
        return match PACKS.iter().find(|l| l.legacy_of == Some(p.id) && downloaded(l)) {
            Some(old) if !downloaded(p) => old,
            _ => p,
        };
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

    #[test]
    fn earlier_full_size_downloads_keep_working() {
        const GB: u64 = 1 << 30;
        let old = |p: &super::Pack| p.id == "best-fp32";
        // Chose Best before it moved to int8: the files on disk keep serving, nothing to download or index again.
        assert_eq!(choose_pack(Some("best"), old, 16 * GB).id, "best-fp32");
        assert_eq!(choose_pack(None, old, 16 * GB).id, "best-fp32");
        // Once the int8 files are there too, they win.
        assert_eq!(choose_pack(Some("best"), |p| p.id == "best" || p.id == "best-fp32", 16 * GB).id, "best");
        // Settings offers only the current packs.
        assert!(PACKS.iter().filter(|p| p.legacy_of.is_none()).map(|p| p.id).eq(["best", "compact"]));
        assert_eq!(PACKS.iter().find(|p| p.id == "best").unwrap().bytes() / 100_000_000, 15, "Best is about 1.5 GB");
    }
}
