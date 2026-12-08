# Onboarding sheet and Themes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An Apple-style welcome sheet on first run, and a Themes view that groups the library into recurring, named themes (scene and mood) computed on device from stored image vectors.

**Architecture:** A pure scoring function in `opal-core` (`themes.rs`) turns image vectors × phrase vectors into themes; the store caches phrase vectors, streams image vectors and keeps themes plus the user's corrections; the Tauri engine recomputes themes at the end of an index run when image vectors changed; React shows a Themes view (like Memories) and a first-run sheet.

**Tech Stack:** Rust (rusqlite, sqlite-vec, rayon, ort through existing embedders), Tauri 2, React + TypeScript, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-07-onboarding-and-themes-design.md`

## Global Constraints

- No new dependencies; no network beyond the existing model download.
- Themes never write the `tags` table.
- One heavy job at a time: the theme pass runs inside the index job after Tier 1; its text-tower load is the only model load then.
- Copy: sentence case, plain verbs, no em dashes in UI copy (DESIGN.md Voice).
- Motion per DESIGN.md: answers actions, `--ease` / `--spring-*` tokens, reduced motion = fades only.
- Icons only through `lib/symbols.ts` (macOS SF Symbols) and `components/iconsWin.ts` (Fluent), with `Icon.tsx` fallback.
- Lint with `cargo +1.100 clippy --workspace --all-targets -- -D warnings`; frontend type check is `npx tsc -b` (not `--noEmit -p .`).
- Screenshots only with chrome-headless-shell, never system Chrome headless.

## Review Focus

1. A library where every photo has the same vector, or a phrase scores the same on every photo: σ = 0 must not produce NaN or put every photo in a theme. Expect: no theme from that phrase.
2. A library with no vectors for the current image model (pack switched, not re-indexed yet): expect no themes and no stale themes from the old model shown.
3. A very small library (fewer photos than `MIN_THEME`): expect no themes and the "too few photos" empty state, not an error.
4. A phrase that matches nothing in this library (no beaches): the global floor must keep its top-z photos out. Expect: no "Beach days" theme.
5. The user removes a photo from a theme or hides a theme, then indexing recomputes themes: expect the correction to hold.

---

### Task 1: Theme scoring and vocabulary (pure)

**Files:**
- Create: `crates/opal-core/src/themes.rs`
- Modify: `crates/opal-core/src/lib.rs` (add `pub mod themes;`)
- Test: unit tests inside `themes.rs`

**Interfaces:**
- Produces:
  - `pub struct Phrase { pub title: &'static str, pub prompt: &'static str }`
  - `pub const VOCABULARY: &[Phrase]` (~150 entries; no two titles equal, case-insensitively)
  - `pub struct Params { pub z: f32, pub floor_sigmas: f32, pub top_k: usize, pub min_theme: usize, pub max_themes: usize, pub merge_jaccard: f32 }` with `pub const PARAMS: Params`
  - `pub struct Theme { pub title: String, pub members: Vec<(usize, f32)> /* (photo index, z), best first */, pub score: f32 }`
  - `pub fn discover(photos: &[Vec<f32>], phrases: &[Vec<f32>], titles: &[&str], p: &Params) -> Vec<Theme>` — themes best first; `members[0]` is the cover candidate.

- [ ] **Step 1: Write the failing tests** (synthetic unit vectors, 8 dims):
  - `a_clear_group_becomes_a_theme`: 10 photos near phrase A, 30 random; `discover` returns one theme titled A with exactly those 10.
  - `a_phrase_nothing_matches_makes_no_theme`: 40 random photos, phrase vectors orthogonal-ish to all: `discover` is empty (the floor).
  - `too_few_members_is_no_theme`: 3 photos near A with `min_theme = 6` → empty.
  - `identical_vectors_do_not_make_nan_themes`: 20 equal photo vectors → empty, no panic.
  - `overlapping_themes_merge_into_the_stronger`: phrases A and A' nearly equal, 10 photos near both → one theme.
  - `a_photo_joins_at_most_top_k_themes`: one photo near 5 phrases, `top_k = 3` → it is in ≤ 3 themes.
  - `vocabulary_titles_are_unique_and_prompts_nonempty`.
- [ ] **Step 2: Run** `cargo test -p opal-core --lib themes` — expect FAIL (module missing).
- [ ] **Step 3: Implement.** Algorithm (spec "Scoring"):
  1. `c[i][p] = dot(photo_i, phrase_p)` (both normalized), parallel over photos with rayon.
  2. Per phrase mean/σ; `z = (c - m)/σ`, phrases with σ < 1e-6 contribute nothing.
  3. Global mean/σ over all c; `floor = mean + floor_sigmas * σ` (σ < 1e-6 → no themes).
  4. Photo i joins p iff `z ≥ p.z && c ≥ floor && p ∈ top_k of i by z`.
  5. Keep phrases with `members ≥ max(min_theme, N / 400)`; score = members.len() × mean z.
  6. Sort by score; greedily drop a theme whose members have Jaccard ≥ `merge_jaccard` with a kept one.
  7. Truncate to `max_themes`; members sorted by z desc.
  Starting `PARAMS`: z 1.5, floor_sigmas 3.0, top_k 3, min_theme 6, max_themes 40, merge_jaccard 0.5 (Task 2 calibrates).
  Vocabulary rules: titles warm and specific (spec "Vocabulary"); prompts start "a photo of"/"a photo taken"; groups: light, weather and seasons, places and scenes, moments and activities, food and drink, animals, moods, style.
- [ ] **Step 4: Run** the tests — expect PASS. `cargo +1.100 clippy -p opal-core --all-targets -- -D warnings` clean.
- [ ] **Step 5: Commit** `feat(themes): score photos against a vocabulary of scenes and moods`

### Task 2: Calibrate on the real library

**Files:**
- Create: `crates/opal-core/examples/themes_probe.rs`
- Modify: `crates/opal-core/src/themes.rs` (`PARAMS`, vocabulary wording)

**Interfaces:**
- Consumes: Task 1 `discover`, `VOCABULARY`, `PARAMS`; existing `load_image_text_embedder(&ModelConfig, &Path)`, `Store::open`, `Store::vector`, `Store::visible_hashes`, `Store::images_for_hash`.
- Produces: calibrated `PARAMS`; evidence recorded in this plan under "Calibration notes".

- [x] **Step 1:** Probe: `cargo run --release -p opal-core --example themes_probe -- <db copy> <models dir> <config toml>` prints each theme: title, count, mean z, and member file paths; plus, per vocabulary phrase, its top-5 c and z. Run on a copy of the app's DB (demo library, Best pack) in the scratchpad. Check free memory first (16 GB Mac rule).
- [x] **Step 2:** Look at the member photos of every theme (Read the images). Tune PARAMS and reword or drop phrases until: no theme has an obviously wrong member in its first 12, no generic titles, and the library yields at least 8 themes. Record the before/after per change in "Calibration notes".
- [x] **Step 3:** Repeat once with the Compact config to confirm the floor is scale-free (themes similar, not empty, not flooded).
- [ ] **Step 4:** Unit tests still pass. Commit `tune(themes): calibrate thresholds and wording on a real library`.

### Task 3: Store: phrase cache, vector stream, themes and corrections

**Files:**
- Create: `crates/opal-core/src/store/migrate_16.sql`, `crates/opal-core/src/store/themes.rs`
- Modify: `crates/opal-core/src/store/mod.rs` (migration list, `mod themes;`)
- Test: `crates/opal-core/tests/themes.rs`

**Interfaces:**
- Consumes: `vectors::{to_blob, from_blob}`, `VISIBLE`, `first`.
- Produces (on `Store`):
  - `phrase_vectors(&self, model_id: &str) -> Result<HashMap<String, Vec<f32>>>` keyed by prompt
  - `put_phrase_vectors(&self, model_id: &str, v: &[(&str, Vec<f32>)]) -> Result<()>`
  - `image_vectors(&self, model_id: &str, after: i64, limit: usize) -> Result<Vec<(i64, ContentHash, Vec<f32>)>>` — visible content only, by hashes.id > `after`, ascending; empty when no table
  - `latest_image_embed(&self, model_id: &str) -> Result<Option<i64>>` — max `updated_at` of done `image_embed` rows for the model
  - `put_themes(&self, model_id: &str, themes: &[StoredTheme]) -> Result<()>` — replaces all
  - `pub struct StoredTheme { pub title: String, pub score: f32, pub members: Vec<(ContentHash, f32)> }`
  - `themes(&self, model_id: &str) -> Result<Vec<ThemeRow>>`, `pub struct ThemeRow { pub title: String, pub count: usize, pub cover: ImageId }` — visible members minus removed, hidden themes left out, count ≥ 1, ordered by stored rank
  - `theme_images(&self, model_id: &str, title: &str) -> Result<Vec<ImageId>>` — first visible image per member, best z first
  - `hide_theme(&self, title: &str) -> Result<()>`, `remove_from_theme(&self, title: &str, hashes: &[ContentHash]) -> Result<()>`
- Tables (migration 16): `theme_phrases(model_id, prompt, vector BLOB, PK(model_id, prompt))`, `themes(title PK, model_id, score, rank)`, `theme_items(title, content_hash, z, PK(title, content_hash))`, `theme_hidden(title PK)`, `theme_removed(title, content_hash, PK)`.
- Purge (`purge_orphans`): add `theme_items` to the derived tables deleted for purged content.

- [ ] **Step 1: Failing tests:** `phrase_vectors_round_trip_per_model`; `image_vectors_page_through_visible_content_only` (deleted row skipped; two pages of limit 1); `themes_list_visible_members_with_a_cover`; `a_removed_photo_stays_removed_after_recompute`; `a_hidden_theme_stays_hidden_after_recompute`; `themes_of_another_model_are_not_listed`; `purge_removes_theme_items_of_purged_content`.
- [ ] **Step 2: Run** `cargo test -p opal-core --test themes` — FAIL.
- [ ] **Step 3: Implement** the signatures above.
- [ ] **Step 4: Run** tests + `--test store` — PASS.
- [ ] **Step 5: Commit** `feat(store): keep themes, their photos and the user's corrections`

