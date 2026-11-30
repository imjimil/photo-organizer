# Model bake-off — Tier 1 (2026-11-29)

Library: `~/Downloads/demo_photos` (249 quote/mood images, 244 unique). Eval set: `eval/queries.yaml`
(21 queries: moment, feeling, exact, visual) with graded labels in `eval/labels.jsonl` (169 labels).
Hardware: MacBook M4, 16 GB. Metrics: nDCG@10 (primary), Recall@20, MRR.

## Results (Python harness, `eval/bakeoff/run_candidates.py`)

| Configuration | nDCG@10 | Recall@20 | MRR |
|---|---|---|---|
| **EmbeddingGemma-300M (OCR text) + SigLIP 2 So400m (image), RRF w=(fts 0, text 1, image 1)** | **0.739** | **0.820** | **0.917** |
| Qwen3-Embedding-0.6B + SigLIP 2 So400m, same weights | 0.707 | 0.782 | 0.933 |
| EmbeddingGemma alone | 0.680 | 0.765 | 0.929 |
| Qwen3-Embedding-0.6B alone | 0.634 | 0.720 | 0.861 |
| SigLIP 2 So400m alone | 0.632 | 0.705 | 0.881 |
| SigLIP 2 Base alone | 0.621 | 0.659 | 0.851 |
| CLIP ViT-B/32 alone (the old app) | 0.500 | 0.575 | 0.694 |
| FTS (exact words) alone | 0.407 | 0.461 | 0.667 |

Adding FTS to the fused ranking *hurt* (w_fts 0.5 → 0.701): exact words are handled by phrase pinning instead.
Qwen3-Embedding-4B was excluded: fp16 weights (8 GB) swap-thrashed the 16 GB machine.

## Cost (ms per image, indexing)

| Stage | Python bake-off | Rust engine (CPU, 244 imgs) |
|---|---|---|
| Apple Vision OCR | 229 | ~290 (3.4 img/s, 4 threads) |
| EmbeddingGemma (docs) | 23 | ~80 (12 img/s, incl. OCR read) |
| SigLIP 2 So400m (image) | 254 (MPS fp16) | ~550 (1.8 img/s, CPU fp32) |

Tier 1 for 5,000 images ≈ 25 min OCR + 7 min text + 46 min images. Text search is usable after ~32 min
(stage order OCR → text → image). Image stage is the next optimisation target (fp16 / accelerator, measured).

## Rust engine parity

- EmbeddingGemma vectors match Python (test `real_text_matches_python`).
- SigLIP image vectors cosine 0.985–0.999 vs. Python fp16; text tower 1.000.
- `opal-eval` on the same library: **nDCG@10 0.728, Recall@20 0.807, MRR 0.865, p95 query 114 ms** (`eval/baseline.json`),
  within 0.02 of the Python harness. Remaining gap is OCR text differences (q07).
- Full Tier 1 run (scan + OCR + text + image, 244 images): ~4 min, RSS peak 4.6 GB, steady 2.7 GB.

## Memory

ort 2.0.0-rc.15 defaults to `AutoDevicePolicy::MaxEfficiency`, which routed sessions to the NPU through CoreML
and spiked peak RAM ~5× (Gemma 1.2 GB → 6.6 GB; SigLIP towers → 9 GB+). The engine pins `PreferCPU`:
Gemma 0.58 GB, SigLIP (both towers) 3.55 GB peak. Accelerators are opt-in (`OPAL_EP=accel`).

## Tier 2 (VLM enrichment) probe

Qwen3-VL-4B Q4_K_M via llama-server with JSON-schema output: 11.6 s/img, accurate quote transcription
and author, sensible themes/emotions. 5,000 images ≈ 16 h — too slow as configured; Plan 2 must cut it
(smaller image input, shorter schema, skip duplicates/no-text images) before shipping.

## Weak queries

q18 "doomed tragic love from greek myth" (0.21) and q06 "hope…" (0.41) need world knowledge or themes,
which is what Tier 2 enrichment targets.
