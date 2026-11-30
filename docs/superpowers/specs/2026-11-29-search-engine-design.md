# Opal Search Engine v2 — Design

Date: 2026-11-29
Status: Draft for review
Scope: Project 1 of 3 (1: search engine, 2: design identity / UI, 3: packaging & distribution)

## 1. Intent

Opal is a private, local library of thousands of quote images (screenshots, saved posts) and mood images.
The owner looks things up in two ways:

- **By moment or meaning:** "taking a morning jog after your loved one passes away" should surface quotes about
  grief, routine, healing, keeping going — even when none of those words appear in the query.
- **By exact words:** `"the sun will rise"` should find the quote that contains that phrase.

Today's engine (Python, CLIP ViT-B/32 + EasyOCR, Chroma) cannot do the first: CLIP compares the query to the
*picture* of a quote, and OCR text is only matched with SQL `LIKE`. This project replaces the engine so meaning
search works on the words, the feel, and the situations a quote speaks to.

## 2. Goals

1. Meaning search that understands situations, not just topics, measured by a fixed evaluation set (§9).
2. Exact-phrase and word search that is fast and matches partial words (trigram), tolerant of OCR noise.
3. Text-free mood images remain searchable by look and feel.
4. Search usable within minutes of adding a library; deep AI enrichment improves results in the background.
5. No Python, no localhost server, no accounts, no network after model download. One app, one SQLite file.
6. Runs on macOS (Apple Silicon) and Windows 10/11 x64; core is portable to iOS/Android later.
7. All existing user-facing features keep working on the new engine (§7), so Project 2 redesigns UI on top.

## 3. Non-goals (this project)

- Visual redesign (Project 2). The current React UI is kept and rewired, not restyled.
- Signed installers, auto-update, store distribution (Project 3).
- Mobile apps, sync, sharing, accounts, cloud models.
- Editing images or quotes.

## 4. Anti-goals (failure even if it "works")

- Search that takes > 1 s on a warm app for typical queries.
- Indexing that makes the machine unusable (fans pinned, UI stutters) without the user choosing it.
- Losing enrichment work: an interrupted or upgraded run must never redo finished images.
- Silent failures: every failed image is visible with a reason and a retry.
- Any image, text, or query leaving the machine.

## 5. Approaches considered

| | Approach | Trade-off | Decision |
|---|---|---|---|
| A | OCR + text embeddings + full-text + image embeddings, blended | Fast, light; matches topics but weak on situational queries | Built first as the foundation (Tier 1) |
| B | A + local vision-language model that reads each image once and writes themes, emotions, situations | Best quality; hours of one-time background work; 3–6 GB model | **Chosen**, layered on A (Tier 2) |
| C | Cloud LLM API | Most accurate | Rejected: violates local-only, no-account rule |

Stack: keep Python vs. port to Rust. **Rust chosen** (owner delegated the call): Python+torch cannot ship to
phones and is a multi-GB install for anyone else. Python is used only for the one-off model bake-off (§9.2).

## 6. Architecture

```
React UI (existing, rewired)
   │  Tauri invoke() / events  (replaces HTTP :8000)
   ▼
src-tauri  ── thin command layer, window, model download UI events
   │
   ▼
opal-core  (Rust library crate, no Tauri dependency; testable; reusable on mobile)
   ├─ library   sources, scanning, file watching, content hashing, thumbnails
   ├─ store     SQLite (rusqlite, bundled) + FTS5 + sqlite-vec; migrations
   ├─ ocr       trait Ocr; macOS Vision, Windows.Media.Ocr; PaddleOCR-ONNX fallback
   ├─ embed     trait TextEmbedder, ImageEmbedder (ONNX Runtime via `ort`)
   ├─ enrich    trait Enricher (llama.cpp via `llama-cpp-2`, vision projector)
   ├─ rerank    trait Reranker (ONNX)
   ├─ search    query parser (port of search.py), hybrid retrieval, RRF fusion, rerank
   ├─ jobs      tiered pipeline scheduler, throttling, resumability, progress events
   └─ models    registry, download, checksum verification, hardware tiering
```

Every model sits behind a trait so models can be swapped by the bake-off result or future upgrades without
touching search logic, and so tests use small fakes.

## 7. Feature parity (must keep working)

Sources (multiple folders, enable/disable/remove, rescan), browse feed with sort/shuffle, thumbnails, image
detail with OCR text, "similar" results, albums (create, rename, reorder, cover, add/remove, bulk), favorites,
search history, search operators (`"exact"`, `+word`, `-word`, `in:`, `-in:`, `has:text`, `visual`,
`after:/before:/during:`, `match:`), near-duplicate detection, export/reveal file, index progress & cancel.