### Task 4: Engine and commands

**Files:**
- Modify: `src-tauri/src/engine.rs` (theme pass), `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (register)
- Create: `crates/opal-core/src/jobs/themes.rs` (`pub fn refresh_themes`), export from `jobs/mod.rs`
- Test: `crates/opal-core/tests/themes.rs` (refresh with `FakeImageEmbedder`/a fake `ImageTextEmbedder`)

**Interfaces:**
- Produces:
  - `opal_core::jobs::refresh_themes(store: &Store, image_text: &dyn ImageTextEmbedder, model_id: &str) -> Result<usize>` — embeds missing phrase prompts (cache), streams vectors in pages of 2,000, runs `discover`, stores; returns theme count.
  - Engine: at the end of `run_index` after Tier 1 (and when models are ready), if `latest_image_embed(model) > setting "themes_basis"` (or themes exist for another model): load the image text tower (`load_image_text_embedder`), refresh, save basis, drop the tower. Errors only log (housekeeping). Status phase `"themes"` while it runs.
  - Commands: `themes() -> Vec<ThemeDto { title, count, cover: Card }>`, `theme_photos(title) -> Vec<Card>`, `hide_theme(title)`, `remove_from_theme(title, ids: Vec<i64>)`.
- [ ] **Step 1: Failing test** `refresh_embeds_phrases_once_and_stores_themes` (second refresh does not call `embed_text` again: count calls in the fake).
- [ ] **Step 2–4:** implement, run, `cargo build -p opal`, clippy.
- [ ] **Step 5: Commit** `feat(themes): find themes after indexing; commands for the view`

### Task 5: Themes view

**Files:**
- Create: `frontend/src/components/Themes.tsx`
- Modify: `frontend/src/api.ts` (types, `themes`, `themePhotos`, `hideTheme`, `removeFromTheme`), `frontend/src/dev/mock.ts`, `frontend/src/App.tsx` (view kind `'themes'`, load, open, Keep as Album, Remove from Theme, palette entry, title/subtitle, empty states), `frontend/src/components/Sidebar.tsx` (row after Memories, only when themes exist), `frontend/src/lib/shortcuts.ts` + `src-tauri/src/menu.rs` (View ▸ Themes), `frontend/src/lib/symbols.ts`, `frontend/src/components/iconsWin.ts`, `frontend/src/components/Icon.tsx` (icon `sparkles`), `frontend/src/styles/app.css`
- Test: `frontend/src/components/Themes.test.tsx` if the repo's Vitest setup renders components; else a `lib` test for any pure helper.

**Interfaces:**
- Consumes: Task 4 commands.
- Produces: `View` gains `{ kind: 'themes' }`; `similarTo` gains `theme?: string` so the header knows to offer Keep as Album and selection offers Remove from Theme.
- [ ] Steps: mock first (so the browser preview works), then component, then wiring; `npx tsc -b && npx eslint src && npx vitest run` pass; screenshot light/dark mac/win via chrome-headless-shell and look at them.
- [ ] Commit `feat(themes): the Themes view`

### Task 6: Welcome sheet

**Files:**
- Create: `frontend/src/components/WelcomeSheet.tsx`
- Modify: `frontend/src/App.tsx` (show when no sources and `localStorage['opal.welcomed']` unset; Continue sets it and calls `startDownload()` when models are missing), `src-tauri/src/menu.rs` + `frontend/src/lib/shortcuts.ts` (Help ▸ Welcome to Opal), `frontend/src/styles/app.css`
- [ ] Steps: build, check reduced motion, screenshots light/dark mac/win, `tsc -b`/eslint/vitest pass.
- [ ] Commit `feat(onboarding): a welcome sheet on first run`

### Task 7: Polish pass and docs

- [ ] Walk every screen touched (Welcome, sheet, Themes, open theme, empty states) in both platforms and appearances; fix what is off (spacing, motion, copy).
- [ ] DESIGN.md: "Onboarding" and "Themes" sections; README features list gains Themes.
- [ ] Full checks: `cargo test --workspace`, clippy 1.100, `npx tsc -b && npx eslint src && npx vitest run`.
- [ ] Commit `docs: onboarding and Themes`

## Calibration notes

Probe: `themes_probe db|dir <source> <models dir> <models.toml> <cache dir>` (writes a contact sheet per theme).
Judged by looking at every theme's photos (pictures) or reading its OCR text (words).

1. **Demo library (244 quote screenshots), pictures only, z 1.5 / floor 3: 0 themes.** Screenshots of text
   look alike, so nothing stands out in the pictures. The words are what these photos are about.
   → **Two readings.** `Phrase` gained `look` (SigLIP2 text tower vs image vectors) and `meaning`
   (text model query vs the OCR text vector); `discover` takes one `Channel` per reading, each with its own
   statistics. A photo found by both counts once, with the better z. 24 meaning-only phrases added
   (Grief and healing, Missing someone, Finding home, Faith, …); 7 moods read both ways.
2. **400 random Unsplash Lite photos, Best, floor 3: 11 themes, 110 photos, every member right** (Dogs,
   Flowers, Starry skies, Cats, Snowy peaks, Mountain views, Waterfalls, Still waters, Ocean waves, Golden
   hour). "Sunrises" held sunsets: the model cannot tell them apart → one phrase, "Sunrise and sunset".
3. **Same, floor 2: 38 themes, 326 photos, wrong members** (Rainy days: a road, leaves; Cars: a gas pump,
   skyscrapers; Dogs: a red panda). Floor 3 stays for pictures.
4. **Demo words, floor 3: 1 theme; floor 2: 13 themes, 80 photos**, every theme on-topic when its text is read
   (weakest member: a "saddest movies" list in Heartbreak). Text vectors crowd together, so the words' floor is
   its own: `LOOK_FLOOR = 3.0`, `MEANING_FLOOR = 2.0`, a field of `Channel`.
5. **Compact (siglip2-base) on the Unsplash set: 12 themes, 95 photos, all right** (adds Deserts). Same
   thresholds work: the floor is scale-free.
6. **500 random COCO val2017 snapshots, Best: 10 themes, 106 photos, all right** (Cats, Ski days, Pizza
   night, Signs, Horses, Surfing, City streets, Wildlife, Desk setups, Birds).

`PARAMS` unchanged otherwise (z 1.5, top_k 3, min 6). About a quarter of photos land in a theme: by design,
better a theme missing than a wrong one.
