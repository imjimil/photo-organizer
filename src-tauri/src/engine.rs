//! App state around `opal-core`: one store, lazily loaded models, one background indexing job.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use opal_core::embed::{ImageEmbedder, ImageTextEmbedder, TextEmbedder};
use opal_core::error::Result as CoreResult;
use opal_core::faces::{FaceFinder, FaceNets};
use opal_core::jobs::{FacePass, Gate, Tier1};
use opal_core::library::{scan_source, CancelToken, Watcher};
use opal_core::models::download::{download, missing, HttpFetch};
use opal_core::models::custom::{check_custom, load_custom};
use opal_core::models::{choose_pack, load_image_embedder, load_image_text_embedder, load_text_embedder, ModelConfig, Pack, FACES, PACKS};
use opal_core::ocr::native_ocr;
use opal_core::search::Tuning;
use opal_core::store::Store;
use opal_core::types::Stage;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Quiet time after the last file change before a watched folder is rescanned.
const WATCH_DEBOUNCE: Duration = Duration::from_secs(3);
/// Search models free themselves after this long unused.
const IDLE_UNLOAD: Duration = Duration::from_secs(10 * 60);
/// Content no file has had for this long loses what was worked out for it; a folder removed by mistake and
/// added back within it costs nothing to index again.
const ORPHAN_GRACE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Unix seconds of the last orphan sweep: indexing runs on every folder change, the sweep at most daily.
const SETTING_LAST_PURGE: &str = "last_purge";
/// Indexing waits while less than this is free, so the Mac never swap-thrashes.
const MIN_FREE_MEMORY: u64 = 1536 * 1024 * 1024;
/// "0": indexing waits while on battery. Unset or "1": it runs on battery too.
pub const SETTING_INDEX_ON_BATTERY: &str = "index_on_battery";
/// "1": models may run on the GPU / Neural Engine (Core ML on macOS, DirectML on Windows).
pub const SETTING_USE_GPU: &str = "use_gpu";
/// "gentle" | "balanced" | "full": how much of the machine indexing may use.
pub const SETTING_INDEX_SPEED: &str = "index_speed";
/// The chosen model pack's id (`best`, `compact`); unset: chosen by what is downloaded and the machine's memory.
pub const SETTING_MODEL_PACK: &str = "model_pack";
/// The pack being switched to: it downloads and looks at every photo while the current one searches, then takes
/// over ([`Engine::prepare_next`]). Empty or unset: none.
const SETTING_NEXT_PACK: &str = "next_pack";
/// Folder of the user's own models (see `opal_core::models::custom`); empty or unset: a built-in pack.
pub const SETTING_CUSTOM_MODELS: &str = "custom_models";
/// "0": People is off (no faces are looked for or kept). Unset or "1": on.
pub const SETTING_PEOPLE: &str = "people";
/// "1": ratings, tags, notes and people are kept in XMP sidecars beside the photos. Unset or "0": off.
pub const SETTING_XMP_SIDECARS: &str = "xmp_sidecars";
/// How often the sidecar writer looks for changes; also the quiet time a burst of edits gets.
const SIDECAR_TICK: Duration = Duration::from_secs(2);
/// What the kept themes were found from: their basis and the newest look and meaning then (see `refresh_themes`).
const SETTING_THEMES_FROM: &str = "themes_from";

/// The models in use: a built-in pack, or the user's own (`pack` None) loaded from `dir`.
#[derive(Clone)]
struct Active {
    pack: Option<&'static Pack>,
    cfg: Arc<ModelConfig>,
    dir: PathBuf,
}

/// What search needs: the text embedder and the image model's text tower (~4 GB). Indexing shares `text`.
pub struct SearchModels {
    pub text: Arc<dyn TextEmbedder>,
    pub image_text: Box<dyn ImageTextEmbedder>,
    pub tuning: Tuning,
}

/// The image tower (~1.7 GB file), loaded on the first image batch and freed when the job ends.
struct LazyVision<'a> {
    cfg: &'a ModelConfig,
    dir: &'a Path,
    id: String,
    slot: Mutex<Option<Box<dyn ImageEmbedder>>>,
}

impl ImageEmbedder for LazyVision<'_> {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.cfg.image_embedder.dim
    }
    fn embed_images(&self, paths: &[&Path]) -> Vec<CoreResult<Vec<f32>>> {
        let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
        if slot.is_none() {
            match load_image_embedder(self.cfg, self.dir) {
                Ok(m) => *slot = Some(m),
                Err(e) => return paths.iter().map(|_| Err(opal_core::error::Error::Model(e.to_string()))).collect(),
            }
        }
        slot.as_ref().map(|m| m.embed_images(paths)).unwrap_or_default()
    }
}

