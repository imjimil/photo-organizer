use std::path::Path;

use image::imageops::FilterType;
use image::RgbImage;
use ort::value::Tensor;

use super::{align, detect, FaceFinder, FoundFace};
use crate::embed::onnx::{model_err, OnnxSession};
use crate::error::Result;

/// The detector's fixed input square.
const DETECT: u32 = 640;
/// The picture is read this large: enough for the recognizer's 112-pixel face from any face worth naming.
const WORK_EDGE: u32 = 1920;
/// Detector score a face needs (OpenCV's default is 0.9; photos of people at a distance score lower).
const MIN_SCORE: f32 = 0.8;
/// Faces smaller than this (pixels of the read picture) are too small to tell who they are.
const MIN_FACE: f32 = 40.0;
const CROP: u32 = 128;

/// YuNet (MIT, Shiqi Yu) finds faces; SFace (Apache 2.0, Yaoyao Zhong) reads each into 128 numbers.
pub struct FaceNets {
    id: String,
    detector: OnnxSession,
    recognizer: OnnxSession,
}

impl FaceNets {
    pub fn load(detector: &Path, recognizer: &Path) -> Result<Self> {
        let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(Self { id: format!("{}+{}", stem(detector), stem(recognizer)), detector: OnnxSession::load(detector)?, recognizer: OnnxSession::load(recognizer)? })
    }

    /// Faces in `img`, in its pixels.
    fn detect(&self, img: &RgbImage) -> Result<Vec<detect::Detection>> {
        let scale = DETECT as f32 / img.width().max(img.height()) as f32;
        let (w, h) = (((img.width() as f32 * scale).round() as u32).max(1), ((img.height() as f32 * scale).round() as u32).max(1));
        let small = image::imageops::resize(img, w.min(DETECT), h.min(DETECT), FilterType::Triangle);
        // Blue, green, red planes of 0–255, padded black to the square (as OpenCV feeds YuNet).
        let n = (DETECT * DETECT) as usize;
        let mut chw = vec![0f32; 3 * n];
        for (x, y, p) in small.enumerate_pixels() {
            let i = (y * DETECT + x) as usize;
            chw[i] = p[2] as f32;
            chw[n + i] = p[1] as f32;
            chw[2 * n + i] = p[0] as f32;
        }
        let input = Tensor::from_array(([1usize, 3, DETECT as usize, DETECT as usize], chw)).map_err(model_err)?;
        let mut session = self.detector.lock();
        let outputs = session.run(ort::inputs!["input" => input]).map_err(model_err)?;
        let get = |name: &str| -> Result<Vec<f32>> { Ok(outputs[name].try_extract_tensor::<f32>().map_err(model_err)?.1.to_vec()) };
        let mut heads = Vec::new();
        for s in [8usize, 16, 32] {
            heads.push((s, get(&format!("cls_{s}"))?, get(&format!("obj_{s}"))?, get(&format!("bbox_{s}"))?, get(&format!("kps_{s}"))?));
        }
        drop(outputs);
        drop(session);
        let heads: Vec<detect::Head> = heads.iter().map(|(s, c, o, b, k)| (*s, c.as_slice(), o.as_slice(), b.as_slice(), k.as_slice())).collect();
        let found = detect::nms(detect::yunet_decode(DETECT as usize, &heads, MIN_SCORE), 0.3);
        Ok(found
            .into_iter()
            .map(|mut d| {
                d.rect = d.rect.map(|v| v / scale);
                d.landmarks = d.landmarks.map(|p| p.map(|v| v / scale));
                d
            })
            .collect())
    }

    /// The face's identity: lined up to 112×112, red-green-blue planes of 0–255, unit length out.
    fn read(&self, img: &RgbImage, d: &detect::Detection) -> Result<Vec<f32>> {
        let face = align::warp(img, align::similarity(&d.landmarks, &align::TEMPLATE), 112);
        let n = 112 * 112;
        let mut chw = vec![0f32; 3 * n];
        for (i, p) in face.pixels().enumerate() {
            for c in 0..3 {
                chw[c * n + i] = p[c] as f32;
            }
        }
        let input = Tensor::from_array(([1usize, 3, 112, 112], chw)).map_err(model_err)?;
        let mut session = self.recognizer.lock();
        let outputs = session.run(ort::inputs!["data" => input]).map_err(model_err)?;
        let v = outputs[0].try_extract_tensor::<f32>().map_err(model_err)?.1.to_vec();
        Ok(crate::embed::normalize(v))
    }
}

/// A square around the face with some room, `CROP` pixels a side.
fn crop(img: &RgbImage, r: [f32; 4]) -> RgbImage {
    let side = (r[2].max(r[3]) * 1.6).min(img.width().min(img.height()) as f32).max(1.0);
    let x = (r[0] + r[2] / 2.0 - side / 2.0).clamp(0.0, img.width() as f32 - side);
    let y = (r[1] + r[3] / 2.0 - side / 2.0).clamp(0.0, img.height() as f32 - side);
    let square = image::imageops::crop_imm(img, x as u32, y as u32, side as u32, side as u32).to_image();
    image::imageops::resize(&square, CROP, CROP, FilterType::CatmullRom)
}

impl FaceFinder for FaceNets {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn find(&self, path: &Path) -> Result<Vec<FoundFace>> {
        let img = crate::library::decode::open_max(path, WORK_EDGE)?.to_rgb8();
        let (w, h) = (img.width() as f32, img.height() as f32);
        let mut out = Vec::new();
        for d in self.detect(&img)?.into_iter().filter(|d| d.rect[2].min(d.rect[3]) >= MIN_FACE) {
            let r = d.rect;
            let rect = [(r[0] / w).clamp(0.0, 1.0), (r[1] / h).clamp(0.0, 1.0), (r[2] / w).min(1.0), (r[3] / h).min(1.0)];
            out.push(FoundFace { rect, score: d.score, vector: self.read(&img, &d)?, crop: crop(&img, r) });
        }
        Ok(out)
    }
}
