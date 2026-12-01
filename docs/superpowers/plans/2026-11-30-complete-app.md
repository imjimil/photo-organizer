# Opal Complete App Implementation Plan (Plan 3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the working engine + v2 UI into a complete, crash-safe daily app: bounded memory, first-run model setup, watched folders, HEIC support, similar & duplicates, sort/shuffle, needs-attention list, logs/diagnostics, native menus.

**Architecture:** All new behaviour lands in `opal-core` (testable, no Tauri) and is exposed through thin commands in `src-tauri/src/commands.rs`; the React app gains a setup screen, similar strip, duplicates view, sort menu and attention list. A single `Engine` owns model lifetimes and enforces "one heavy job at a time".

**Tech Stack:** Rust (rusqlite, ort, notify-debouncer-full, ureq+rustls, sha2, tracing, tracing-appender, sysinfo, trash, objc2-image-io/core-graphics on macOS), Tauri 2 (+ window-state, single-instance plugins), React 19 + TS + Vite, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-29-search-engine-design.md` (§7 parity, §8 politeness, §12 models on disk, §13 errors), `DESIGN.md`, `PRODUCT.md`.

## Roadmap (this plan is 1 of 3 remaining)

| Plan | Scope | Why this order |
|---|---|---|
| **3 — Complete app (this)** | memory, setup, watch, HEIC, similar, duplicates, sort, attention, logs, menus | UI/UX + functionality first; makes the Mac safe for Plan 4 |
| 4 — Deep reading (Tier 2) | local VLM enrichment (themes/situations), reranker, deep search; must cut 11.6 s/img first | Biggest quality gain (q18 0.21), heaviest on memory, needs Task 1 here |
| 5 — Ship | Developer ID signing + notarization (owner has Apple account), Windows NSIS/MSI, Tauri updater, release CI | Last: wraps a finished app |

## Global Constraints

- 16 GB Mac must never swap-thrash: at most one model-heavy job at a time; peak RSS during search-only use ≤ 4.5 GB; image-tower (1.7 GB file) loaded only while the image stage runs.
- No network except model downloads from `https://huggingface.co` at the pinned revisions below; no user data in requests.
- Models: text `onnx-community/embeddinggemma-300m-ONNX` rev `5090578d9565bb06545b4552f76e6bc2c93e4a66`; image `onnx-community/siglip2-so400m-patch16-384-ONNX` rev `29f74e673c298fd07482d8e20138179282001eb7`. Existing vector `model_id`s (`hf_repo@onnx_file`, `hf_repo@vision_onnx`) must not change, so no re-index.
- Copy is sentence case, Apple-style: "Add Folder…", "Show Similar", "Needs Attention", "Move to Trash…". No cute copy.
- User files are never modified; the only file-changing action is "Move to Trash…" (system Trash, recoverable) behind a confirmation.
- `cargo clippy --all-targets -- -D warnings`, `npx eslint src`, `npx vitest run`, `npm run build` stay clean after every task.
- During QA run only one of: cargo build/test, the app, an indexing run. Check `memory_pressure` before each.
- No Claude attribution in commits.

## Review Focus

1. Search typed while indexing loads the image tower → search still works and RSS stays ≤ ~6.5 GB (vision + search sessions), never two vision towers. Test `models_load_vision_once` in Task 1.
2. Download interrupted mid-file (quit, network drop) → next launch resumes from the partial `.part` with HTTP Range and the sha256 still verifies; corrupted file is deleted and re-fetched. Test `resume_and_verify` in Task 2.
3. Burst of 500 files copied into a watched folder → one debounced scan, not 500; a change during a running index queues exactly one rerun. Test `burst_triggers_one_rescan` in Task 3.
4. A watched folder on an unplugged drive / deleted folder → no crash, source shows "Not connected", watcher re-arms on rescan. Test `missing_root_does_not_fail_watch` in Task 3.
5. Duplicate group where every copy is a favorite or in an album → "Move to Trash…" keeps the one with collections membership and never trashes the last copy. Test `trash_plan_keeps_one` in Task 6.

---

### Task 1: Bounded model memory and polite indexing

