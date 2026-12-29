use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::embed::{ImageEmbedder, TextEmbedder};
use crate::faces::FaceFinder;
use crate::error::{Error, Result};
use crate::library::CancelToken;
use crate::ocr::Ocr;
use crate::store::{NewFace, Store, WorkItem};
use crate::types::{Stage, VecKind};

const OCR_CHUNK: usize = 8;
const EMBED_CHUNK: usize = 32;
/// Smaller SigLIP batches bound activation memory; 8 measured the same 1.8 img/s as 32 on CPU.
const IMAGE_CHUNK: usize = 8;
const FACE_CHUNK: usize = 8;
/// Texts shorter than this (non-space chars) are not worth a text vector.
const MIN_TEXT_CHARS: usize = 3;
/// How often a paused run re-checks its gate (and cancellation).
const GATE_POLL: Duration = Duration::from_millis(500);

/// Whether indexing may take its next batch. `Wait` carries a user-facing reason ("Paused on battery").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Go,
    Wait(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    pub done: usize,
    pub total: usize,
    pub failed: usize,
    pub images_per_sec: f32,
    /// Set while the run waits on its gate.
    pub paused: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tier1Stats {
    pub ocr: usize,
    pub text_embedded: usize,
    pub image_embedded: usize,
    pub faces_read: usize,
    pub failed: usize,
}

/// Search-ready indexing: OCR, then text vectors (cheap, so word/meaning search is ready first), then image vectors. Each item is committed as soon as it finishes,
/// so an interrupted run loses at most one chunk and a rerun picks up only what is pending.
pub struct Tier1<'a> {
    pub store: &'a Store,
    pub ocr: &'a dyn Ocr,
    pub text: &'a dyn TextEmbedder,
    pub image: &'a dyn ImageEmbedder,
    /// Finds people, last (search comes first); `None` when People is off or its models are missing.
    pub faces: Option<FacePass<'a>>,
    /// Asked before every batch; the run sleeps while it says `Wait`.
    pub gate: &'a dyn Fn() -> Gate,
}

/// The face finder and the folder its small face pictures go in (`<face id>.jpg`).
pub struct FacePass<'a> {
    pub finder: &'a dyn FaceFinder,
    pub crops: &'a std::path::Path,
}

struct Meter<'a> {
    stage: Stage,
    total: usize,
    done: usize,
    failed: usize,
    start: Instant,
    on_progress: &'a dyn Fn(Progress),
}

impl Meter<'_> {
    fn tick(&mut self, done: usize, failed: usize) {
        self.done += done;
        self.failed += failed;
        let secs = self.start.elapsed().as_secs_f32().max(1e-3);
        (self.on_progress)(Progress {
            stage: self.stage,
            done: self.done,
            total: self.total,
            failed: self.failed,
            images_per_sec: self.done as f32 / secs,
            paused: None,
        });
    }

    fn paused(&self, reason: Option<&'static str>) {
        (self.on_progress)(Progress { stage: self.stage, done: self.done, total: self.total, failed: self.failed, images_per_sec: 0.0, paused: reason });
    }
}

/// Longest edge of the turned copy text recognition and image analysis read.
const UPRIGHT_EDGE: u32 = 4096;

/// A folder for this run's turned copies, removed when the run ends however it ends.
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Per run, not per process: a run removes its folder at the end, under any other run still using it.
fn scratch() -> Scratch {
    static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Scratch(std::env::temp_dir().join(format!("opal-upright-{}-{run}", std::process::id())))
}

/// Work whose file is here to read: one only in iCloud Drive or OneDrive stays waiting rather than be downloaded.
fn on_this_device(work: Vec<WorkItem>) -> Vec<WorkItem> {
    work.into_iter().filter(|w| std::fs::metadata(&w.abs_path).map_or(true, |m| !crate::library::cloud_only(&m))).collect()
}

/// Up to `n` frames of a video written as JPEGs in `dir`, with their times; none if it can't be read.
fn frame_files(w: &WorkItem, n: usize, max_edge: Option<u32>, dir: &std::path::Path) -> Vec<(f64, std::path::PathBuf)> {
    let _ = std::fs::create_dir_all(dir);
    let frames = crate::library::decode::video_frames(&w.abs_path, n, max_edge).unwrap_or_default();
    frames
        .into_iter()
        .enumerate()
        .filter_map(|(i, (t, img))| {
            let p = dir.join(format!("{}-{i}.jpg", w.content_hash.0));
            img.to_rgb8().save(&p).ok().map(|_| (t, p))
        })
        .collect()
}

