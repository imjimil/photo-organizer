# Opal Engine — Plan 1: Model Bake-off + Rust Core (Tier 1 Search) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Pick models from measurements on the owner's real library, then build `opal-core`, a Rust library that scans sources, runs OCR and embeddings, and answers hybrid (exact + meaning + look) searches, with a search-quality regression runner.

**Architecture:** A throwaway Python harness compares candidate models on ~500 real images and writes the chosen models to `eval/models.toml`. A new Rust crate `crates/opal-core` (no Tauri dependency) holds store, library scan, OCR, embedders, query parser, hybrid retrieval with RRF fusion, a resumable Tier 1 job, and an `opal-eval` binary. Every model sits behind a trait with a deterministic fake for tests.

**Tech Stack:** Rust 2021, rusqlite (bundled, FTS5), sqlite-vec, ort 2.x (ONNX Runtime), tokenizers, image, blake3, walkdir, rayon, thiserror, tracing; macOS Vision via objc2 bindings (or `uni-ocr`), Windows.Media.Ocr via the `windows` crate. Python 3 (bake-off only): sentence-transformers, transformers, ocrmac, llama-cpp-python.

**Spec:** `docs/superpowers/specs/2026-11-29-search-engine-design.md`

**Follow-up plans (not in scope here):** Plan 2 — Tier 2 enrichment (VLM), reranker, deep search, `match:` calibration. Plan 3 — Tauri command layer, feature parity (§7), old-DB migration, model download/setup screen, CI installers, removal of `backend/`.

## Global Constraints

