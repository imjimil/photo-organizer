//! Text reading with ocrs (pure Rust, small ONNX models) where the system has no OCR: Linux. Latin script only.
use std::path::Path;

use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

use super::{require_file, Ocr, OcrText, TextLine};
use crate::error::{Error, Result};
use crate::models::download::ModelFile;

const REPO: &str = "ocrs";
/// ocrs's own release models (the ones its CLI uses). The Hugging Face copies are training exports that read
/// single letters.
const HOST: &str = "https://ocrs-models.s3-accelerate.amazonaws.com";

/// The detection and recognition models (~12 MB, Apache 2.0 / MIT), downloaded beside the search models.
pub const OCR_MODELS: &[ModelFile] = &[
    ModelFile { repo: REPO, rev: HOST, path: "text-detection.onnx", size: 2_499_479, sha256: "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe" },
    ModelFile { repo: REPO, rev: HOST, path: "text-recognition.onnx", size: 9_713_177, sha256: "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5" },
];

/// Longest edge the image is read at: small text in a phone screenshot stays legible, a 48 MP photo stays fast.
const MAX_EDGE: u32 = 2048;

pub struct OcrsOcr(OcrEngine);

impl OcrsOcr {
    /// Loads the models from `models_dir` (where [`OCR_MODELS`] were downloaded).
    pub fn load(models_dir: &Path) -> Result<Self> {
        let [det, rec] = [&OCR_MODELS[0], &OCR_MODELS[1]].map(|f| f.dest(models_dir));
        let load = |p: &Path| Model::load_file(p).map_err(|e| Error::Ocr(format!("text reading model {}: {e}", p.display())));
        let params = OcrEngineParams { detection_model: Some(load(&det)?), recognition_model: Some(load(&rec)?), ..Default::default() };
        OcrEngine::new(params).map(Self).map_err(|e| Error::Ocr(e.to_string()))
    }
}

impl Ocr for OcrsOcr {
    fn engine_id(&self) -> &str {
        "ocrs-1"
    }

    fn recognize(&self, path: &Path) -> Result<OcrText> {
        require_file(path)?;
        let img = crate::library::decode::open_max(path, MAX_EDGE)?.into_rgb8();
        let (w, h) = (img.width() as f32, img.height() as f32);
        let fail = |e: ocrs::OcrError| Error::Ocr(format!("{}: {e}", path.display()));
        let source = ImageSource::from_bytes(img.as_raw(), img.dimensions()).map_err(|e| Error::Ocr(e.to_string()))?;
        let input = self.0.prepare_input(source).map_err(fail)?;
        let words = self.0.detect_words(&input).map_err(fail)?;
        let rows = self.0.find_text_lines(&input, &words);
        let read = self.0.recognize_text(&input, &rows).map_err(fail)?;
        let mut lines = Vec::new();
        for (row, line) in rows.iter().zip(read) {
            let Some(line) = line else { continue };
            let text = line.to_string().trim().to_string();
            if text.is_empty() {
                continue;
            }
            let corners: Vec<_> = row.iter().flat_map(|r| r.corners()).collect();
            let left = corners.iter().map(|c| c.x).fold(f32::MAX, f32::min);
            let top = corners.iter().map(|c| c.y).fold(f32::MAX, f32::min);
            let right = corners.iter().map(|c| c.x).fold(f32::MIN, f32::max);
            let bottom = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max);
            let clamp = |v: f32| v.clamp(0.0, 1.0);
            lines.push(TextLine { text, x: clamp(left / w), y: clamp(top / h), w: clamp((right - left) / w), h: clamp((bottom - top) / h) });
        }
        // ocrs gives no confidence; its lines are what it's sure enough of to return.
        Ok(OcrText { text: lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), lines, confidence: 1.0, engine: None })
    }
}