/// The file to read for `w`: the file itself, or an edited copy in `dir` when the user turned or cropped it.
/// Light and color are left out: the models read what is in the photo, not how it is shown.
fn upright(w: &WorkItem, dir: &std::path::Path) -> Result<std::path::PathBuf> {
    let edit = crate::store::Edit { adjust: [0.0; 4], ..w.edit };
    if edit.is_none() {
        return Ok(w.abs_path.clone());
    }
    crate::library::ensure_edited(dir, &w.content_hash, &w.abs_path, edit, UPRIGHT_EDGE, false)
}

impl Tier1<'_> {
    pub fn run(&self, cancel: &CancelToken, on_progress: &dyn Fn(Progress)) -> Result<Tier1Stats> {
        self.store.ensure_vec_table(VecKind::Image, self.image.model_id(), self.image.dim())?;
        self.store.ensure_vec_table(VecKind::TextQuote, self.text.model_id(), self.text.dim())?;
        let mut stats = Tier1Stats::default();
        let scratch = scratch();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(crate::runtime::ocr_threads()).build().map_err(|e| Error::Ocr(e.to_string()))?;

        // With a degraded engine, text already read by its fallback is kept rather than read again.
        let work = self.store.pending_except(Stage::Ocr, self.ocr.engine_id(), &self.ocr.kept_engine(), usize::MAX)?;
        let work = on_this_device(work);
        let mut meter = self.meter(Stage::Ocr, work.len(), on_progress);
        for chunk in work.chunks(OCR_CHUNK) {
            self.wait(cancel, &meter)?;
            // A video's words are read from 3 of its frames (none where frames can't be taken: Windows).
            let (videos, chunk): (Vec<&WorkItem>, Vec<&WorkItem>) = chunk.iter().partition(|w| crate::library::is_video(&w.abs_path));
            for w in &videos {
                let mut lines: Vec<String> = Vec::new();
                for (_, f) in frame_files(w, 3, Some(1600), &scratch.0) {
                    for l in self.ocr.recognize(&f).map(|t| t.text).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()) {
                        if !lines.iter().any(|x| x == l) {
                            lines.push(l.to_string()); // a caption on screen through the clip counts once
                        }
                    }
                    let _ = std::fs::remove_file(f);
                }
                if lines.is_empty() && !w.abs_path.exists() {
                    continue; // drive unplugged: stays pending rather than count as a video without words
                }
                self.store.put_ocr(&w.content_hash, self.ocr.engine_id(), &lines.join("\n"))?;
                self.store.put_ocr_lines(&w.content_hash, &[])?;
                self.store.mark_done(Stage::Ocr, &w.content_hash, self.ocr.engine_id())?;
            }
            let results: Vec<_> = pool.install(|| chunk.par_iter().map(|w| upright(w, &scratch.0).and_then(|p| self.ocr.recognize(&p))).collect());
            let (mut ok, mut bad) = (0, 0);
            for (w, r) in chunk.into_iter().zip(results) {
                match r {
                    Ok(t) => {
                        let engine = t.engine.unwrap_or(self.ocr.engine_id());
                        self.store.put_ocr(&w.content_hash, engine, &t.text)?;
                        self.store.put_ocr_lines(&w.content_hash, &t.lines)?;
                        self.store.mark_done(Stage::Ocr, &w.content_hash, engine)?;
                        ok += 1;
                    }
                    Err(_) if !w.abs_path.exists() => {} // drive unplugged / file moved: stays pending for the next run
                    Err(e) => {
                        tracing::warn!(path = %w.abs_path.display(), "reading text failed: {e}");
                        self.store.mark_failed(Stage::Ocr, &w.content_hash, &e.to_string())?;
                        bad += 1;
                    }
                }
            }
            stats.ocr += ok;
            stats.failed += bad;
            meter.tick(ok + videos.len(), bad);
        }

        // A model that won't load or run isn't the photos' fault: they stay waiting, the other stages go on, and
        // the run ends with the model's error so the app can say what's wrong.
        let mut broken: Option<Error> = None;
        let work = self.store.pending(Stage::TextEmbed, self.text.model_id(), usize::MAX)?;
        let mut meter = self.meter(Stage::TextEmbed, work.len(), on_progress);
        for chunk in work.chunks(EMBED_CHUNK) {
            self.wait(cancel, &meter)?;
            let (ok, bad) = match self.embed_text_chunk(chunk) {
                Err(e @ Error::Model(_)) => {
                    broken = Some(e);
                    break;
                }
                r => r?,
            };
            stats.text_embedded += ok;
            stats.failed += bad;
            meter.tick(chunk.len() - bad, bad);
        }

        if let Some(e) = self.look(Stage::ImageEmbed, &scratch.0, cancel, on_progress, &mut stats)? {
            broken.get_or_insert(e);
        }
        if let Some(pass) = &self.faces {
            self.find_faces(pass, &pool, &scratch.0, cancel, on_progress, &mut stats)?;
        }
        tracing::info!(?stats, degraded_ocr = self.ocr.degraded(), "tier 1 finished");
        match broken {
            Some(e) => Err(e),
            None => Ok(stats),
        }
    }

    /// Looks at every photo waiting for `stage` with the image model. A model that won't run ends it and is
    /// returned: the photos stay waiting.
    fn look(&self, stage: Stage, scratch: &std::path::Path, cancel: &CancelToken, on_progress: &dyn Fn(Progress), stats: &mut Tier1Stats) -> Result<Option<Error>> {
        let work = self.store.pending(stage, self.image.model_id(), usize::MAX)?;
        let work = on_this_device(work);
        let mut meter = self.meter(stage, work.len(), on_progress);
        for chunk in work.chunks(IMAGE_CHUNK) {
            self.wait(cancel, &meter)?;
            // A turned copy that cannot be made means pixels that cannot be decoded: the original then fails
            // the same way and is reported as usual.
            let files: Vec<_> = chunk.iter().map(|w| upright(w, scratch).unwrap_or_else(|_| w.abs_path.clone())).collect();
            let paths: Vec<_> = files.iter().map(|p| p.as_path()).collect();
            let (mut ok, mut bad) = (0, 0);
            let results = self.image.embed_images(&paths);
            if let Some(Err(Error::Model(m))) = results.iter().find(|r| matches!(r, Err(Error::Model(_)))) {
                tracing::warn!("image model failed: {m}");
                return Ok(Some(Error::Model(m.clone())));
            }
            for (w, r) in chunk.iter().zip(results) {
                match r {
                    Ok(v) => {
                        self.store.put_vector(VecKind::Image, self.image.model_id(), &w.content_hash, &v)?;
                        if crate::library::is_video(&w.abs_path) {
                            self.embed_frames(w, scratch)?;
                        }
                        self.store.mark_done(stage, &w.content_hash, self.image.model_id())?;
                        ok += 1;
                    }
                    Err(_) if !w.abs_path.exists() => {}
                    Err(e) => {
                        tracing::warn!(path = %w.abs_path.display(), "image analysis failed: {e}");
                        self.store.mark_failed(stage, &w.content_hash, &e.to_string())?;
                        bad += 1;
                    }
                }
            }
            stats.image_embedded += ok;
            stats.failed += bad;
            meter.tick(ok, bad);
        }
        Ok(None)
    }

    /// Gets `self.image` ready to take over: looks at every photo with it, beside the vectors search uses now,
    /// then makes it the model of record. Stopping loses nothing; the next run goes on where it was.
    pub fn run_next(&self, cancel: &CancelToken, on_progress: &dyn Fn(Progress)) -> Result<Tier1Stats> {
        self.store.ensure_vec_table(VecKind::Image, self.image.model_id(), self.image.dim())?;
        let mut stats = Tier1Stats::default();
        let scratch = scratch();
        match self.look(Stage::ImageNext, &scratch.0, cancel, on_progress, &mut stats)? {
            Some(e) => Err(e),
            None => self.store.promote_next(self.image.model_id()).map(|()| stats),
        }
    }

    /// Looks at up to 8 moments of a video, so search finds it by its best one. A frame that can't be read is
    /// skipped; the video already has its poster's vector.
    fn embed_frames(&self, w: &WorkItem, scratch: &std::path::Path) -> Result<()> {
        let files = frame_files(w, 8, Some(512), scratch);
        let paths: Vec<_> = files.iter().map(|(_, p)| p.as_path()).collect();
        let frames: Vec<(f64, Vec<f32>)> = files.iter().zip(self.image.embed_images(&paths)).filter_map(|((t, _), r)| r.ok().map(|v| (*t, v))).collect();
        for (_, p) in &files {
            let _ = std::fs::remove_file(p);
        }
        self.store.put_frames(self.image.model_id(), &w.content_hash, &frames)
    }

    /// Finds the faces in each photo, keeps them with a small picture of each, then groups them into people.
    fn find_faces(&self, pass: &FacePass, pool: &rayon::ThreadPool, scratch: &std::path::Path, cancel: &CancelToken, on_progress: &dyn Fn(Progress), stats: &mut Tier1Stats) -> Result<()> {
        let id = pass.finder.model_id();
        let work = self.store.pending(Stage::Faces, id, usize::MAX)?;
        let work = on_this_device(work);
        let mut meter = self.meter(Stage::Faces, work.len(), on_progress);
        if meter.total == 0 {
            return Ok(());
        }
        let _ = std::fs::create_dir_all(pass.crops);
        for chunk in work.chunks(FACE_CHUNK) {
            self.wait(cancel, &meter)?;
            let (videos, chunk): (Vec<&WorkItem>, Vec<&WorkItem>) = chunk.iter().partition(|w| crate::library::is_video(&w.abs_path));
            for w in &videos {
                self.store.mark_done(Stage::Faces, &w.content_hash, id)?;
            }
            let results: Vec<_> = pool.install(|| chunk.par_iter().map(|w| upright(w, scratch).and_then(|p| pass.finder.find(&p))).collect());
            let (mut ok, mut bad) = (videos.len(), 0);
            for (w, r) in chunk.into_iter().zip(results) {
                match r {
                    Ok(found) => {
                        let rows: Vec<NewFace> = found.iter().map(|f| NewFace { rect: f.rect, score: f.score, vector: &f.vector }).collect();
                        let (ids, old) = self.store.put_faces(&w.content_hash, &rows)?;
                        for o in old {
                            let _ = std::fs::remove_file(pass.crops.join(format!("{o}.jpg")));
                        }
                        for (face, f) in ids.iter().zip(&found) {
                            if let Err(e) = f.crop.save_with_format(pass.crops.join(format!("{face}.jpg")), image::ImageFormat::Jpeg) {
                                tracing::warn!("saving a face picture failed: {e}");
                            }
                        }
                        self.store.mark_done(Stage::Faces, &w.content_hash, id)?;
                        stats.faces_read += 1;
                        ok += 1;
                    }
                    Err(_) if !w.abs_path.exists() => {}
                    Err(e) => {
                        tracing::warn!(path = %w.abs_path.display(), "finding faces failed: {e}");
                        self.store.mark_failed(Stage::Faces, &w.content_hash, &e.to_string())?;
                        stats.failed += 1;
                        bad += 1;
                    }
                }
            }
            meter.tick(ok, bad);
        }
        self.store.regroup_faces()
    }

    /// Blocks while the gate says `Wait`, reporting the reason; honours cancellation.
    fn wait(&self, cancel: &CancelToken, meter: &Meter) -> Result<()> {
        let mut waited = false;
        loop {
            cancel.check()?;
            match (self.gate)() {
                Gate::Go => {
                    if waited {
                        meter.paused(None); // clear "Paused" now, not when the first batch (maybe a model load) ends
                    }
                    return Ok(());
                }
                Gate::Wait(reason) => {
                    waited = true;
                    meter.paused(Some(reason));
                    std::thread::sleep(GATE_POLL);
                }
            }
        }
    }

    fn meter<'p>(&self, stage: Stage, total: usize, on_progress: &'p dyn Fn(Progress)) -> Meter<'p> {
        Meter { stage, total, done: 0, failed: 0, start: Instant::now(), on_progress }
    }

    /// Embeds OCR text for the chunk; images without meaningful text are marked done without a vector.
    /// Returns `(embedded, failed)`; a model error fails the chunk's items, not the run.
    fn embed_text_chunk(&self, chunk: &[WorkItem]) -> Result<(usize, usize)> {
        let id = self.text.model_id();
        let mut with_text = Vec::new();
        for w in chunk {
            let text = self.store.ocr_text(&w.content_hash)?.unwrap_or_default();
            if text.chars().filter(|c| !c.is_whitespace()).count() >= MIN_TEXT_CHARS {
                with_text.push((w, text));
            } else {
                self.store.mark_done(Stage::TextEmbed, &w.content_hash, id)?;
            }
        }
        if with_text.is_empty() {
            return Ok((0, 0)); // nothing to read: the text model need not even load
        }
        let texts: Vec<&str> = with_text.iter().map(|(_, t)| t.as_str()).collect();
        let vectors = match self.text.embed_documents(&texts) {
            Ok(v) => v,
            Err(e @ Error::Model(_)) => return Err(e), // the model, not these photos: they stay waiting
            Err(e) => {
                tracing::warn!(items = with_text.len(), "text embedding failed: {e}");
                for (w, _) in &with_text {
                    self.store.mark_failed(Stage::TextEmbed, &w.content_hash, &e.to_string())?;
                }
                return Ok((0, with_text.len()));
            }
        };
        for ((w, _), v) in with_text.iter().zip(&vectors) {
            self.store.put_vector(VecKind::TextQuote, id, &w.content_hash, v)?;
            self.store.mark_done(Stage::TextEmbed, &w.content_hash, id)?;
        }
        Ok((vectors.len(), 0))
    }
}