/// The image model's text tower for Themes, borrowed from search (~2.8 GB) only when a phrase is not cached yet.
struct LazyLook<'a> {
    engine: &'a Engine,
    id: String,
    dim: usize,
}

impl ImageTextEmbedder for LazyLook<'_> {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_text(&self, q: &str) -> CoreResult<Vec<f32>> {
        self.engine.search_models().map_err(opal_core::error::Error::Model)?.image_text.embed_text(q)
    }
}

/// The text embedder for indexing, loaded on the first text it is given: a run with only faces (or images) to
/// do never loads its ~1.2 GB.
struct LazyText<'a> {
    engine: &'a Engine,
    id: String,
    dim: usize,
}

impl TextEmbedder for LazyText<'_> {
    fn model_id(&self) -> &str {
        &self.id
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_documents(&self, texts: &[&str]) -> CoreResult<Vec<Vec<f32>>> {
        self.engine.text_model().map_err(opal_core::error::Error::Model)?.embed_documents(texts)
    }
    fn embed_query(&self, q: &str) -> CoreResult<Vec<f32>> {
        self.engine.text_model().map_err(opal_core::error::Error::Model)?.embed_query(q)
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub running: bool,
    /// "scanning" | "reading" (OCR) | "understanding" (text) | "looking" (image) | "switching" (image, with the next pack) | "themes" | "idle"
    pub phase: &'static str,
    pub done: usize,
    pub total: usize,
    pub error: Option<String>,
    /// Why indexing is waiting ("Paused on battery"), if it is.
    pub paused: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEvent {
    pub file: String,
    pub done: u64,
    pub total: u64,
    pub error: Option<String>,
    pub finished: bool,
}

/// `OPAL_MODELS_DIR`, else an already complete `~/opal-models` (developer machines), else `<app data>/models`.
fn resolve_models_dir(data_dir: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("OPAL_MODELS_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join("opal-models"));
    match home {
        Some(dir) if PACKS.iter().any(|p| missing(&dir, p.files).is_empty()) => dir,
        _ => data_dir.join("models"),
    }
}

pub struct Engine {
    pub store: Arc<Store>,
    pub thumbs: PathBuf,
    /// JPEG copies for viewing formats the web view cannot show (RAW; HEIC and TIFF on Windows).
    // shortcut: grows with every such image viewed (~1-3 MB each), never pruned; add an LRU cap if libraries of RAW make it matter.
    pub display: PathBuf,
    /// Small pictures of faces, `<face id>.jpg`.
    pub faces: PathBuf,
    /// Where built-in packs live.
    builtin_dir: PathBuf,
    /// Swapped by [`Engine::set_pack`] and [`Engine::use_custom`].
    active: Mutex<Active>,
    text: Mutex<Option<Arc<dyn TextEmbedder>>>,
    search_models: Mutex<Option<(Arc<SearchModels>, Instant)>>,
    job: Mutex<Option<CancelToken>>,
    download: Mutex<Option<CancelToken>>,
    /// The import running now, if any (one at a time).
    pub import: Mutex<Option<CancelToken>>,
    /// The export running now, if any (one at a time).
    pub export: Mutex<Option<CancelToken>>,
    /// The watcher and the roots it was armed with (rebuilt only when they change).
    watcher: Mutex<Option<(Watcher, Vec<PathBuf>)>>,
    /// A change arrived while indexing ran: index once more when it finishes.
    rerun: AtomicBool,
    /// Set by Pause; folder changes don't restart indexing until the user resumes or rescans.
    paused: AtomicBool,
    pub status: Arc<Mutex<IndexStatus>>,
    /// Sidecars that could not be written, by path: the photo and why. Shown in Need attention.
    pub sidecar_failures: Mutex<std::collections::HashMap<String, (opal_core::types::ImageId, String)>>,
}

fn phase(stage: Stage) -> &'static str {
    match stage {
        Stage::Ocr => "reading",
        Stage::TextEmbed => "understanding",
        Stage::ImageEmbed => "looking",
        Stage::Faces => "people",
        Stage::ImageNext => "switching",
    }
}

impl Engine {
    pub fn open(data_dir: PathBuf, cache_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let store = Store::open(&data_dir.join("opal.db")).map_err(|e| e.to_string())?;
        let models_dir = resolve_models_dir(&data_dir);
        opal_core::runtime::set_cache_dir(cache_dir.join("compiled-models"));
        let custom = store.setting(SETTING_CUSTOM_MODELS).ok().flatten().filter(|d| !d.is_empty()).map(PathBuf::from);
        // The user's own models, if their folder is still there (fully checked when chosen; a quick look now).
        let active = match custom.and_then(|dir| load_custom(&dir).ok().map(|cfg| (dir, cfg))) {
            Some((dir, cfg)) => Active { pack: None, cfg: Arc::new(cfg), dir },
            None => {
                let saved = store.setting(SETTING_MODEL_PACK).map_err(|e| e.to_string())?;
                let pack = choose_pack(saved.as_deref(), |p| missing(&models_dir, p.files).is_empty(), opal_core::sys::total_memory());
                Active { pack: Some(pack), cfg: Arc::new(pack.config().map_err(|e| e.to_string())?), dir: models_dir.clone() }
            }
        };
        let engine = Self {
            store: Arc::new(store),
            thumbs: cache_dir.join("thumbs-v3"),
            display: cache_dir.join("display-v1"),
            faces: cache_dir.join("faces"),
            builtin_dir: models_dir,
            active: Mutex::new(active),
            text: Mutex::new(None),
            search_models: Mutex::new(None),
            job: Mutex::new(None),
            download: Mutex::new(None),
            import: Mutex::new(None),
            export: Mutex::new(None),
            watcher: Mutex::new(None),
            rerun: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            status: Arc::new(Mutex::new(IndexStatus { phase: "idle", ..Default::default() })),
            sidecar_failures: Mutex::new(Default::default()),
        };
        engine.apply_compute_settings();
        // Thumbnails from builds that ignored EXIF orientation; v3 is regenerated by the next scan.
        let old = cache_dir.join("thumbs-v2");
        if old.is_dir() {
            std::thread::spawn(move || {
                let _ = std::fs::remove_dir_all(old);
            });
        }
        Ok(engine)
    }

    /// Hands Settings' GPU and speed choices to the runtime; models loaded from now on use them.
    pub fn apply_compute_settings(&self) {
        let get = |k: &str| self.store.setting(k).ok().flatten();
        opal_core::runtime::set_accelerate(get(SETTING_USE_GPU).as_deref() == Some("1"));
        let speed = get(SETTING_INDEX_SPEED).as_deref().and_then(opal_core::runtime::Speed::parse);
        opal_core::runtime::set_speed(speed.unwrap_or(opal_core::runtime::Speed::Balanced));
    }

    /// Frees the search models and the vectors read for them.
    fn drop_models(&self) {
        *self.search_models.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self.text.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.store.forget_matrices();
    }

    /// After a compute setting changes: frees loaded models so the next search reloads them with the new
    /// options. A running index keeps its models; the change applies to its next run.
    pub fn reload_models(&self) {
        if self.job.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
            return;
        }
        self.drop_models();
    }

    pub fn config(&self) -> Arc<ModelConfig> {
        self.active().cfg
    }

    fn active(&self) -> Active {
        self.active.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The built-in pack in use; `None` while the user's own models are.
    pub fn pack(&self) -> Option<&'static Pack> {
        self.active().pack
    }

    /// The folder the models in use are loaded from.
    pub fn models_dir(&self) -> PathBuf {
        self.active().dir
    }

    /// The pack being switched to, if a switch is under way.
    pub fn next_pack(&self) -> Option<&'static Pack> {
        let id = self.store.setting(SETTING_NEXT_PACK).ok().flatten()?;
        PACKS.iter().find(|p| p.id == id)
    }

    /// Switches to a built-in model pack. Where the current one already finds photos by how they look it stays in
    /// use until the new one is downloaded and has seen them all; else the switch is at once. Text vectors are
    /// shared, so they stay. Choosing the pack in use calls a switch off.
    pub fn set_pack(self: &Arc<Self>, id: &str, app: AppHandle) -> Result<(), String> {
        let pack = PACKS.iter().find(|p| p.id == id).ok_or("Unknown model pack")?;
        let cfg = Arc::new(pack.config().map_err(|e| e.to_string())?);
        let now = self.active();
        let next = |id: &str| self.store.set_setting(SETTING_NEXT_PACK, id).map_err(|e| e.to_string());
        if now.pack.is_some_and(|p| p.id == id || p.legacy_of == Some(id)) {
            if self.next_pack().is_some() {
                next("")?;
                if self.missing_model_bytes() == 0 {
                    self.cancel_download(); // it was for the switch
                }
                self.stop_job();
                self.start_index(app);
            }
            return Ok(());
        }
        let seen = self.stats()?.image_done > 0;
        // From the user's own models it is at once: only a pack can be gone back to.
        if seen && now.pack.is_some() && self.missing_model_bytes() == 0 && now.cfg.text_model_id() == cfg.text_model_id() {
            if self.download.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
                return Err("Cancel the download before switching models.".into());
            }
            next(pack.id)?;
            self.stop_job(); // a run preparing another pack starts over with this one
            if missing(&self.builtin_dir, pack.files).is_empty() {
                self.start_index(app);
            } else {
                self.download_models(app);
            }
            return Ok(());
        }
        self.activate(Active { pack: Some(pack), cfg, dir: self.builtin_dir.clone() }, app, &[(SETTING_MODEL_PACK, pack.id), (SETTING_CUSTOM_MODELS, ""), (SETTING_NEXT_PACK, "")])
    }

    /// Switches to the user's own models in `dir`, once [`check_custom`] has passed (it loads them: seconds).
    pub fn use_custom(self: &Arc<Self>, dir: PathBuf, app: AppHandle) -> Result<(), String> {
        let cfg = Arc::new(check_custom(&dir).map_err(|e| e.to_string())?);
        let path = dir.to_string_lossy().into_owned();
        self.activate(Active { pack: None, cfg, dir }, app, &[(SETTING_CUSTOM_MODELS, &path), (SETTING_NEXT_PACK, "")])
    }

    /// Makes `next` the models in use: stops indexing, frees loaded models, then downloads or indexes.
    fn activate(self: &Arc<Self>, next: Active, app: AppHandle, settings: &[(&str, &str)]) -> Result<(), String> {
        if self.download.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
            return Err("Cancel the download before switching models.".into());
        }
        for (k, v) in settings {
            self.store.set_setting(k, v).map_err(|e| e.to_string())?;
        }
        let now = self.active();
        if now.pack.map(|p| p.id) == next.pack.map(|p| p.id) && now.dir == next.dir && now.cfg.image_model_id() == next.cfg.image_model_id() {
            return Ok(());
        }
        *self.active.lock().unwrap_or_else(|p| p.into_inner()) = next;
        if let Some(job) = self.job.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            job.cancel(); // its thread restarts with the new models (start_index below queues the rerun)
        }
        self.drop_models();
        if self.missing_model_bytes() > 0 {
            self.download_models(app);
        } else {
            self.start_index(app);
        }
        Ok(())
    }

    /// Looks at every photo with the pack being switched to, then puts it in use. Runs after the usual indexing,
    /// so new photos are searchable first. Returns whether it took over.
    fn prepare_next(&self, tier1: &Tier1, cancel: &CancelToken, report: &dyn Fn(opal_core::jobs::Progress)) -> Result<bool, opal_core::error::Error> {
        let Some(pack) = self.next_pack().filter(|p| missing(&self.builtin_dir, p.files).is_empty()) else { return Ok(false) };
        let cfg = Arc::new(pack.config()?);
        let vision = LazyVision { cfg: &cfg, dir: &self.builtin_dir, id: cfg.image_model_id(), slot: Mutex::new(None) };
        Tier1 { image: &vision, faces: None, ..*tier1 }.run_next(cancel, report)?;
        for (k, v) in [(SETTING_MODEL_PACK, pack.id), (SETTING_CUSTOM_MODELS, ""), (SETTING_NEXT_PACK, "")] {
            self.store.set_setting(k, v)?;
        }
        *self.active.lock().unwrap_or_else(|p| p.into_inner()) = Active { pack: Some(pack), cfg: cfg.clone(), dir: self.builtin_dir.clone() };
        self.drop_models();
        Ok(true)
    }

    /// Deletes the files of a built-in pack that is not in use (keeping any the active pack shares). Returns
    /// bytes freed.
    pub fn remove_pack(&self, id: &str) -> Result<u64, String> {
        let active = self.pack();
        let pack = PACKS.iter().find(|p| p.id == id).ok_or("Unknown model pack")?;
        if active.is_some_and(|a| a.id == pack.id) {
            return Err("These models are in use.".into());
        }
        let next = self.next_pack();
        if next.is_some_and(|n| n.id == pack.id) {
            return Err("Opal is switching to these models.".into());
        }
        let shared = |f: &&opal_core::models::download::ModelFile| active.iter().chain(&next).any(|a| a.files.iter().any(|x| x.repo == f.repo && x.path == f.path));
        let mut freed = 0;
        for f in pack.files.iter().filter(|f| !shared(f)) {
            let path = f.dest(&self.builtin_dir);
            if let Ok(meta) = std::fs::metadata(&path) {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
                freed += meta.len();
            }
        }
        Ok(freed)
    }

    /// Bytes still to download; 0 means search and indexing can run (always 0 for the user's own models).
    pub fn missing_model_bytes(&self) -> u64 {
        missing(&self.builtin_dir, &self.needed_files()).iter().map(|f| f.size).sum()
    }

    /// What indexing needs downloaded: the pack's files, and on Linux the text reader's (it has no system OCR).
    fn needed_files(&self) -> Vec<opal_core::models::download::ModelFile> {
        let files = self.pack().map_or(&[][..], |p| p.files).to_vec();
        #[cfg(target_os = "linux")]
        let files = [files, opal_core::ocr::OCR_MODELS.to_vec()].concat();
        files
    }

    /// Where built-in packs are downloaded.
    pub fn builtin_dir(&self) -> &Path {
        &self.builtin_dir
    }

    /// Downloads missing models in the background, emitting `model-download`; starts indexing when done.
    /// No-op while a download is running.
    pub fn download_models(self: &Arc<Self>, app: AppHandle) {
        let cancel = {
            let mut slot = self.download.lock().unwrap_or_else(|p| p.into_inner());
            if slot.is_some() {
                return;
            }
            let c = CancelToken::new();
            *slot = Some(c.clone());
            c
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let emit = |e: DownloadEvent| {
                let _ = app.emit("model-download", e);
            };
            let mut files = me.needed_files();
            files.extend(me.next_pack().map_or(&[][..], |p| p.files).iter().cloned());
            let result = download(&me.builtin_dir, &files, &HttpFetch::default(), &cancel, &|p| {
                emit(DownloadEvent { file: p.file, done: p.done, total: p.total, error: None, finished: false })
            });
            *me.download.lock().unwrap_or_else(|p| p.into_inner()) = None;
            let error = match result {
                Ok(()) => None,
                Err(opal_core::error::Error::Cancelled) => Some("cancelled".to_string()),
                Err(e) => Some(e.to_string()),
            };
            let ok = error.is_none();
            emit(DownloadEvent { file: String::new(), done: 0, total: 0, error, finished: true });
            if ok {
                me.start_index(app.clone());
            }
        });
    }

    pub fn cancel_download(&self) {
        if let Some(c) = self.download.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            c.cancel();
        }
    }

    fn missing(&self, e: opal_core::error::Error) -> String {
        format!("Search models not found in {}: {e}", self.models_dir().display())
    }

    pub fn people_enabled(&self) -> bool {
        self.store.setting(SETTING_PEOPLE).ok().flatten().as_deref() != Some("0")
    }

    /// The face models when People is on, downloading them first if needed (they are small). `None` when off,
    /// offline or broken: indexing goes on without faces and tries again next run.
    fn face_nets(&self, cancel: &CancelToken) -> Option<FaceNets> {
        if !self.people_enabled() {
            return None;
        }
        if let Err(e) = download(&self.builtin_dir, FACES, &HttpFetch::default(), cancel, &|_| {}) {
            tracing::warn!("face models are not available yet: {e}");
            return None;
        }
        let [det, rec] = [&FACES[0], &FACES[1]].map(|f| f.dest(&self.builtin_dir));
        FaceNets::load(&det, &rec).inspect_err(|e| tracing::warn!("face models did not load: {e}")).ok()
    }

    /// Turns People off: forgets every face and person and their pictures. A run finding faces right now
    /// stops and starts again without them, and clears what it wrote on its way out.
    pub fn forget_people(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            self.rerun.store(true, Ordering::SeqCst);
            job.cancel();
        }
        self.clear_people()
    }

    /// Forgets content no file has had for [`ORPHAN_GRACE`], with its thumbnails, viewing copies and face pictures.
    fn purge_orphans(&self) -> Result<(), String> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let last = self.store.setting(SETTING_LAST_PURGE).map_err(|e| e.to_string())?.and_then(|t| t.parse::<i64>().ok());
        if last.is_some_and(|t| (0..24 * 60 * 60).contains(&(now - t))) {
            return Ok(());
        }
        let gone = self.store.purge_orphans(ORPHAN_GRACE.as_secs() as i64).map_err(|e| e.to_string())?;
        for dir in [&self.thumbs, &self.display] {
            opal_core::library::forget_copies(dir, &gone.hashes);
        }
        for face in &gone.faces {
            let _ = std::fs::remove_file(self.faces.join(format!("{face}.jpg")));
        }
        if !gone.hashes.is_empty() {
            tracing::info!(content = gone.hashes.len(), faces = gone.faces.len(), "forgot content no file has had for a while");
        }
        self.store.set_setting(SETTING_LAST_PURGE, &now.to_string()).map_err(|e| e.to_string())
    }

    /// Library counts, with meaning and look counted for the models in use.
    pub fn stats(&self) -> Result<opal_core::store::LibraryStats, String> {
        let cfg = self.config();
        self.store.stats(&cfg.text_model_id(), &cfg.image_model_id()).map_err(|e| e.to_string())
    }

    fn clear_people(&self) -> Result<(), String> {
        self.store.clear_faces().map_err(|e| e.to_string())?;
        if let Ok(files) = std::fs::read_dir(&self.faces) {
            files.flatten().for_each(|f| drop(std::fs::remove_file(f.path())));
        }
        Ok(())
    }

    /// The text embedder (~1.2 GB), shared by search and indexing.
    fn text_model(&self) -> Result<Arc<dyn TextEmbedder>, String> {
        let mut slot = self.text.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(t) = slot.as_ref() {
            return Ok(t.clone());
        }
        let t: Arc<dyn TextEmbedder> = Arc::from(load_text_embedder(&self.config(), &self.models_dir()).map_err(|e| self.missing(e))?);
        *slot = Some(t.clone());
        Ok(t)
    }

    /// Loads the search models on first use (~1.5 s) and keeps them until [`IDLE_UNLOAD`] passes unused.
    pub fn search_models(&self) -> Result<Arc<SearchModels>, String> {
        let mut slot = self.search_models.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((m, used)) = slot.as_mut() {
            *used = Instant::now();
            return Ok(m.clone());
        }
        let cfg = self.config();
        let text = self.text_model()?;
        let image_text = load_image_text_embedder(&cfg, &self.models_dir()).map_err(|e| self.missing(e))?;
        let tuning = Tuning::load(&self.store, text.as_ref(), image_text.as_ref(), cfg.ranking).map_err(|e| e.to_string())?;
        let m = Arc::new(SearchModels { text, image_text, tuning });
        *slot = Some((m.clone(), Instant::now()));
        Ok(m)
    }

    /// Frees models nobody used for [`IDLE_UNLOAD`]. Called once a minute by the idle ticker.
    fn unload_idle(&self) {
        let idle = {
            let mut slot = self.search_models.lock().unwrap_or_else(|p| p.into_inner());
            let idle = slot.as_ref().is_some_and(|(_, used)| used.elapsed() >= IDLE_UNLOAD);
            if idle {
                *slot = None;
                self.store.forget_matrices();
            }
            slot.is_none()
        };
        let indexing = self.job.lock().unwrap_or_else(|p| p.into_inner()).is_some();
        if idle && !indexing {
            *self.text.lock().unwrap_or_else(|p| p.into_inner()) = None;
        }
    }

    /// Keeps sidecars up to date while that's on. Not a model job: it never waits for indexing, and a burst of
    /// edits is written once it has been quiet for a tick.
    pub fn start_sidecar_writer(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut last = 0;
            loop {
                std::thread::sleep(SIDECAR_TICK);
                let Some(e) = me.upgrade() else { return };
                if e.store.setting(SETTING_XMP_SIDECARS).ok().flatten().as_deref() != Some("1") {
                    continue;
                }
                let pending = e.store.xmp_dirty_count().unwrap_or(0);
                // Still changing since the last tick (a run of edits, a big queue filling): wait for quiet.
                let settle = pending != last && pending < 1000;
                last = pending;
                if pending == 0 || settle {
                    continue;
                }
                match opal_core::jobs::write_sidecars(&e.store, &CancelToken::new()) {
                    Ok(r) => {
                        let mut failures = e.sidecar_failures.lock().unwrap_or_else(|p| p.into_inner());
                        for path in &r.ok {
                            failures.remove(path);
                        }
                        for (id, path, why) in r.failed {
                            tracing::warn!("sidecar {path}: {why}");
                            failures.insert(path, (id, why));
                        }
                        tracing::info!("sidecars: {} written, {} failing", r.written, failures.len());
                    }
                    Err(err) => tracing::warn!("sidecars: {err}"),
                }
                last = 0;
            }
        });
    }

    pub fn start_idle_ticker(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(60));
            match me.upgrade() {
                Some(e) => e.unload_idle(),
                None => return,
            }
        });
    }

    /// `Wait` on battery (when turned off in Settings) or when free memory is low.
    fn gate(&self) -> Gate {
        let allow_battery = self.store.setting(SETTING_INDEX_ON_BATTERY).ok().flatten().as_deref() != Some("0");
        if !allow_battery && opal_core::sys::on_battery() {
            Gate::Wait("Paused on battery")
        } else if opal_core::sys::available_memory() < MIN_FREE_MEMORY {
            Gate::Wait("Waiting for free memory")
        } else {
            Gate::Go
        }
    }

    /// Pause: stops the running job and keeps folder changes from restarting it.
    pub fn cancel_index(&self) {
        self.paused.store(true, Ordering::SeqCst);
        self.stop_job();
    }

    /// Stops the running job without pausing (e.g. before removing a folder).
    pub fn stop_job(&self) {
        if let Some(c) = self.job.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            c.cancel();
        }
    }

    /// Watches every enabled source; changes start an incremental index. Call after sources change.
    pub fn rewatch(self: &Arc<Self>, app: AppHandle) {
        // Roots that exist now: a drive that came back online must be re-armed, an unchanged set is left alone
        // (re-creating the watcher restarts the OS event stream).
        let roots: Vec<PathBuf> =
            self.store.list_sources().map(|v| v.into_iter().filter(|s| s.enabled && s.path.is_dir()).map(|s| s.path).collect()).unwrap_or_default();
        if self.watcher.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|(_, armed)| *armed == roots) {
            return;
        }
        let me = Arc::downgrade(self);
        let on_change = Box::new(move || {
            if let Some(e) = me.upgrade() {
                e.nudge(app.clone());
            }
        });
        let mut slot = self.watcher.lock().unwrap_or_else(|p| p.into_inner());
        *slot = None; // stop the old watcher first
        match Watcher::start(roots.clone(), WATCH_DEBOUNCE, on_change) {
            Ok(w) => *slot = Some((w, roots)),
            Err(e) => tracing::warn!("folder watching unavailable: {e}"),
        }
    }

    /// Starts (or queues) an index run for new work, unless the user paused indexing.
    pub fn nudge(self: &Arc<Self>, app: AppHandle) {
        if !self.paused.load(Ordering::SeqCst) {
            self.start_index(app);
        }
    }

    /// Scans every source, then runs Tier 1. While a job is running, queues one more run. Emits `index-status`.
    /// Any start (Resume, Rescan, a new folder…) ends a user pause; folder changes alone never call this while paused.
    pub fn start_index(self: &Arc<Self>, app: AppHandle) {
        self.paused.store(false, Ordering::SeqCst);
        let cancel = {
            let mut job = self.job.lock().unwrap_or_else(|p| p.into_inner());
            if job.is_some() {
                self.rerun.store(true, Ordering::SeqCst);
                return;
            }
            let c = CancelToken::new();
            *job = Some(c.clone());
            c
        };
        let me = self.clone();
        std::thread::spawn(move || {
            lower_thread_priority();
            opal_core::runtime::background(true);
            let set = |s: IndexStatus| {
                *me.status.lock().unwrap_or_else(|p| p.into_inner()) = s.clone();
                let _ = app.emit("index-status", s);
            };
            let result = loop {
                me.rerun.store(false, Ordering::SeqCst);
                set(IndexStatus { running: true, phase: "scanning", ..Default::default() });
                // A panic (a file that trips a decoder) ends this run, not indexing until the next launch.
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.run_index(&cancel, &set))).unwrap_or_else(|_| Err("Indexing stopped unexpectedly. Rescan Folders tries again.".into()));
                if r.is_err() || !me.rerun.load(Ordering::SeqCst) {
                    break r;
                }
            };
            *me.job.lock().unwrap_or_else(|p| p.into_inner()) = None;
            me.rewatch(app.clone()); // re-arms roots that came back online
            // A change or start request that landed while the job was finishing (even one that was cancelled,
            // e.g. by removing a folder) must not be lost; only a user pause keeps queued work waiting.
            let rerun = me.rerun.swap(false, Ordering::SeqCst);
            if rerun && !me.paused.load(Ordering::SeqCst) && result.as_ref().err().is_none_or(|e| e == "cancelled") {
                me.start_index(app.clone());
                return;
            }
            let error = match result {
                Err(e) if e != "cancelled" => Some(e),
                _ => None,
            };
            set(IndexStatus { running: false, phase: "idle", error, ..Default::default() });
            opal_core::runtime::background(false);
            me.unload_idle();
        });
    }

    fn run_index(&self, cancel: &CancelToken, set: &dyn Fn(IndexStatus)) -> Result<(), String> {
        let err = |e: opal_core::error::Error| match e {
            opal_core::error::Error::Cancelled => "cancelled".to_string(),
            e => e.to_string(),
        };
        if !self.people_enabled() {
            self.clear_people()?;
        }
        let sources: Vec<_> = self.store.list_sources().map_err(err)?.into_iter().filter(|s| s.enabled).collect();
        for (i, s) in sources.iter().enumerate() {
            set(IndexStatus { running: true, phase: "scanning", done: i, total: sources.len(), ..Default::default() });
            opal_core::runtime::install(|| scan_source(&self.store, s, &self.thumbs, cancel)).map_err(err)?;
        }
        if let Err(e) = self.purge_orphans() {
            tracing::warn!("cleaning up forgotten photos failed: {e}"); // housekeeping: indexing goes on
        }
        if self.missing_model_bytes() > 0 {
            return Ok(()); // browsing works after the scan; Tier 1 starts once Setup has downloaded the models
        }
        let ocr = native_ocr(&self.builtin_dir).map_err(err)?;
        let cfg = self.config();
        let (text_id, image_id) = (cfg.text_model_id(), cfg.image_model_id());
        // Text already read by a fallback model is kept until the accurate model works again (next launch).
        let ocr_work = !self.store.pending_except(Stage::Ocr, ocr.engine_id(), &ocr.kept_engine(), 1).map_err(err)?.is_empty();
        let stages = [(Stage::TextEmbed, text_id.as_str()), (Stage::ImageEmbed, image_id.as_str())];
        let faces = self.face_nets(cancel);
        let face_work = match &faces {
            Some(f) => self.store.has_pending(&[(Stage::Faces, f.model_id())]).map_err(err)?,
            None => false,
        };
        let text = LazyText { engine: self, id: text_id.clone(), dim: cfg.text_embedder.dim };
        let report = |p: opal_core::jobs::Progress| set(IndexStatus { running: true, phase: phase(p.stage), done: p.done, total: p.total, error: None, paused: p.paused.map(String::from) });
        // Nothing new: don't load ~1.2 GB of models just to find that out.
        if ocr_work || face_work || self.store.has_pending(&stages).map_err(err)? {
            let dir = self.models_dir();
            let vision = LazyVision { cfg: &cfg, dir: &dir, id: image_id.clone(), slot: Mutex::new(None) };
            let gate = || self.gate();
            let faces = faces.as_ref().map(|f| FacePass { finder: f, crops: &self.faces });
            let tier1 = Tier1 { store: &self.store, ocr: ocr.as_ref(), text: &text, image: &vision, faces, gate: &gate };
            tier1.run(cancel, &report).map_err(err)?;
        } // `vision` drops here, freeing the image tower before Themes
        let look = LazyLook { engine: self, id: image_id, dim: cfg.image_embedder.dim };
        if let Err(e) = self.refresh_themes(&look, &text, set) {
            tracing::warn!("finding themes failed: {e}"); // the library works without them; the next run retries
        }
        if self.next_pack().is_some() {
            let vision = LazyVision { cfg: &cfg, dir: &self.builtin_dir, id: look.id.clone(), slot: Mutex::new(None) };
            let gate = || self.gate();
            let tier1 = Tier1 { store: &self.store, ocr: ocr.as_ref(), text: &text, image: &vision, faces: None, gate: &gate };
            if self.prepare_next(&tier1, cancel, &report).map_err(err)? {
                self.rerun.store(true, Ordering::SeqCst); // once more with the new models: their themes, and what came in meanwhile
            }
        }
        Ok(())
    }

    /// Finds the themes again when what they were found from changed: new or redone looks or meanings, or
    /// other models. A few seconds; the phrases are read by the models once.
    fn refresh_themes(&self, look: &LazyLook, text: &LazyText, set: &dyn Fn(IndexStatus)) -> Result<(), String> {
        let latest = |stage, model: &str| self.store.latest_embed(stage, model).map_err(|e| e.to_string());
        let basis = opal_core::jobs::themes_basis(&look.id, &text.id);
        // The vocabulary and the rules are in the key too: an update that changes either finds the themes again.
        let vocabulary = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            opal_core::themes::VOCABULARY.hash(&mut h);
            opal_core::themes::RULES.hash(&mut h);
            h.finish()
        };
        let from = format!("{basis}@{:?}/{:?}#{vocabulary:x}", latest(Stage::ImageEmbed, &look.id)?, latest(Stage::TextEmbed, &text.id)?);
        if self.store.setting(SETTING_THEMES_FROM).map_err(|e| e.to_string())?.as_deref() == Some(from.as_str()) {
            return Ok(());
        }
        set(IndexStatus { running: true, phase: "themes", ..Default::default() });
        let found = opal_core::runtime::install(|| opal_core::jobs::refresh_themes(&self.store, look, text)).map_err(|e| e.to_string())?;
        tracing::info!(themes = found, "found themes");
        self.store.set_setting(SETTING_THEMES_FROM, &from).map_err(|e| e.to_string())
    }

    /// The themes the library shows, for the models in use.
    pub fn themes_basis(&self) -> String {
        let cfg = self.config();
        opal_core::jobs::themes_basis(&cfg.image_model_id(), &cfg.text_model_id())
    }
}

/// Indexing threads run at utility QoS so the UI and other apps stay responsive.
fn lower_thread_priority() {
    #[cfg(target_os = "macos")]
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
}