**Files:**
- Modify: `crates/opal-core/src/embed/{mod.rs,siglip.rs}`, `crates/opal-core/src/models/mod.rs`, `crates/opal-core/src/jobs/tier1.rs`, `crates/opal-core/src/search/engine.rs`, `crates/opal-core/src/bin/opal-eval.rs`, `crates/opal-core/src/eval.rs`
- Create: `crates/opal-core/src/sys.rs` (memory + battery probes)
- Modify: `src-tauri/src/engine.rs`
- Test: `crates/opal-core/tests/models.rs`, `crates/opal-core/tests/tier1.rs`

**Interfaces — Produces:**
- Split trait: `pub trait ImageEmbedder { model_id, dim, embed_images }` (vision only) and `pub trait ImageTextEmbedder: Send + Sync { fn model_id(&self) -> &str; fn dim(&self) -> usize; fn embed_text(&self, q: &str) -> Result<Vec<f32>>; }`. Both SigLIP halves report the same id `format!("{hf_repo}@{vision_onnx}")`.
- `models::load_image_text_embedder(cfg, dir) -> Result<Box<dyn ImageTextEmbedder>>`, `models::load_image_embedder` now loads the vision tower only.
- `SearchEngine { store, text: &dyn TextEmbedder, image_text: &dyn ImageTextEmbedder, weights }`.
- `sys::available_memory() -> u64` (bytes, via `sysinfo`), `sys::on_battery() -> bool` (macOS `IOPSCopyPowerSourcesInfo` via `pmset -g batt` parse is acceptable; Windows `GetSystemPowerStatus`).
- `Tier1` gains `pub gate: &'a dyn Fn() -> Gate` where `pub enum Gate { Go, Wait(&'static str) }`; before each batch, while `Wait(reason)` → emit progress with `paused: Some(reason)`, sleep 2 s, re-check cancel.
- `Progress` gains `paused: Option<&'static str>`.
- Engine (`src-tauri`): `search_models: Mutex<Option<(Arc<SearchModels>, Instant)>>` with `SearchModels { text, image_text, weights }`; vision tower loaded inside `run_index` right before the image stage and dropped when the job ends. A background ticker drops `search_models` after 10 min unused. Indexing threads set macOS QoS `QOS_CLASS_UTILITY` (`libc::pthread_set_qos_class_self_np`).
- Gate policy: `Wait("Paused on battery")` if `on_battery()` and setting `index_on_battery` false; `Wait("Waiting for free memory")` if `available_memory() < 1.5 GiB`.
- `IndexStatus` gains `paused: Option<String>`; settings stored in a new `settings` table (`key TEXT PRIMARY KEY, value TEXT`) via `Store::setting(key) -> Result<Option<String>>`, `Store::set_setting(key, value)` (migration 3).

- [ ] **Step 1: Failing tests**
  - `tier1_waits_while_gated`: fake models, gate returns `Wait("x")` for the first 2 calls then `Go` → run completes, progress saw `paused == Some("x")`, all items done.
  - `split_embedders_share_model_id` (`#[ignore]` real-model test, run locally): `load_image_embedder(..).model_id() == load_image_text_embedder(..).model_id()`.
  - `settings_roundtrip`: `set_setting("index_on_battery","1")` then `setting(..) == Some("1")`; unknown key → `None`.
- [ ] **Step 2:** `cargo test -p opal-core` → the three fail to compile/fail.
- [ ] **Step 3:** Implement split SigLIP (`SiglipVision`, `SiglipText`), `sys.rs`, gate, migration 3, update `SearchEngine`, eval runner, and the Tauri `Engine` lifetimes + idle ticker + QoS.
- [ ] **Step 4:** Tests pass; clippy clean. Measure: launch app, run one search with no indexing → `ps -o rss` of `opal` ≤ 4.5 GB; record numbers in commit message.
- [ ] **Step 5:** Commit `core+app: split SigLIP towers, load vision only while indexing, idle unload, gate indexing on battery and free memory`.

### Task 2: First-run model setup (download, verify, resume)

**Files:**
- Create: `crates/opal-core/src/models/download.rs`, `crates/opal-core/src/models/manifest.rs`
- Modify: `crates/opal-core/src/models/mod.rs`, `src-tauri/src/{engine.rs,commands.rs,lib.rs}`, `frontend/src/api.ts`, `frontend/src/dev/mock.ts`
- Create: `frontend/src/components/Setup.tsx`; Modify `frontend/src/App.tsx`, `frontend/src/styles/app.css`
- Test: `crates/opal-core/tests/download.rs`

