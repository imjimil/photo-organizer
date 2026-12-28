# Search by Feeling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Search finds photos by what they show, say and feel like, right at the first result, and keeps weak matches apart.

**Architecture:** Replace rank fusion with one score per photo (look + words + mood) measured against this library's own statistics. Retrieval stays sqlite-vec: gather candidates from each signal, then score every candidate on all of them. Moods reuse the two loaded text towers and the phrase-vector cache Themes already has; nothing is re-indexed and the schema doesn't change.

**Tech Stack:** Rust (`opal-core`, sqlite-vec, ort), Tauri commands, React 19 + TypeScript.

**Spec:** `docs/superpowers/specs/2026-12-27-opal-redesign-design.md`, Stage 1. This is plan 1 of 5; stages 2 to 5 get their own.

## Global Constraints

- Score = look + words + mood; words = 10 × max(0, cosine − 0.25) × gate; gate 0 at 3 words, 1 at 15, words of 3+ letters.
- Mood: cosine floor 0.42, at most 3 moods, strength (cosine − 0.42) / 0.58, per-mood cap 4, weight K = 1.
- Strong match: score ≥ 4.0. Exact-phrase matches always come first and are always strong.
- Gates: everyday nDCG@10 ≥ 0.80, quotes ≥ 0.71, mood set ≥ today + 0.10; p95 < 300 ms at 100,000 photos.
- No migration, no re-indexing, no new dependency, no new download.
- Custom model folders (`opal-models.toml` without the new section) must still load and search.
- Long lines are house style, no rustfmt. Commits: `type(scope): summary`, with no attribution lines.
- One model-heavy job at a time.

## Review Focus

1. A tiny library (1 to 49 photos), where median and spread mean nothing: results are still sensible, no NaN, no division by zero. → Task 1
2. A library of near-identical photos (spread ≈ 0): scores stay finite. → Task 1
3. Indexing half done, so photos have words but no look yet: they can still be found by their words. → Task 3
4. A query with filters ("sad quotes from 2024"): the filter removes most candidates, yet up to `limit` results still come back. → Task 3
5. A one-word or non-English query ("triste"): never errors, and an unread mood just adds nothing. → Task 2

## File Structure

| File | Responsibility |
|---|---|
| `crates/opal-core/src/search/score.rs` (new) | Pure math: `Spread`, `word_gate`, `Signals`, the score. No store, no models |
| `crates/opal-core/src/search/mood.rs` (new) | The 16 moods, their vectors, reading a query's moods |
| `crates/opal-core/src/search/engine.rs` | Gather candidates, score, filter, sort |
| `crates/opal-core/src/search/similar.rs` | Similar photos, with the same word gate |
| `crates/opal-core/src/models/mod.rs`, `eval/models*.toml` | `[ranking]` replaces `[fusion]` weights |
| `crates/opal-core/src/store/vectors.rs` | Sampling and batch reading of vectors |
| `crates/opal-core/src/bin/opal-eval.rs`, `eval/mood/` | The mood set, grading page, speed test |
| `src-tauri/src/{engine,commands}.rs`, `frontend/src/{api.ts,App.tsx,dev/mock.ts}`, `components/Grid.tsx` | Strong and weak results, the Mood label |

---

### Task 1: The score

**Files:**
- Create: `crates/opal-core/src/search/score.rs`; Modify: `crates/opal-core/src/search/mod.rs`
- Test: unit tests in `score.rs`