- No network access at runtime except model download (Plan 3). No image, text or query leaves the machine.
- Targets: macOS Apple Silicon and Windows 10/11 x64. `opal-core` must compile on both; platform code behind `cfg`.
- No Python in `opal-core` or the shipped app. Python lives only in `eval/bakeoff/`.
- Derived data (OCR, vectors) is keyed by `content_hash` (blake3 of file bytes, hex) so identical files share work.
- Interrupted work must never be redone: per-stage status per `content_hash`.
- Warm search p95 < 600 ms at 10k images (Tier 1 part, before reranking: target < 150 ms).
- Tier 1 for 5,000 images ≤ 15 min on the owner's M4 / 16 GB.
- Model licenses must allow later commercial distribution (MobileCLIP2 excluded).
- RRF constant k = 60.
- `eval/` stores relative paths and labels only, never image content.
- No silent failures: every per-image failure is stored with stage + reason.
- Commits: no Claude co-author or attribution lines (owner's global rule).

## Review Focus

1. **Corrupt, zero-byte, or unsupported files (HEIC, truncated PNG)** in a source → that image is marked failed with stage + reason, and the rest of the scan/index continues. Test in Task 4 and Task 8.
2. **A file renamed or moved within a source, or copied into a second source** → no OCR/embedding is redone; both locations appear in results. Test in Task 4 and Task 8.
3. **A source folder that is temporarily missing (external drive unplugged)** → its images are hidden from search, not deleted, and reappear on rescan. Test in Task 4.
4. **Queries that are empty, only operators, or have an unbalanced quote (`"the sun will`)** → parser never panics; unbalanced quote is treated as plain words. Test in Task 6.
5. **Non-English and emoji text in quotes and queries** → FTS and embeddings handle UTF-8 without panics or byte-boundary slicing bugs. Test in Task 3 and Task 6.

---

### Task 1: Model bake-off (throwaway harness, needs owner input)

This is a spike: minimal tests, not shipped. It produces the decisions the rest of the plan consumes.

**Files:**
- Create: `eval/bakeoff/requirements.txt`, `eval/bakeoff/sample.py`, `eval/bakeoff/run_candidates.py`, `eval/bakeoff/label_server.py`, `eval/bakeoff/label.html`, `eval/bakeoff/report.py`
- Create: `eval/queries.yaml` (owner queries), `eval/labels.jsonl`, `eval/models.toml`, `eval/bakeoff-report.md`
- Modify: `.gitignore` (ignore `eval/bakeoff/.cache/`, `eval/bakeoff/.venv/`)

**Interfaces:**
- Produces `eval/queries.yaml`:
  ```yaml
  - id: q01
    text: "taking a morning jog after your loved one passes away"
    kind: moment        # moment | exact | feeling | visual
    expected: ["Quotes/grief/IMG_0412.png"]   # relative to library root, may be empty
  ```
- Produces `eval/labels.jsonl`: one `{"query_id": "q01", "rel_path": "...", "relevant": 0|1|2}` per line (2 = great, 1 = ok, 0 = not).
- Produces `eval/models.toml` (consumed by Tasks 5 and 9):
  ```toml
  [text_embedder]
  hf_repo = "..."; onnx_file = "..."; tokenizer_file = "tokenizer.json"
  pooling = "last_token" # or "mean" | "cls"
  dim = 1024; max_tokens = 512
  query_prefix = "Instruct: Given a life moment or feeling, retrieve quotes that speak to it\nQuery: "
  doc_prefix = ""
  [image_embedder]
  hf_repo = "..."; vision_onnx = "..."; text_onnx = "..."; image_size = 384; dim = 1152
  [fusion]
  w_fts = 1.0; w_text_vec = 1.0; w_image_vec = 0.5
  ```
  (values above are placeholders; the report fills real ones.)

- [ ] **Step 1: Collect owner inputs.** Ask the owner for the library path and 10–20 queries; write `eval/queries.yaml`. Do not proceed without them.
- [ ] **Step 2: Sample.** `sample.py --library <path> --n 500 --out eval/bakeoff/.cache/sample.txt`: stratified random sample — ~70% images where `ocrmac` finds ≥ 20 chars, ~30% with little/no text; always include every `expected` path from `queries.yaml`.
- [ ] **Step 3: Run candidates.** `run_candidates.py` computes, caching per model under `.cache/`: OCR (ocrmac / Apple Vision), text embeddings for Qwen3-Embedding-0.6B, Qwen3-Embedding-4B, EmbeddingGemma-300M (with each model's documented query instruction), SigLIP 2 Base-16-384 and So400m-16-384 image+text embeddings. Record seconds/image for each on the M4.
- [ ] **Step 4: Measure VLM throughput only.** Run Qwen3-VL-4B and Qwen3-VL-8B (GGUF Q4_K_M + mmproj, llama-cpp-python, Metal) on 30 sample images with the §8 JSON prompt; record seconds/image and save outputs. (Quality evaluation of enrichment belongs to Plan 2; this step feeds the Tier 2 time estimate.)
- [ ] **Step 5: Pool and label.** For each query, pool the top 10 of every config (each text model alone, SigLIP alone, and RRF of FTS + text + image at k = 60). `label_server.py` serves `label.html` on `127.0.0.1` showing thumbnails; keys 0/1/2 append to `eval/labels.jsonl`. Owner labels (~20 min).
- [ ] **Step 6: Report.** `report.py` computes nDCG@10, Recall@20, MRR per config and grid-searches fusion weights in {0.25, 0.5, 1.0, 1.5}. Writes `eval/bakeoff-report.md` with a table and the pick using spec §9.2: highest quality with Tier 1 ≤ 15 min for 5,000 images; prefer the smaller model when nDCG@10 differs by < 2 points. Writes `eval/models.toml`.
- [ ] **Step 7: Check ONNX availability** of the picked text and image models (official or `onnx-community` export). If none exists, export with `optimum-cli export onnx` and note the command in the report. Verify the ONNX output matches PyTorch embeddings (cosine ≥ 0.999 on 10 samples).
- [ ] **Step 8: Owner review.** Show the owner the report table; record their sign-off in the report.
- [ ] **Step 9: Commit**
  ```bash
  git add eval/ .gitignore
  git commit -m "eval: model bake-off harness, owner eval set, chosen models"
  ```

---

### Task 2: Cargo workspace, `opal-core` skeleton, CI

**Files:**
- Create: `Cargo.toml` (workspace: members `src-tauri`, `crates/opal-core`)
- Create: `crates/opal-core/Cargo.toml`, `crates/opal-core/src/lib.rs`, `crates/opal-core/src/error.rs`, `crates/opal-core/src/types.rs`
- Create: `.github/workflows/ci.yml`
- Modify: `src-tauri/Cargo.toml` (no new deps yet; ensure it builds inside the workspace)

**Interfaces:**
- Produces in `types.rs`:
  ```rust
  pub struct ContentHash(pub String);          // blake3 hex, 64 chars
  pub struct SourceId(pub String);             // uuid v4
  pub struct ImageId(pub i64);
  pub enum Stage { Ocr, TextEmbed, ImageEmbed }
  pub enum VecKind { TextQuote, Image }        // Plan 2 adds TextSituation, TextEnrichment
  ```
  All derive `Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize`.
- Produces in `error.rs`: `pub enum Error` (thiserror) with variants `Io`, `Db`, `Image`, `Model`, `Ocr`, `Cancelled`, `NotFound(String)`, `InvalidInput(String)`; `pub type Result<T> = std::result::Result<T, Error>`.

- [ ] **Step 1: Write the failing test** `crates/opal-core/tests/smoke.rs`: `fn content_hash_is_64_hex()` asserts `ContentHash::from_bytes(b"opal").0.len() == 64` and all chars are hex.
- [ ] **Step 2: Run** `cargo test -p opal-core` → FAIL (`from_bytes` missing).
- [ ] **Step 3: Implement** `ContentHash::from_bytes(&[u8]) -> ContentHash` and `ContentHash::from_file(&Path) -> Result<ContentHash>` (streamed blake3, 1 MiB buffer).
- [ ] **Step 4: Run** `cargo test -p opal-core` → PASS; `cargo build --workspace` → succeeds.
- [ ] **Step 5: CI.** `ci.yml`: on push/PR, matrix `macos-latest`, `windows-latest`; steps: checkout, rust stable, cache, `cargo test -p opal-core`, `cargo clippy -p opal-core -- -D warnings`. (`#[ignore]` tests need downloaded models and run locally only.)
- [ ] **Step 6: Commit** `git commit -m "core: cargo workspace, opal-core skeleton, CI"`

---

### Task 3: Store — schema, FTS5, sqlite-vec

**Files:**
- Create: `crates/opal-core/src/store/mod.rs`, `store/schema.sql`, `store/migrate.rs`, `store/vectors.rs`, `store/fts.rs`
- Test: `crates/opal-core/tests/store.rs`

**Interfaces:**
- Consumes: Task 2 types.
- Produces:
  ```rust
  pub struct Store { /* r2d2 or Mutex<Connection>; WAL mode */ }
  impl Store {
    pub fn open(path: &Path) -> Result<Store>;
    pub fn open_in_memory() -> Result<Store>;
    pub fn schema_version(&self) -> Result<u32>;
    // sources
    pub fn add_source(&self, name: &str, path: &Path) -> Result<SourceId>;
    pub fn list_sources(&self) -> Result<Vec<Source>>;        // Source { id, name, path, enabled, online, last_scan_at }
    pub fn set_source_online(&self, id: &SourceId, online: bool) -> Result<()>;
    // images
    pub fn upsert_image(&self, f: &ImageFile) -> Result<ImageId>; // ImageFile { source_id, rel_path, content_hash, size, mtime, width, height }
    pub fn mark_missing(&self, source: &SourceId, seen: &HashSet<String>) -> Result<usize>; // rel_paths not in seen -> deleted_at set
    pub fn images_for_hash(&self, h: &ContentHash) -> Result<Vec<ImageRow>>;  // visible rows only (not deleted)
    pub fn visible_hashes(&self) -> Result<HashSet<ContentHash>>;              // enabled + online source, not deleted
    // stages
    pub fn pending(&self, stage: Stage, limit: usize) -> Result<Vec<WorkItem>>; // WorkItem { content_hash, abs_path }
    pub fn mark_done(&self, stage: Stage, h: &ContentHash, model_id: &str) -> Result<()>;
    pub fn mark_failed(&self, stage: Stage, h: &ContentHash, reason: &str) -> Result<()>;
    pub fn failures(&self) -> Result<Vec<Failure>>;
    // derived data
    pub fn put_ocr(&self, h: &ContentHash, engine: &str, text: &str) -> Result<()>; // also updates FTS
    pub fn ocr_text(&self, h: &ContentHash) -> Result<Option<String>>;
    pub fn ensure_vec_table(&self, kind: VecKind, model_id: &str, dim: usize) -> Result<()>;
    pub fn put_vector(&self, kind: VecKind, model_id: &str, h: &ContentHash, v: &[f32]) -> Result<()>;
    pub fn knn(&self, kind: VecKind, model_id: &str, q: &[f32], k: usize) -> Result<Vec<(ContentHash, f32)>>; // cosine distance
    pub fn fts(&self, q: &FtsQuery, k: usize) -> Result<Vec<(ContentHash, f64)>>; // FtsQuery { phrases: Vec<String>, words: Vec<String> }
  }
  ```
- Schema (spec §11, Tier 1 subset): `schema_version`, `sources` (+`online`), `images` (unique `(source_id, rel_path)`, `deleted_at`), `stage_status (content_hash, stage, model_id, status, error, updated_at, PK(content_hash, stage))`, `ocr (content_hash PK, engine, text)`, `fts_text` (FTS5, `tokenize='trigram'`, columns `content_hash UNINDEXED, text`), vec0 tables named `vec_<kind>_<model_slug>` with `embedding float[dim] distance_metric=cosine`. Images whose source is offline or `deleted_at` set are excluded from `pending`, `knn` callers filter via `visible_hashes()`.

- [ ] **Step 1: Write failing tests** in `tests/store.rs`:
  - `open_twice_is_idempotent` — open same temp file twice; `schema_version()` equal and ≥ 1.
  - `fts_finds_phrase_and_partial_word` — `put_ocr(h1, "vision", "The sun will rise again")`; `fts(phrases=["sun will rise"])` returns `[h1]`; `fts(words=["risi"])` is empty, `fts(words=["rise"])` returns `[h1]`.
  - `fts_handles_unicode` — text `"Ne me quitte pas 💔 — 心"`; `fts(words=["quitte"])` → `[h1]`, `fts(words=["💔"])` does not panic.
  - `knn_orders_by_cosine` — dim 3, vectors `[1,0,0]`, `[0.9,0.1,0]`, `[0,1,0]`; query `[1,0,0]` returns order h1, h2, h3.
  - `failed_stage_is_not_pending_and_is_listed` — `mark_failed(Ocr, h, "decode error")`; `pending(Ocr)` excludes h; `failures()` contains `(h, Ocr, "decode error")`.
  - `offline_source_hidden_not_deleted` — `set_source_online(s, false)` → its hashes absent from `visible_hashes()`; back online → present; rows still exist throughout.
- [ ] **Step 2: Run** `cargo test -p opal-core --test store` → FAIL.
- [ ] **Step 3: Implement** `Store` per the interface. Register sqlite-vec with `sqlite3_auto_extension(sqlite_vec::sqlite3_vec_init)` before opening; WAL + `synchronous=NORMAL`; migrations as ordered SQL strings applied in a transaction keyed on `schema_version`. FTS queries: escape user text by wrapping each phrase/word in double quotes (doubling inner quotes); trigram needs ≥ 3 chars — shorter words fall back to `LIKE` over `ocr.text`.
- [ ] **Step 4: Run** tests → PASS on macOS; push and confirm CI green on Windows.
- [ ] **Step 5: Commit** `git commit -m "core: sqlite store with fts5 trigram and sqlite-vec"`

---

### Task 4: Library scan (sources, hashing, thumbnails)

**Files:**
- Create: `crates/opal-core/src/library/mod.rs`, `library/scan.rs`, `library/thumbs.rs`
- Test: `crates/opal-core/tests/scan.rs`, fixtures `crates/opal-core/tests/fixtures/` (generated by `tests/fixtures/make.rs` helper at test time — write PNGs with the `image` crate; one zero-byte `broken.png`, one truncated `half.jpg`)

**Interfaces:**
- Consumes: `Store` (Task 3).
- Produces:
  ```rust
  pub const IMAGE_EXTENSIONS: &[&str] = &["png","jpg","jpeg","webp","gif","bmp"];
  pub struct ScanReport { pub added: usize, pub unchanged: usize, pub moved_or_copied: usize, pub missing: usize, pub failed: usize }
  pub fn scan_source(store: &Store, source: &Source, cancel: &CancelToken) -> Result<ScanReport>;
  pub fn ensure_thumbnail(cache_dir: &Path, h: &ContentHash, src: &Path, max_edge: u32) -> Result<PathBuf>; // webp, max_edge 512
  pub struct CancelToken(Arc<AtomicBool>); impl CancelToken { pub fn new()->Self; pub fn cancel(&self); pub fn is_cancelled(&self)->bool }
  ```
- Behaviour: walk with `walkdir`, skip hidden files and dirs; skip rehash when `(rel_path, size, mtime)` unchanged; hash + read dimensions with `image::image_dimensions` in parallel (`rayon`); undecodable files are upserted and `mark_failed(Stage::Ocr, h, "unreadable image: <err>")`; source root missing → `set_source_online(false)` and return without marking anything missing.

- [ ] **Step 1: Write failing tests:**
  - `scan_adds_images_and_ignores_non_images` — 3 PNG + 1 `.txt` → `added == 3`.
  - `rescan_unchanged_skips_hashing` — second scan `unchanged == 3, added == 0`.
  - `rename_reuses_hash` — rename a file; rescan → `moved_or_copied == 1`, `missing == 1`; `images_for_hash` returns only the new path; its stage statuses are untouched.
  - `copy_into_second_source_shares_hash` — same bytes in source B → `images_for_hash(h).len() == 2`, one `pending(Ocr)` item for h.
  - `broken_files_fail_without_stopping_scan` — `broken.png` + `half.jpg` + 2 good → `failed == 2`, `added == 4`, `failures()` reasons mention the file.
  - `missing_root_marks_offline_not_deleted` — delete source dir; scan → `Ok`, source `online == false`, image rows retain `deleted_at IS NULL`.
  - `cancel_stops_early` — cancel before scan → `Err(Error::Cancelled)`.
- [ ] **Step 2: Run** `cargo test -p opal-core --test scan` → FAIL.
- [ ] **Step 3: Implement** `scan_source` and `ensure_thumbnail` (resize with `image::imageops::FilterType::Lanczos3`, encode webp; write to temp then rename).
- [ ] **Step 4: Run** tests → PASS.
- [ ] **Step 5: Commit** `git commit -m "core: incremental library scan and thumbnails"`

---

### Task 5: OCR (trait, macOS Vision, Windows OCR, fake)

**Files:**
- Create: `crates/opal-core/src/ocr/mod.rs`, `ocr/macos.rs`, `ocr/windows.rs`, `ocr/fake.rs`
- Test: `crates/opal-core/tests/ocr.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct OcrText { pub text: String, pub confidence: f32 }  // lines joined with "\n", confidence = mean line confidence
  pub trait Ocr: Send + Sync { fn engine_id(&self) -> &str; fn recognize(&self, path: &Path) -> Result<OcrText>; }
  pub fn native_ocr() -> Result<Box<dyn Ocr>>;   // VisionOcr on macOS ("apple-vision"), WinOcr on Windows ("windows-media-ocr")
  pub struct FakeOcr(pub HashMap<PathBuf, String>);
  ```
- macOS: `VNRecognizeTextRequest`, `recognitionLevel = accurate`, `usesLanguageCorrection = true`, `automaticallyDetectsLanguage = true`. Windows: `OcrEngine::TryCreateFromUserProfileLanguages`, image decoded via `BitmapDecoder`; images wider/taller than `OcrEngine::MaxImageDimension` are downscaled first. Lines are ordered top-to-bottom, left-to-right.

- [ ] **Step 1: Write failing tests:** fixture helper renders `"KEEP GOING"` and `"the sun will rise"` into PNGs (white background, 48 px, bundled OFL font `tests/fixtures/Inter-Regular.ttf` via `ab_glyph` + `imageproc`).
  - `native_ocr_reads_rendered_text` — normalized (lowercase, collapsed whitespace) output contains `"keep going"`; second contains `"the sun will rise"`.
  - `native_ocr_blank_image_is_empty_not_error` — blank PNG → `Ok`, `text.trim().is_empty()`.
  - `native_ocr_huge_image_is_downscaled` — 12000×200 PNG → `Ok` (no panic/error).
- [ ] **Step 2: Run** `cargo test -p opal-core --test ocr` → FAIL.
- [ ] **Step 3: Implement** per interface with `cfg(target_os)` modules.
- [ ] **Step 4: Run** tests → PASS on macOS; CI green on Windows (the Windows runner has en-US OCR installed; if not, CI step installs `Language.OCR~~~en-US~0.0.1.0` via `Add-WindowsCapability`).
- [ ] **Step 5: Commit** `git commit -m "core: native OCR on macOS and Windows"`

---

### Task 6: Query parser (port of `search.py`)

**Files:**
- Create: `crates/opal-core/src/search/mod.rs`, `search/parse.rs`
- Test: `crates/opal-core/tests/parse.rs`

**Interfaces:**
- Produces:
  ```rust
  pub enum MatchLevel { Broad, Balanced, Strict }
  pub enum SearchMode { Meaning, Exact, Hybrid, FilterOnly }
  pub struct SearchPlan {
    pub raw: String, pub meaning_text: String,
    pub exact_phrases: Vec<String>, pub include_words: Vec<String>, pub exclude_words: Vec<String>,
    pub include_folders: Vec<String>, pub exclude_folders: Vec<String>,
    pub has_text: Option<bool>, pub date_after: Option<String>, pub date_before: Option<String>,
    pub match_level: MatchLevel, pub mode: SearchMode,
  }
  pub fn parse(raw: &str) -> SearchPlan;
  ```
  Serialize with `serde(rename_all = "snake_case")`; the field `meaning_text` serializes as `vibe_text` and `Meaning` as `"vibe"` to stay compatible with `frontend/src/api/client.ts` `SearchPlanSummary`.

- [ ] **Step 1: Write failing tests:** port every case in `backend/opal/tests/test_search.py` (quoted phrase, `exact:`, `+`/`-` and `include:`, `in:`/`-in:`, `after:`/`before:`, `during:2024` → `2024-01-01`..`2025-01-01`, `during:2024-12` → `2024-12-01`..`2025-01-01`, `has:text`/`visual`, `match:strict` + meaning text, filter-only, hybrid). Add:
  - `empty_query_is_filter_only` — `parse("")` and `parse("   ")` → `FilterOnly`, no panic.
  - `unbalanced_quote_becomes_words` — `parse("\"the sun will")` → `meaning_text == "the sun will"`, `exact_phrases` empty.
  - `unicode_query` — `parse("心 \"ne me quitte\" -💔")` → `exact_phrases == ["ne me quitte"]`, `exclude_words == ["💔"]`, `meaning_text == "心"`.
  - `lone_dash_and_plus_are_words` — `parse("- +")` does not panic; both ignored.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** `parse` with a char-iterator tokenizer (no byte slicing).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `git commit -m "core: search query parser"`

---

### Task 7: Embedders (traits, ONNX text, SigLIP 2, fakes)

**Files:**
- Create: `crates/opal-core/src/embed/mod.rs`, `embed/text_onnx.rs`, `embed/siglip.rs`, `embed/fake.rs`, `crates/opal-core/src/models/mod.rs`
- Test: `crates/opal-core/tests/embed.rs`

**Interfaces:**
- Consumes: `eval/models.toml` format (Task 1).
- Produces:
  ```rust
  pub trait TextEmbedder: Send + Sync {
    fn model_id(&self) -> &str; fn dim(&self) -> usize;
    fn embed_documents(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;  // L2-normalized
    fn embed_query(&self, q: &str) -> Result<Vec<f32>>;                   // applies query_prefix
  }
  pub trait ImageEmbedder: Send + Sync {
    fn model_id(&self) -> &str; fn dim(&self) -> usize;
    fn embed_images(&self, paths: &[&Path]) -> Result<Vec<Result<Vec<f32>>>>; // per-image result
    fn embed_text(&self, q: &str) -> Result<Vec<f32>>;
  }
  pub struct ModelConfig { /* parsed models.toml */ }
  impl ModelConfig { pub fn load(path: &Path) -> Result<Self>; }
  pub fn load_text_embedder(cfg: &ModelConfig, models_dir: &Path) -> Result<Box<dyn TextEmbedder>>;
  pub fn load_image_embedder(cfg: &ModelConfig, models_dir: &Path) -> Result<Box<dyn ImageEmbedder>>;
  pub struct FakeTextEmbedder { pub dim: usize }   // hashes words into buckets, normalized; same words => close vectors
  pub struct FakeImageEmbedder { pub dim: usize }  // vector from file hash
  ```
- `ort` execution providers: CoreML on macOS, DirectML on Windows, CPU fallback. Pooling per config (`last_token` | `mean` | `cls`). `model_id` = `"<hf_repo>@<onnx_file>"`. Texts truncated to `max_tokens`. Batch size 32 text, 16 images; empty text → zero-length skip (caller does not embed empty OCR).

- [ ] **Step 1: Write failing tests:**
  - `fake_text_similar_words_closer` — cosine(fake("lost my mother"), fake("my mother is lost")) > cosine(fake("lost my mother"), fake("pizza recipe")).
  - `#[ignore] real_text_embedder_semantics` (needs `OPAL_MODELS_DIR`) — cosine(query("taking a jog after my mom died"), doc("Grief is love with nowhere to go")) > cosine(same query, doc("Best pizza in town")); vectors normalized (|‖v‖−1| < 1e-3); `dim()` equals config.
  - `#[ignore] real_text_matches_python` — for 5 strings in `eval/bakeoff/.cache/parity.json` (written in Task 1 Step 7), cosine with PyTorch vector ≥ 0.999.
  - `#[ignore] real_siglip_text_to_image` — fixture red-square PNG vs blue-square PNG: `embed_text("a red square")` closer to red image.
  - `#[ignore] siglip_bad_image_is_per_item_error` — `embed_images([good, broken.png])` → `[Ok, Err]`.
- [ ] **Step 2: Run** `cargo test -p opal-core --test embed` → FAIL; with models: `OPAL_MODELS_DIR=~/opal-models cargo test -p opal-core --test embed -- --include-ignored` → FAIL.
- [ ] **Step 3: Implement** per interface. SigLIP preprocessing: resize to `image_size` (bicubic), normalize mean/std 0.5, NCHW f32.
- [ ] **Step 4: Run** both commands → PASS.
- [ ] **Step 5: Commit** `git commit -m "core: onnx text and siglip image embedders"`

---

### Task 8: Tier 1 job pipeline (resumable)

**Files:**
- Create: `crates/opal-core/src/jobs/mod.rs`, `jobs/tier1.rs`
- Test: `crates/opal-core/tests/tier1.rs`

**Interfaces:**
- Consumes: `Store`, `Ocr`, `TextEmbedder`, `ImageEmbedder`, `CancelToken`.
- Produces:
  ```rust
  pub struct Progress { pub stage: Stage, pub done: usize, pub total: usize, pub failed: usize, pub images_per_sec: f32 }
  pub struct Tier1Stats { pub ocr: usize, pub text_embedded: usize, pub image_embedded: usize, pub failed: usize }
  pub struct Tier1<'a> { pub store: &'a Store, pub ocr: &'a dyn Ocr, pub text: &'a dyn TextEmbedder, pub image: &'a dyn ImageEmbedder }
  impl Tier1<'_> { pub fn run(&self, cancel: &CancelToken, on_progress: &dyn Fn(Progress)) -> Result<Tier1Stats>; }
  ```
- Order per batch of 64 pending hashes: OCR (parallel, rayon, 4 threads) → image embed (batched) → text embed (only when OCR text has ≥ 3 non-space chars; others get `mark_done(TextEmbed, "skipped:no_text")`). Each item's stage is marked done/failed individually right after it completes, so a crash loses at most the in-flight batch. Progress emitted at most every 250 ms. A stage done with a different `model_id` than the loaded model counts as pending (model upgrade).

- [ ] **Step 1: Write failing tests** (fakes only):
  - `run_indexes_everything` — 10 fixtures → `ocr == 10`, image vectors 10, text vectors for images with text only.
  - `resume_does_not_redo_work` — wrap FakeOcr in a counting decorator; cancel after 4 items via the progress callback; run again → total OCR calls == 10 (not 14).
  - `failing_image_does_not_stop_batch` — FakeOcr returns `Err` for one path → `failed == 1`, others done, `failures()` has stage `Ocr`.
  - `model_change_reembeds` — run with `FakeTextEmbedder` id `"a"`, then id `"b"` → second run text-embeds all text images again, OCR calls unchanged.
  - `shared_hash_processed_once` — two paths, same bytes → OCR called once.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** `Tier1::run`.
- [ ] **Step 4: Run** → PASS. Then real-model throughput check: `cargo run -p opal-core --release --example tier1_bench -- --library <owner path> --limit 500` prints images/sec; must project ≤ 15 min for 5,000 images. Record the number in `eval/bakeoff-report.md`.
- [ ] **Step 5: Commit** `git commit -m "core: resumable tier1 indexing pipeline"`

---

### Task 9: Hybrid search engine (retrieval, filters, RRF)

**Files:**
- Create: `crates/opal-core/src/search/engine.rs`, `search/fusion.rs`, `search/filters.rs`
- Test: `crates/opal-core/tests/search.rs`

**Interfaces:**
- Consumes: `SearchPlan` (Task 6), `Store` (Task 3), embedders (Task 7), fusion weights from `ModelConfig`.
- Produces:
  ```rust
  pub struct MatchKinds { pub exact: bool, pub fts: bool, pub text_vec: bool, pub image_vec: bool }
  pub struct Hit { pub image_id: ImageId, pub content_hash: ContentHash, pub rel_path: String, pub score: f32, pub kinds: MatchKinds }
  pub fn rrf(lists: &[(f32, Vec<ContentHash>)], k: f32) -> Vec<(ContentHash, f32)>; // score = Σ w / (k + rank), rank from 1
  pub struct SearchEngine<'a> { pub store: &'a Store, pub text: &'a dyn TextEmbedder, pub image: &'a dyn ImageEmbedder, pub weights: FusionWeights }
  impl SearchEngine<'_> { pub fn search(&self, plan: &SearchPlan, limit: usize) -> Result<Vec<Hit>>; }
  ```
- Retrieval depth 100 per list. Filters (folders, dates via `mtime`, `has_text`, exclude words on OCR text + rel_path, offline/deleted) applied to candidates before fusion. Hits with any exact-phrase match are ordered before all others. A hash with several paths yields one `Hit` per visible path. `FilterOnly` returns most recent by `mtime`. `match_level` is ignored in this plan (calibrated in Plan 2).

- [ ] **Step 1: Write failing tests** (fake embedders, in-memory store seeded with OCR text):
  - `rrf_matches_hand_computed` — lists `[(1.0,[a,b]),(1.0,[b,c])]`, k=60 → b first with score `1/62+1/61`.
  - `exact_phrase_ranks_first` — query `"\"sun will rise\" hope"` → the phrase match is `hits[0]` with `kinds.exact`.
  - `meaning_query_uses_text_vectors` — FakeText: query `"mother lost"` returns the image whose OCR is `"I lost my mother in spring"` above unrelated ones.
  - `text_free_image_found_by_image_vectors` — an image with no OCR text is reachable via `image_vec`.
  - `filters_apply` — `in:Grief`, `-word`, `has:text`, `before:` each exclude the right fixtures.
  - `offline_source_excluded` — images from an offline source never appear.
  - `latency_under_budget` — 10,000 synthetic rows (fake dim 256) → p95 of 50 searches < 150 ms in `--release` (`#[ignore]`, run explicitly).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p opal-core --test search` and `cargo test -p opal-core --release --test search -- --ignored latency_under_budget` → PASS.
- [ ] **Step 5: Commit** `git commit -m "core: hybrid search with rrf fusion and filters"`

---

### Task 10: `opal-eval` — search-quality regression runner

**Files:**
- Create: `crates/opal-core/src/bin/opal-eval.rs`, `crates/opal-core/src/eval.rs`
- Create: `eval/baseline.json` (written by first run)
- Test: `crates/opal-core/tests/eval_metrics.rs`

**Interfaces:**
- Consumes: `eval/queries.yaml`, `eval/labels.jsonl` (Task 1), `SearchEngine` (Task 9), `Tier1` (Task 8).
- Produces:
  ```rust
  pub fn ndcg_at(k: usize, ranked: &[String], gains: &HashMap<String, u8>) -> f64;
  pub fn recall_at(k: usize, ranked: &[String], gains: &HashMap<String, u8>) -> f64; // relevant = gain >= 1
  pub fn mrr(ranked: &[String], gains: &HashMap<String, u8>) -> f64;
  pub struct EvalReport { pub per_query: Vec<QueryScore>, pub mean_ndcg10: f64, pub mean_recall20: f64, pub mean_mrr: f64, pub p95_ms: f64 }
  ```
  CLI: `opal-eval --library <path> --db <path> --models-dir <dir> [--baseline eval/baseline.json] [--update-baseline]`. Indexes the library with Tier 1 if needed, runs all queries, prints a table, exits 1 if `mean_ndcg10` is more than 0.02 below baseline.

- [ ] **Step 1: Write failing tests:** `ndcg_perfect_is_one`, `ndcg_hand_computed` (gains [2,0,1] at ranks 1..3 vs ideal [2,1,0] → value to 4 decimals computed with `(2^g−1)/log2(i+1)`), `recall_and_mrr_hand_computed`, `regression_exit_code` (baseline 0.70, current 0.67 → `should_fail == true`; 0.69 → false).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** metrics and CLI.
- [ ] **Step 4: Run** tests → PASS. Run on the owner's library: `cargo run -p opal-core --release --bin opal-eval -- --library <path> --db /tmp/opal-eval.db --models-dir ~/opal-models --update-baseline`. Confirm `mean_ndcg10` is within 0.02 of the bake-off's best RRF config (same models, same weights); if not, investigate pooling/prefix/normalization parity before continuing.
- [ ] **Step 5: Commit** `git add eval/baseline.json crates/opal-core && git commit -m "core: search quality eval runner and baseline"`

---

## Done when

- `cargo test -p opal-core` green on macOS and Windows CI.
- `opal-eval` on the owner's library matches the bake-off result and is saved as baseline.
- Tier 1 benchmark projects ≤ 15 min for 5,000 images on the M4.
- Owner has seen the bake-off report and the eval numbers.