**Interfaces — Produces:**
- `pub struct ModelFile { repo: &'static str, rev: &'static str, path: &'static str, size: u64, sha256: &'static str }`; `pub const TIER1: &[ModelFile]` with these 7 entries (size, sha256):
  - gemma `tokenizer.json` 20323312 `4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47`
  - gemma `onnx/model.onnx` 479932 `ea91fd315a7c152d427d231746f0f811a1ac93beaba656abfdf2b24e091265e4`
  - gemma `onnx/model.onnx_data` 1234521088 `ef835ae565d8695236652475903078e8ed794c7c35faf1164d78ec3238e8a88d`
  - siglip `tokenizer.json` 34363039 `cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322`
  - siglip `onnx/text_model.onnx` 599026 `1be6a35f94aa0d1aa15024569ccb7637c7157809624922e50e22d746d43745a5`
  - siglip `onnx/text_model.onnx_data` 2831131584 `80d50b22c6a56758717e6acdbf03f3e564b3a701d152b6741d8b62181cae7983`
  - siglip `onnx/vision_model.onnx` 1713609535 `e3f730b2a37c69ac08c2159fe3c7fab97f23fbe3f32319f9953375ba82ecb1e6`
- `pub fn missing(dir: &Path, files: &[ModelFile]) -> Vec<&ModelFile>` (size check only; full hash only after download).
- `pub fn download(dir, files, fetch: &dyn Fetch, cancel, on_progress: &dyn Fn(DownloadProgress)) -> Result<()>`; `pub trait Fetch { fn get(&self, url: &str, from: u64) -> Result<Box<dyn Read>>; }` with `UreqFetch` (rustls, `Range: bytes={from}-`). Writes `<file>.part`, renames after sha256 matches; mismatch → delete `.part`, `Error::Model("checksum mismatch for …")`.
- `DownloadProgress { file: String, done: u64, total: u64 }` (total = sum of all missing).
- Models dir resolution (Engine): `OPAL_MODELS_DIR` → `~/opal-models` if `missing()` is empty there → `app_data_dir/models`.
- Commands: `model_status() -> { ready: bool, missingBytes: u64, dir: String }`, `download_models()` (spawns, emits `model-download` events `{file, done, total, error?}`), `cancel_download()`.
- UI `Setup.tsx`: shown before Welcome when `!ready`. Title "Download the search models", body "Opal reads and understands your quotes on this Mac. It needs about 6.4 GB of models, downloaded once from Hugging Face. Your images never leave this Mac.", primary "Download", progress bar with "2.1 GB of 6.4 GB", "Cancel", error state with "Try Again".

- [ ] **Step 1: Failing tests** with an in-memory `Fetch` fake serving byte vectors:
  - `downloads_and_verifies`: two files → both exist with right bytes, no `.part` left.
  - `resume_and_verify`: pre-write first half to `.part`; fake asserts `from == half` → final file verifies.
  - `bad_checksum_is_removed`: fake serves wrong bytes → `Err` containing "checksum", no `.part`, no final file.
  - `missing_reports_only_absent_or_wrong_size`.
- [ ] **Step 2:** Run → fail.
- [ ] **Step 3:** Implement core, commands, Setup screen and mock (`ready` toggled via `?setup=1`).
- [ ] **Step 4:** Tests pass; screenshot Setup light/dark via mock; on the real app confirm `model_status().ready` is true using `~/opal-models` (no download).
- [ ] **Step 5:** Commit `models: pinned manifest, resumable verified download, setup screen`.

### Task 3: Watched folders

**Files:**
- Create: `crates/opal-core/src/library/watch.rs`; Modify `library/mod.rs`, `src-tauri/src/engine.rs`
- Test: `crates/opal-core/tests/watch.rs`