**Interfaces:**
- Produces: `pub struct Spread { pub median: f32, pub sigma: f32 }`, `Spread::of(cosines: &[f32], fallback: Spread) -> Spread`, `Spread::z(&self, cosine: f32) -> f32`; `pub const LOOK_SPREAD: Spread` (0.01, 0.025); `pub const WORDS_SPREAD: Spread` (0.13, 0.05); `pub fn word_gate(text: &str) -> f32`; `pub struct Signals { pub look: f32, pub words: f32, pub mood: f32 }` with `total(&self) -> f32`; `pub fn words_score(cosine: f32, floor: f32, gate: f32) -> f32`; `pub const STRONG: f32 = 4.0`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn spread_is_median_and_mad() {
    let v: Vec<f32> = (0..101).map(|i| i as f32 / 100.0).collect();
    let s = Spread::of(&v, LOOK_SPREAD);
    assert!((s.median - 0.5).abs() < 1e-6 && (s.sigma - 1.4826 * 0.25).abs() < 1e-4);
}
#[test]
fn small_or_flat_libraries_stay_finite() {
    assert_eq!(Spread::of(&[0.3; 49], LOOK_SPREAD), LOOK_SPREAD); // under 50: the typical library's numbers
    assert_eq!(Spread::of(&[], LOOK_SPREAD), LOOK_SPREAD);
    let flat = Spread::of(&[0.3; 200], LOOK_SPREAD);
    assert!(flat.sigma >= 0.01 && flat.z(0.31).is_finite());
}
#[test]
fn a_sign_has_no_vote_and_a_quote_has_a_full_one() {
    assert_eq!(word_gate("STOP"), 0.0);
    assert_eq!(word_gate("12 34 ab cd ef gh"), 0.0); // numbers and scraps aren't words
    assert_eq!(word_gate(&"grief ".repeat(9)), 0.5);
    assert_eq!(word_gate(&"grief ".repeat(40)), 1.0);
}
#[test]
fn words_count_only_above_their_floor() {
    assert_eq!(words_score(0.20, 0.25, 1.0), 0.0);
    assert!((words_score(0.45, 0.25, 1.0) - 2.0).abs() < 1e-5);
    assert!((words_score(0.45, 0.25, 0.5) - 1.0).abs() < 1e-5);
}
```

- [ ] **Step 2:** Run `cargo test -p opal-core search::score`. Expected: FAIL, items not found.
- [ ] **Step 3: Implement.** `Spread` derives `Clone, Copy, Debug, PartialEq`; sigma is 1.4826 × MAD, at least 0.01. A word is a whitespace-separated token with 3 or more alphabetic characters (`char::is_alphabetic`, so accents and other scripts count). Text with no spaces between words (Chinese, Japanese, Thai) counts one word per two alphabetic characters; add the assertion `word_gate(&"悲しみは残る".repeat(6)) == 1.0`.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Commit `feat(search): one score for look and words, measured against the library`.

### Task 2: Moods

**Files:**
- Create: `crates/opal-core/src/search/mood.rs`; Modify: `search/mod.rs`
- Test: unit tests in `mood.rs`

**Interfaces:**
- Consumes: `Spread` (Task 1); `Store::phrase_vectors(&str)`, `Store::put_phrase_vectors(&str, &[(&str, Vec<f32>)])`.
- Produces: `pub struct Mood { pub name: &'static str, pub look: &'static str, pub words: &'static str }`; `pub const MOODS: [Mood; 16]`; `pub struct MoodVectors { pub look: Vec<Vec<f32>>, pub words: Vec<Vec<f32>> }`, `MoodVectors::load(store: &Store, text: &dyn TextEmbedder, image_text: &dyn ImageTextEmbedder) -> Result<MoodVectors>`; `pub fn read_moods(query: &[f32], moods: &[Vec<f32>], floor: f32) -> Vec<(usize, f32)>`; `pub fn mood_score(strength: f32, z_look: f32, z_words: f32, gate: f32) -> f32`.

The vocabulary, exactly as measured:

| name | look | words |
|---|---|---|
| sad | a sad, sorrowful, melancholic scene with muted colors | sadness, sorrow and melancholy |
| exhausted | a tired, worn out person slumped with their head in their hands | exhaustion, burnout, a terrible day, being tired of everything |
| lonely | a lonely scene, one person alone in an empty place | loneliness, feeling alone even around people |
| grief | a scene of mourning and loss, empty and quiet | grief after losing someone, missing someone who is gone |
| heartbreak | a heartbroken person crying | heartbreak after a breakup, being hurt by love |
| anxious | a tense, uneasy, anxious scene | anxiety, worry and an overwhelmed mind |
| angry | an angry, furious scene | anger, rage and frustration |
| hopeful | soft first light breaking through after darkness, a hopeful scene | hope that things will get better after a hard time |
| calm | a calm, peaceful, quiet scene | calm, peace, quiet and rest |
| joyful | people laughing, full of joy | joy, happiness and laughter |
| love | a tender, romantic, loving scene | being in love and loving someone deeply |
| nostalgic | a nostalgic scene with a faded, vintage, old memory look | nostalgia, childhood and memories of the past |
| cozy | a cozy, warm, comfortable scene indoors | comfort, coziness and warmth at home |
| awe | a vast, awe-inspiring view | awe and wonder at the world |
| dreamy | a dreamy, soft, hazy, blurred scene | dreams, longing and daydreaming |
| eerie | a dark, eerie, unsettling scene | fear, dread and unease |

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_query_reads_as_its_closest_three_moods() {
    let axis = |i: usize| { let mut v = vec![0.0; 5]; v[i] = 1.0; v };
    let moods: Vec<Vec<f32>> = (0..4).map(axis).collect();
    let got = read_moods(&[0.7, 0.5, 0.45, 0.43, 0.0], &moods, 0.42);
    assert_eq!(got.iter().map(|m| m.0).collect::<Vec<_>>(), [0, 1, 2]);
    assert!((got[0].1 - 0.28 / 0.58).abs() < 1e-5);
    assert!(read_moods(&[0.3, 0.2, 0.1, 0.0, 0.9], &moods, 0.42).is_empty()); // "a bicycle", or a language it can't read
}
#[test]
fn mood_needs_to_stand_out_and_is_capped() {
    assert_eq!(mood_score(1.0, 0.9, 0.9, 1.0), 0.0);
    assert_eq!(mood_score(1.0, 1.0, 3.0, 0.0), 0.0); // three words on a sign carry no mood
    assert!((mood_score(0.5, 4.0, 5.0, 1.0) - 0.5 * 4.0).abs() < 1e-5); // hypot(3, 4) = 5, capped at 4
}
```

- [ ] **Step 2:** Run `cargo test -p opal-core search::mood`. Expected: FAIL.
- [ ] **Step 3: Implement.** `load` follows `phrases()` in `jobs/themes.rs`: read cached vectors, embed the missing ones, store them. Words sentences are embedded with `embed_query`.
- [ ] **Step 4: Pin the real reading.** In `tests/embed.rs`, add `real_queries_read_as_their_moods`, marked `#[ignore = "needs OPAL_MODELS_DIR"]` like the others there. With `eval/models.toml` it asserts that "blurry sunset after worst day you had" reads `exhausted` first, "missing someone who is gone" reads `grief` first, and "a bicycle", "a train" and "PRESTO card discounts Toronto" read nothing.
- [ ] **Step 5:** Run `cargo test -p opal-core search::mood`, then `OPAL_MODELS_DIR=<models folder> cargo test -p opal-core --test embed real_queries -- --ignored`. Expected: PASS.
- [ ] **Step 6:** Commit `feat(search): sixteen moods, read from a query`.

### Task 3: The engine uses them

**Files:**
- Modify: `search/engine.rs`, `models/mod.rs`, `store/vectors.rs`, `eval/models.toml`, `eval/models-compact.toml`, `eval/models-fp32.toml`, `eval/models-compact-fp32.toml`, `src/bin/opal-eval.rs`, `src-tauri/src/engine.rs`, `src-tauri/src/commands.rs`
- Test: `crates/opal-core/tests/search.rs`, `tests/custom_models.rs`

**Interfaces:**
- Consumes: Tasks 1 and 2.
- Produces:
  - `pub struct Ranking { pub words_floor: Option<f32>, pub mood_floor: Option<f32> }`, `#[serde(default)] ranking` on `ModelConfig`. `FusionWeights` and `[fusion]` go; an old `[fusion]` in a custom file is ignored.
  - `Store::sample_vectors(&self, kind, model_id, n: usize) -> Result<Vec<Vec<f32>>>`, evenly spaced by rowid. `Store::vectors_of(&self, kind, model_id, &[ContentHash]) -> Result<HashMap<ContentHash, Vec<f32>>>`.
  - `pub struct Baseline`, `Baseline::load(store, text, image_text) -> Result<Baseline>`: up to 2,000 sampled vectors of each kind, `MoodVectors`, and each mood's two `Spread`s.
  - `SearchEngine { store, text, image_text, ranking: Ranking, baseline: &Baseline }`; `Hit` gains `pub strong: bool`; `MatchKinds` gains `pub mood: bool`.

- [ ] **Step 1: Write the failing tests** in `tests/search.rs`, storing chosen unit vectors with `put_vector` as `tests/similar.rs` does:
  - `a_sign_does_not_outrank_the_thing_itself`: 60 photos; one looks like the query with no text; one looks unlike it, carries the two words "MY CAT" and has a text vector equal to the query's. The first hit is the one that looks like it.
  - `a_quote_is_found_by_its_meaning`: a 20-word quote with text cosine 0.6 and an average look ranks above every photo with an average look.
  - `photos_without_a_look_yet_are_found_by_their_words`: a photo with only a text vector comes back.
  - `filters_do_not_starve_results`: 300 photos, 40 in folder "keep" ranked last by look; the query with `in:keep`, limit 20, returns 20 hits, all in "keep".
  - `kinds_say_what_counted`: `text_vec` is false for the sign, and true for the quote.
  - Existing tests keep their assertions; only how they build the engine changes.
  - In `tests/custom_models.rs`: a file without `[ranking]` loads with both floors `None`.
- [ ] **Step 2:** Run `cargo test -p opal-core --test search --test custom_models`. Expected: FAIL to compile.
- [ ] **Step 3: Implement.** For each pass at `depth`:
  1. Candidates: the union of `knn` by look, `knn` by words, video moments, and for each mood read, `knn` by its look and by its words.
  2. Read both vectors of every candidate with `vectors_of`; score. A missing look counts as z = 0, a missing text as no words. For a video use the better of its poster and best frame, and keep that moment.
  3. Query spreads come from the sampled vectors, mood spreads from `Baseline`.
  4. Sort exact first, then score, then hash, so ties are stable. `strong` = exact or score ≥ `STRONG`.
  5. Keep the depth ×4 loop and the per-search `passing` cache as they are.

  A kind is set only when its part is above 0 (look: z ≥ 1). `words_floor: None` means the words' sample median + 2.5 sigma; `mood_floor: None` turns moods off, since other text models use other scales. The four `eval/models*.toml` get `[ranking]` with `words_floor = 0.25`, `mood_floor = 0.42`.
- [ ] **Step 4:** `SearchModels` in `src-tauri/src/engine.rs` holds the `Baseline` in an `Arc`, made when the search models load and remade when an indexing run ends, so it never outlives the models or goes stale.
- [ ] **Step 5:** Run `cargo test --workspace` and `cargo +1.100 clippy --workspace --all-targets -- -D warnings`. Expected: PASS, no warnings.
- [ ] **Step 6: Check quality.** Run `opal-eval` on both sets, one after the other. Expected: everyday ≥ 0.80, quotes ≥ 0.71. If either misses, stop and compare with the spec's formula before changing any constant.
- [ ] **Step 7:** Repeat both with `--config eval/models-compact.toml` and record it. Compact may not score below its own current ranking on either set.
- [ ] **Step 8:** Update both `baseline.json` files, add the results to `eval/bakeoff-report.md`, commit `feat(search): rank by look, words and mood on one scale`.

### Task 4: The mood set, graded by the owner

**Files:**
- Create: `eval/mood/queries.yaml`, `eval/mood/README.md`, `eval/bakeoff/make_mood.py`; later `eval/mood/labels.jsonl`, `eval/mood/baseline.json`
- Modify: `src/bin/opal-eval.rs`

**Interfaces:**
- Produces: `opal-eval --pool FILE` writes each query's top 10 as JSON lines `{query_id, text, rel_path}`; `make_mood.py --page POOL... --out DIR` writes one self-contained grading page; `--labels GRADES` writes `labels.jsonl` in the existing format.

- [ ] **Step 1:** Write `queries.yaml` with these 24, `kind: mood`: blurry sunset after worst day you had · the worst day you ever had · feeling exhausted and sad after a terrible day · quiet hope after a long winter · lonely night in the city · missing someone who is gone · peaceful morning alone · childhood nostalgia · the calm after an argument · falling in love for the first time · a house that feels empty now · laughing until it hurts · nobody understands me · proud but so tired · rainy day and nothing to do · afraid of what comes next · letting go of someone you love · small joys on an ordinary day · driving home late at night · the last day of summer · angry at everyone · feeling tiny under a huge sky · warm and safe inside while it storms · starting over.
- [ ] **Step 2:** Build one library folder holding the COCO photos and the quote photos. Add `--pool` to `opal-eval`, then pool three rankings: the code before Task 3 (a temporary worktree at that commit, with the same `--pool` change applied), Task 3 with `mood_floor` removed, and Task 3.
- [ ] **Step 3:** `make_mood.py` merges and shuffles the pools with a fixed seed. The page shows a query and its photos large enough to read, keys 0, 1, 2 to grade, progress kept in `localStorage`, and an Export button. It never says which ranking found a photo. Self-check with `assert`: every pooled photo appears once per query.
- [ ] **Step 4: The owner grades** (about 30 minutes): 2 = yes, that feeling; 1 = close; 0 = no.
- [ ] **Step 5:** Score all three, on all 24 and on the last 16 alone: the first 8 were looked at while the moods were written, so only the last 16 are a fair test. Expected, on the last 16: Task 3 beats the old build by ≥ 0.10 nDCG@10 and isn't below Task 3 without moods. If moods don't help, ship with `mood_floor` unset and take the finding to stage 4.
- [ ] **Step 6:** Commit queries, labels, script and baseline (no photos): `feat(eval): a mood set graded by hand`.

### Task 5: Similar photos stop trusting signs

**Files:** Modify `search/similar.rs`; Test `tests/similar.rs`

**Interfaces:** Consumes `word_gate`. `similar`'s signature is unchanged.

- [ ] **Step 1: Failing test** `a_shared_sign_is_not_similarity`: A and B share the text "EXIT" with equal text vectors and unlike looks; C looks like A. C comes before B. In the existing test, give A and C a 20-word text so meaning still counts there.
- [ ] **Step 2:** Run `cargo test -p opal-core --test similar`. Expected: FAIL.
- [ ] **Step 3:** Use the words list only when the photo's own `word_gate` is above 0, and drop neighbours whose gate is 0.
- [ ] **Step 4:** Run again. Expected: PASS. Commit `fix(search): similar photos ignore a few stray words`.

### Task 6: Strong matches first, weaker ones on request

**Files:**
- Modify: `src-tauri/src/commands.rs`, `frontend/src/api.ts`, `frontend/src/App.tsx`, `frontend/src/components/Grid.tsx`, `frontend/src/dev/mock.ts`, `frontend/src/styles/app.css`, `frontend/src/styles/windows.css`, `DESIGN.md`
- Create: `frontend/src/lib/results.ts`, `frontend/src/lib/results.test.ts`

**Interfaces:**
- Produces: `SearchResult.strong: number` (how many of `cards`, from the front, are strong); `Matched` gains `'mood'`; `splitResults(total: number, strong: number, expanded: boolean): { shown: number; weaker: number; closest: boolean }`.

- [ ] **Step 1: Failing tests**

```ts
expect(splitResults(60, 12, false)).toEqual({ shown: 12, weaker: 48, closest: false })
expect(splitResults(60, 12, true)).toEqual({ shown: 60, weaker: 0, closest: false })
expect(splitResults(60, 0, false)).toEqual({ shown: 12, weaker: 48, closest: true })
expect(splitResults(5, 0, false)).toEqual({ shown: 5, weaker: 0, closest: true })
expect(splitResults(9, 9, false)).toEqual({ shown: 9, weaker: 0, closest: false })
expect(splitResults(0, 0, false)).toEqual({ shown: 0, weaker: 0, closest: false })
```

- [ ] **Step 2:** Run `npx vitest run src/lib/results.test.ts` in `frontend/`. Expected: FAIL.
- [ ] **Step 3:** Implement `splitResults`. In the command, count strong cards after duplicates are dropped; filter-only searches are all strong. Exact-mode hits are strong already.
- [ ] **Step 4:** In `App.tsx`, the grid gets the shown cards. Under it, a quiet full-width button "Show 48 weaker matches" ("Show 1 weaker match"). With `closest`, the subtitle reads "Closest matches for “…”". A new query collapses it; refreshing the same query keeps it open. The viewer, Select All, slideshow and export act on what is shown. The Grid's label for `mood` is "Mood".
- [ ] **Step 5:** The mock returns `strong` for about a third of its hits. Update the search part of `DESIGN.md`.
- [ ] **Step 6:** Run `npx tsc -b && npx eslint src && npx vitest run`. Expected: PASS.
- [ ] **Step 7:** Screenshot strong, expanded and closest-only results in Mac and Windows looks, light and dark, with chrome-headless-shell. Fix what looks weak, then look again.
- [ ] **Step 8:** Commit `feat(search): strong matches first, weaker ones on request`.

### Task 7: Fast at 100,000 photos

**Files:** Create `crates/opal-core/examples/search_speed.rs`; Modify `eval/indexing-speed.md`, `CHANGELOG.md`

- [ ] **Step 1:** The example fills a temporary database with 100,000 random unit look vectors (1152) and 20,000 words vectors (768), then times 50 searches with the fake embedders returning random unit vectors, half with three moods and half with none. It prints p50, p95 and the time to build `Baseline`.
- [ ] **Step 2:** Run it in release. Target: p95 < 300 ms including 100 ms for the real text models, so < 200 ms here.
- [ ] **Step 3:** If it misses, take the first that is enough, measuring each: lower the depth for mood lists to 50; read moods' candidates only for the top two moods; keep vectors in memory as int8 (about 115 MB at 100,000). Rerun Task 3 Step 6 after any change.
- [ ] **Step 4:** Record the numbers, add the `CHANGELOG.md` entry under the next version, commit `tune(search): measured at 100,000 photos`.
- [ ] **Step 5: Final check in the real app** (`npm run dev:desktop`) on the owner's library: the sentence from the spec, five everyday searches, one exact phrase, one filter-only. Push, and read the Windows job before calling it done.
