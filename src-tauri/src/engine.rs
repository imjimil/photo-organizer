//! App state around `opal-core`: one store, lazily loaded models, one background indexing job.
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use opal_core::embed::{ImageEmbedder, TextEmbedder};
use opal_core::jobs::Tier1;
use opal_core::library::{scan_source, CancelToken};
use opal_core::models::{load_image_embedder, load_text_embedder, FusionWeights, ModelConfig};
use opal_core::ocr::native_ocr;
use opal_core::store::Store;
use opal_core::types::Stage;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

const MODELS_TOML: &str = include_str!("../../eval/models.toml");

pub struct Models {
    pub text: Box<dyn TextEmbedder>,
    pub image: Box<dyn ImageEmbedder>,
    pub weights: FusionWeights,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub running: bool,
    /// "scanning" | "reading" (OCR) | "understanding" (text) | "looking" (image) | "idle"
    pub phase: &'static str,
    pub done: usize,
    pub total: usize,
    pub error: Option<String>,
}

pub struct Engine {
    pub store: Arc<Store>,
    pub thumbs: PathBuf,
    models_dir: PathBuf,
    models: Mutex<Option<Arc<Models>>>,
    job: Mutex<Option<CancelToken>>,
    pub status: Arc<Mutex<IndexStatus>>,
}

fn phase(stage: Stage) -> &'static str {
    match stage {
        Stage::Ocr => "reading",
        Stage::TextEmbed => "understanding",
        Stage::ImageEmbed => "looking",
    }
}

impl Engine {
    pub fn open(data_dir: PathBuf, cache_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let store = Store::open(&data_dir.join("opal.db")).map_err(|e| e.to_string())?;
        let models_dir = std::env::var_os("OPAL_MODELS_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("opal-models")))
            .unwrap_or_else(|| data_dir.join("models"));
        Ok(Self {
            store: Arc::new(store),
            thumbs: cache_dir.join("thumbs-v2"),
            models_dir,
            models: Mutex::new(None),
            job: Mutex::new(None),
            status: Arc::new(Mutex::new(IndexStatus { phase: "idle", ..Default::default() })),
        })
    }

    /// Loads both embedders on first use (~1.5 s, ~4 GB) and keeps them for the session.
    pub fn models(&self) -> Result<Arc<Models>, String> {
        let mut slot = self.models.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(m) = slot.as_ref() {
            return Ok(m.clone());
        }
        let cfg = ModelConfig::from_toml(MODELS_TOML).map_err(|e| e.to_string())?;
        let missing = |e: opal_core::error::Error| format!("Search models not found in {}: {e}", self.models_dir.display());
        let m = Arc::new(Models {
            text: load_text_embedder(&cfg, &self.models_dir).map_err(missing)?,
            image: load_image_embedder(&cfg, &self.models_dir).map_err(missing)?,
            weights: cfg.fusion,
        });
        *slot = Some(m.clone());
        Ok(m)
    }

    pub fn cancel_index(&self) {
        if let Some(c) = self.job.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            c.cancel();
        }
    }

    /// Scans every source, then runs Tier 1. No-op while a job is running. Emits `index-status`.
    pub fn start_index(self: &Arc<Self>, app: AppHandle) {
        let cancel = {
            let mut job = self.job.lock().unwrap_or_else(|p| p.into_inner());
            if job.is_some() {
                return;
            }
            let c = CancelToken::new();
            *job = Some(c.clone());
            c
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let set = |s: IndexStatus| {
                *me.status.lock().unwrap_or_else(|p| p.into_inner()) = s.clone();
                let _ = app.emit("index-status", s);
            };
            set(IndexStatus { running: true, phase: "scanning", ..Default::default() });
            let result = me.run_index(&cancel, &set);
            *me.job.lock().unwrap_or_else(|p| p.into_inner()) = None;
            let error = match result {
                Err(e) if e != "cancelled" => Some(e),
                _ => None,
            };
            set(IndexStatus { running: false, phase: "idle", error, ..Default::default() });
        });
    }

    fn run_index(&self, cancel: &CancelToken, set: &dyn Fn(IndexStatus)) -> Result<(), String> {
        let err = |e: opal_core::error::Error| match e {
            opal_core::error::Error::Cancelled => "cancelled".to_string(),
            e => e.to_string(),
        };
        let sources = self.store.list_sources().map_err(err)?;
        for (i, s) in sources.iter().filter(|s| s.enabled).enumerate() {
            set(IndexStatus { running: true, phase: "scanning", done: i, total: sources.len(), error: None });
            scan_source(&self.store, s, &self.thumbs, cancel).map_err(err)?;
        }
        let models = self.models()?;
        let ocr = native_ocr().map_err(err)?;
        let tier1 = Tier1 { store: &self.store, ocr: ocr.as_ref(), text: models.text.as_ref(), image: models.image.as_ref() };
        tier1
            .run(cancel, &|p| set(IndexStatus { running: true, phase: phase(p.stage), done: p.done, total: p.total, error: None }))
            .map_err(err)?;
        Ok(())
    }
}