**Interfaces — Produces:**
- `pub struct Watcher` with `pub fn start(roots: Vec<PathBuf>, debounce: Duration, on_change: Box<dyn Fn() + Send>) -> Result<Watcher>` (notify-debouncer-full, recursive; ignores hidden files and non-image extensions; missing roots are skipped, not errors). Drop stops it.
- Engine: `watcher: Mutex<Option<Watcher>>`, re-armed after `add_source`, `remove_source` and each index run; debounce 3 s. `start_index` while running sets `rerun: AtomicBool`; job loop runs once more if set.

- [ ] **Step 1: Failing tests:** `burst_triggers_one_rescan` (write 50 png files in a temp root within 200 ms, debounce 500 ms → callback count == 1 after 1.5 s); `hidden_and_non_images_ignored` (`.DS_Store`, `notes.txt` → 0 calls); `missing_root_does_not_fail_watch`.
- [ ] **Step 2:** Run → fail. **Step 3:** Implement + Engine wiring + rerun flag. **Step 4:** Pass; manual: drop a screenshot into the demo folder with the app open → appears within ~10 s.
- [ ] **Step 5:** Commit `library: watch folders, debounced incremental rescan`.

### Task 4: HEIC, HEIF, AVIF, TIFF

**Files:**
- Create: `crates/opal-core/src/library/decode.rs` (+ `decode/macos.rs`, `decode/windows.rs`)
- Modify: `library/scan.rs`, `library/thumbs.rs`, `embed/siglip.rs` (all `image::open` → `decode::open`); `Cargo.toml` (`image` feature `tiff`; macOS `objc2-image-io`, `objc2-core-graphics`)
- Test: `crates/opal-core/tests/decode.rs`

**Interfaces — Produces:** `pub fn open(path: &Path) -> Result<DynamicImage>`: `image` crate for its formats; for `heic|heif|avif` → macOS ImageIO (`CGImageSourceCreateWithURL` → `CGImageSourceCreateImageAtIndex` with `kCGImageSourceCreateThumbnailWithTransform` orientation applied → draw into RGBA8 `CGBitmapContext`), Windows `BitmapDecoder` (needs HEIF extension; on failure error text "HEIC needs the HEIF Image Extensions from the Microsoft Store"). `pub fn dimensions(path) -> Result<(u32,u32)>` same dispatch. Scan no longer flags these formats as unsupported.

- [ ] **Step 1: Failing tests (macOS cfg):** create PNG fixture, convert with `sips -s format heic` into tempdir → `open()` returns same width/height and mean pixel within 8 of the PNG; `tiff_opens`; scan of a folder with a `.heic` → `added == 1, failed == 0` and thumbnail exists.
- [ ] **Step 2–4:** fail → implement → pass (Windows path compiled in CI only).
- [ ] **Step 5:** Commit `library: decode HEIC/HEIF/AVIF via ImageIO and WIC, TIFF via image`.

### Task 5: Similar images

**Files:** Create `crates/opal-core/src/search/similar.rs`; Modify `search/mod.rs`, `src-tauri/src/commands.rs`, `frontend/src/{api.ts,dev/mock.ts,App.tsx,components/Viewer.tsx}`, `styles/viewer.css`; Test `crates/opal-core/tests/similar.rs`

**Interfaces — Produces:**
- `Store::vector(kind, model_id, h) -> Result<Option<Vec<f32>>>`.
- `pub fn similar(store, text_model: &str, image_model: &str, h: &ContentHash, k: usize) -> Result<Vec<(ContentHash, f32)>>`: kNN (k+20) on image vector and text vector of `h` (each if present), RRF k=60 weights (1.0, 1.0), excludes `h` and invisible hashes, top `k`. No model load needed (vectors are stored).
- Command `similar(id, limit) -> Vec<Card>`. UI: info panel section "Similar" (up to 12 square thumbs, click opens that image in viewer); context menu and viewer ⋯ "Show Similar" → results mode titled "Similar to {name}" (reuses search results grid, Esc/back returns).

- [ ] **Step 1: Failing tests:** `similar_ranks_by_both_vectors` (fake vectors: A≈B on image, A≈C on text, D far → result order contains B and C before D, never A); `similar_without_vectors_is_empty`.
- [ ] **Step 2–4:** fail → implement core + command + UI → pass; mock screenshot of info panel.
- [ ] **Step 5:** Commit `search: similar images by look and meaning; Show Similar`.