Dropped: EXIF-date folder "organizer" (photo-app feature, irrelevant to quotes). Date operators remain, using
file modified time.

Migration: on first launch, if an old `manifest.db` exists, import sources, albums, album items, favorites and
search history by content hash. Embeddings are not migrated (models changed); images are re-indexed.

## 8. Indexing pipeline — balancing quality and time

Indexing is tiered so the library is searchable fast and gets smarter in the background.

| Tier | Work per image | Models | Target throughput (M4, 16 GB) | 5,000 images |
|---|---|---|---|---|
| 0 Scan | hash, dimensions, thumbnail | — | ~100+/s | < 1 min |
| 1 Search-ready | OCR, text embedding, image embedding | native OCR, text embedder, SigLIP 2 | ~10–20/s | ~5–10 min |
| 2 Enrichment | AI reader → structured JSON, embedded & indexed | VLM 4B–8B class | ~0.1–0.25/s | ~6–14 h, one time |

Throughput numbers are estimates to be replaced by measurements from the bake-off.

### Tier 2 enrichment output (per image)

```json
{
  "text": "verbatim quote text as read by the model",
  "author": "if visible, else null",
  "themes": ["grief", "routine", "resilience"],
  "emotions": ["tender", "hopeful"],
  "situations": ["after losing a loved one", "starting again after a hard season"],
  "visual_mood": "soft morning light, muted pastel, handwritten type",
  "summary": "one sentence on what the quote is saying"
}
```

Output is constrained by a JSON grammar (llama.cpp GBNF) so every result parses. `situations` is what makes
moment queries work; it is embedded and searched alongside the quote text.

### Making the slow tier tolerable

1. **Never redo work.** Results are keyed by `(content_hash, model_id, prompt_version)`. Moved, renamed or
   duplicated files reuse results. Interrupt/quit at any point; resume where it stopped.
2. **Skip duplicates.** Near-duplicates (SigLIP cosine ≥ threshold, plus identical OCR text) are enriched once.
3. **Priority order.** Recently added, favorited, album members, and recently viewed first; then the rest.
4. **Polite by default.** Enrichment runs at low priority, pauses while the user is actively searching/scrolling,
   and pauses on battery (laptops) unless the user opts in. A "Run at full speed" control exists.
5. **Small prompts.** Images downscaled to the model's native resolution; short output (~120 tokens).
6. **Hardware tiering.** Pick the enrichment model by RAM: ≥ 16 GB → quality model; 8 GB → small model; no
   usable GPU → Tier 2 off by default with an explanation. Same Tier 1 models everywhere.
7. **Model upgrades are opt-in.** A new enrichment model or prompt version re-enriches only when the user chooses.
8. **OCR repair.** Where the VLM's `text` disagrees strongly with native OCR (stylized fonts), the VLM text is
   also indexed for exact search, flagged as `source=vlm`.

## 9. Models

### 9.1 Candidates (final picks decided by the bake-off, not by benchmarks found online)

| Role | Primary candidate | Challengers | Notes |
|---|---|---|---|
| OCR | Apple Vision (mac), Windows.Media.Ocr (win) | PaddleOCR PP-OCRv5 ONNX | via `uni-ocr` or direct bindings |
| Text embedding | Qwen3-Embedding-0.6B | EmbeddingGemma-300M, Qwen3-Embedding-4B | instruction-prefixed queries for situational search |
| Image embedding | SigLIP 2 (So400m or Base, by bake-off) | — | Apache-2.0; MobileCLIP2 excluded (research license) |
| Reranker | Qwen3-Reranker-0.6B | bge-reranker-v2-m3 | reranks top 50 over quote text + enrichment |
| Enrichment VLM | Qwen3-VL-8B (≥16 GB), Qwen3-VL-4B (8 GB) | Gemma 3/4 4B-class, newest Qwen VL at time of bake-off | GGUF Q4_K_M + mmproj |

Licenses must permit later commercial distribution; any candidate failing that is excluded.

### 9.2 Bake-off (first task of the plan)

A throwaway Python harness on the owner's Mac:

- Sample ~500 images from the real library (stratified: quotes, text-free mood images, stylized fonts).
- Eval set: owner-provided 10–20 real queries, each with known relevant images; extended by the owner labelling
  top results from pooled candidates (relevant / not) in a simple local labelling page.
- Metrics: nDCG@10, Recall@20, MRR; plus seconds/image for each tier and search latency.
- Output: a report picking models on the quality-vs-time frontier. The rule: take the highest-quality option whose
  Tier 1 time for 5,000 images is ≤ 15 min and whose Tier 2 time is ≤ ~12 h on the M4; prefer the smaller model
  when quality differs by < 2 nDCG points.