### Task 6: Duplicates view

**Files:** Create `crates/opal-core/src/library/dupes.rs`; Modify `src-tauri/src/commands.rs` (+ `trash` crate), `frontend/src/{api.ts,dev/mock.ts,App.tsx,components/Sidebar.tsx}`, create `frontend/src/components/Duplicates.tsx`; Test `crates/opal-core/tests/dupes.rs`

**Interfaces — Produces:**
- `pub struct DupGroup { pub members: Vec<ImageRow> }` (each member a distinct file; identical-hash copies included).
- `pub fn duplicate_groups(store, image_model: &str, threshold: f32) -> Result<Vec<DupGroup>>`: union-find over (a) same content hash with ≥2 visible files, (b) image cosine ≥ `0.97` via kNN k=8 AND normalized OCR text equal (lowercase, alnum only; both empty counts as equal only if cosine ≥ 0.985). Groups sorted by size desc.
- `pub fn trash_plan(store, group: &DupGroup) -> Result<Vec<ImageId>>`: keep = first member that is favorite or in an album, else largest pixel area, else oldest mtime; returns the others. Never returns all members.
- Commands: `duplicates() -> Vec<Vec<Card>>`, `trash_files(ids) -> Res<()>` (system Trash via `trash::delete`, then `mark_missing` effect by rescanning that source).
- UI: sidebar row "Duplicates" (with count) under Library; view lists groups as rows of thumbnails with the suggested keeper badged "Keep"; per group "Move Others to Trash…" and toolbar "Clean Up All…", both open a confirm sheet "Move N files to the Trash? You can restore them from the Trash."

- [ ] **Step 1: Failing tests:** `exact_copies_group`; `near_dupes_need_same_text` (cos 0.99 + different text → not grouped); `trash_plan_keeps_one` (favorite member kept even if smaller; 2-member group returns 1).
- [ ] **Step 2–4:** fail → implement → pass; mock screenshots.
- [ ] **Step 5:** Commit `library: duplicate groups and safe move-to-trash`.

### Task 7: Sort and shuffle

**Files:** Modify `crates/opal-core/src/store/mod.rs`, `src-tauri/src/commands.rs`, `frontend/src/{api.ts,dev/mock.ts,App.tsx,components/Toolbar.tsx}`; Test `crates/opal-core/tests/collections.rs`

**Interfaces — Produces:** `pub enum Sort { Newest, Oldest, RecentlyAdded, Shuffle(u32) }`; `Store::page(view, sort, offset, limit)` (Favorites/Album default order unchanged unless sort is Oldest/Shuffle). Shuffle order: `ORDER BY ((i.id * 2654435761 + seed) % 4294967296)` — stable across pages for one seed. Command `page({view, sort: {kind:'newest'|'oldest'|'added'|'shuffle', seed?}, offset, limit})`. Toolbar ⋯ menu: "Sort By ▸ Newest First / Oldest First / Recently Added", "Shuffle" (new seed each click); persisted per session; day headers hidden in Shuffle.

- [ ] **Step 1: Failing tests:** `sort_oldest_reverses_newest`; `shuffle_is_stable_per_seed_and_differs_across_seeds` (pages 0..2 concatenated with seed 7 twice → equal, no duplicates, seed 8 → different order).
- [ ] **Step 2–5:** fail → implement → pass → commit `store: sort options and stable shuffle`.

### Task 8: Needs Attention, logs, diagnostics

**Files:** Create `src-tauri/src/logging.rs`, `frontend/src/components/AttentionSheet.tsx`; Modify `crates/opal-core/src/store/mod.rs`, `src-tauri/src/{lib.rs,commands.rs,engine.rs}`, `frontend/src/{api.ts,dev/mock.ts,components/SettingsSheet.tsx}`, `Cargo.toml`s (`tracing`, `tracing-subscriber`, `tracing-appender`)