- The eval set and labels are kept in-repo (`eval/`) — paths and labels only, never image content — and reused by
  the Rust engine's regression test.

## 10. Search

1. Parse query (port of `search.py` operators). Remaining free text = meaning text.
2. Candidate retrieval, in parallel:
   - FTS5 BM25 over OCR text + VLM text (exact phrases and words; trigram tokenizer for partial/typo tolerance).
   - Vector kNN (sqlite-vec) over text embeddings of: quote text, enrichment summary+themes, situations.
   - Vector kNN over SigLIP 2 image embeddings using the SigLIP text tower (catches text-free mood images).
3. Fuse with Reciprocal Rank Fusion (k=60), weights tuned on the eval set.
4. Rerank top 50 with the reranker over a compact document (quote text + summary + situations).
5. Apply filters (folders, dates, has:text, excludes) before ranking; exact-phrase matches always rank first when
   the query contains quoted phrases.
6. `match:` levels map to score cut-offs calibrated on the eval set (fixes today's uncalibrated CLIP thresholds).
7. Optional **Deep search** toggle: the VLM's text model expands the query into themes/situations before
   retrieval (+1–2 s). Kept only if the eval shows a gain.

Latency budget (warm): parse < 1 ms, embeddings ~20–60 ms, retrieval < 30 ms, rerank ≤ 400 ms; total p95 < 600 ms
at 10k images. If reranking blows the budget on a machine, rerank top 20 instead.

"Similar" for an image: blend SigLIP neighbours (look) and text-embedding neighbours (meaning).

## 11. Data model (SQLite, single file in app data dir)

Tables: `sources`, `images` (id, source_id, rel_path, content_hash, size, mtime, w, h, status, error),
`ocr` (content_hash, engine, text), `enrichment` (content_hash, model_id, prompt_version, json, created_at),
`embeddings_meta` (content_hash, kind, model_id), sqlite-vec virtual tables per (kind, model) e.g.
`vec_text_quote`, `vec_text_situation`, `vec_image`, FTS5 table `fts_text`, `albums`, `album_items`,
`favorites`, `search_history`, `jobs` (durable queue), `schema_version`.

Derived data is keyed by `content_hash` so identical files share work. Thumbnails in a cache dir keyed by hash.

## 12. Models on disk

- Installer does not bundle models. First launch shows a setup screen: Tier 1 pack (~1–2 GB) required; Tier 2
  pack (~3–6 GB) optional, recommended on capable machines.
- Downloads from Hugging Face over HTTPS, resumable, SHA-256 verified against a pinned manifest in the app.
  This is the only network traffic and it carries no user data.
- Stored in the OS app-data directory; removable from Settings.

## 13. Errors, observability

- Every per-image failure recorded with phase + reason, shown in a "Needs attention" list with retry.
- Structured logs (`tracing`) to a rotating file in app data; "Copy diagnostics" in Settings.
- No `catch {}`: UI surfaces engine errors as toasts or inline states (UI-side work is minimal here; full polish
  in Project 2).

## 14. Testing

- `opal-core` unit tests with fake models (deterministic vectors) for parser, fusion, filters, store, jobs,
  resumability, migrations.
- Integration tests with real small models on a fixture set of ~30 images in-repo (license-clean, generated).
- Search-quality regression: Rust runner over the `eval/` set; CI fails if nDCG@10 drops > 2 points vs baseline
  (runs locally on the owner's library; CI runs the fixture subset).
- Frontend: Vitest for the API layer; Playwright smoke screenshots of main views.
- CI: GitHub Actions on `macos-latest` and `windows-latest`: build, test, fixture eval, unsigned installer artifact.

## 15. Decided by the owner

- Personal, local-only, no accounts. Windows + Mac now; iOS/Android later.
- Search by moment/meaning and by exact words are the core uses.
- Approach B (deep local AI reading), built in two steps.
- Best models, balanced against indexing time.

## 16. Calls made by the builder (owner may override)

- Rust core, Tauri commands instead of an HTTP server; Python only for the bake-off.
- Model candidates and the selection rule in §9.2.
- Enrichment pauses on battery and during active use by default.
- EXIF-date organizer dropped.
- Embeddings are not migrated from the old DB; albums/favorites/history are.
- Existing UI kept as-is visually; only wired to the new engine.

## 17. Open inputs needed from the owner

- 10–20 real queries with a few expected images each.
- Path to the quote library (for the bake-off sample).
- Access to a Windows machine (or VM) for a manual check before release.