**Interfaces — Produces:**
- `Store::failures()` rows gain `paths: Vec<PathBuf>` (visible files for the hash). `Store::retry_failed_hash(h)`.
- Commands: `failures() -> Vec<{ id, name, path, stage: 'reading'|'understanding'|'looking', reason }>`, `retry_failed(ids?: number[])` (then `start_index`), `diagnostics() -> String`, `set_setting(key, value)`, `settings()`.
- Logging: daily rolling file `opal.log` in Tauri `app_log_dir`, keep 7; `info` default, `OPAL_LOG` env override; panic hook logs panic + backtrace; opal-core emits `tracing` events at scan/stage start/end and every per-image failure.
- `diagnostics()` text: app version, OS + version, CPU arch, total/available RAM, models dir + ready, counts from `overview`, last 200 lines of today's log with home dir replaced by `~`.
- Settings sheet: "Couldn’t open" stat becomes a button opening "Needs Attention" sheet (rows: thumb if any, name, reason, "Show in Finder"; footer "Retry All"); new "Indexing" toggles "Index on battery power"; "Copy Diagnostics" button (toast "Diagnostics copied").

- [ ] **Step 1: Failing tests:** `failures_include_paths` and `retry_one_hash_only` in `crates/opal-core/tests/store.rs`; Vitest `diagnostics redacts home` for a pure `redactHome(text, home)` helper in `frontend/src/lib/text.tsx` (if done UI-side) — otherwise a Rust unit test `redacts_home_dir` in `logging.rs`.
- [ ] **Step 2–4:** fail → implement → pass; check `opal.log` is written on a real launch.
- [ ] **Step 5:** Commit `app: needs attention list, retry, rolling logs, copy diagnostics`.

### Task 9: Native app shell

**Files:** Create `src-tauri/src/menu.rs`; Modify `src-tauri/{src/lib.rs,Cargo.toml,capabilities/*.json}`, `frontend/src/App.tsx`, create `frontend/src/components/ShortcutsSheet.tsx`

**Interfaces — Produces:**
- Plugins: `tauri-plugin-window-state` (size/position restored), `tauri-plugin-single-instance` (second launch focuses the window).
- Menu (macOS app menu + Windows window menu): Opal (About Opal, Settings… ⌘,, Hide, Quit); File (Add Folder… ⌘O, Rescan Folders ⌘R); Edit (standard + Find ⌘F); View (Zoom In ⌘+, Zoom Out ⌘−, Show Info ⌘I, Library ⌘1, Favorites ⌘2, Recently Added ⌘3, Duplicates ⌘4); Window; Help (Keyboard Shortcuts ⌘/). Custom items emit `menu` event `{id}`; App handles ids `settings, add-folder, rescan, find, zoom-in, zoom-out, info, view-all, view-favorites, view-recent, view-duplicates, shortcuts`, replacing the overlapping keydown handlers so each shortcut has one owner.
- `ShortcutsSheet` lists every shortcut from one `SHORTCUTS` array (also used by the menu labels on the frontend side).

- [ ] **Step 1:** Vitest `shortcuts have unique keys` over `SHORTCUTS`.
- [ ] **Step 2–4:** fail → implement → pass; manual: every menu item works, window position survives relaunch, second launch focuses.
- [ ] **Step 5:** Commit `app: native menus, shortcuts sheet, window state, single instance`.

### Task 10: Remove the legacy Python app

**Files:** Delete `backend/`, `scripts/run-backend.mjs`, `opal.env.example` if only used by backend; Modify root `package.json` scripts, `.gitignore`.
- [ ] `grep -rn "backend\|run-backend\|8000" --include=*.{json,ts,tsx,rs,toml,yml,md} . | grep -v node_modules` shows no live references (docs history excepted). `eval/bakeoff` Python stays (bake-off harness).
- [ ] Commit `chore: remove legacy Python backend`.

### Task 11: QA and whole-branch review

- [ ] Mock screenshots light+dark at 1280×820 and 900×640: setup, library (sorted, shuffled), search, viewer with Similar, duplicates, settings, needs attention, shortcuts. Fix issues.
- [ ] Real app on the demo library (only the app running): search p95 < 600 ms; RSS search-only ≤ 4.5 GB; full rescan with image stage peak ≤ 7 GB; watcher picks up a new file; HEIC file indexed.
- [ ] `opal-eval` nDCG@10 within 0.02 of `eval/baseline.json` (0.730) — proves Task 1's split changed nothing.
- [ ] Whole-branch review (superpowers:requesting-code-review), fix, commit.
