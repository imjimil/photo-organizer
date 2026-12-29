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
- `opal-eval` on the same library: **nDCG@10 0.730, Recall@20 0.797, MRR 0.865, p95 query 121 ms** (`eval/baseline.json`),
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

## Compact pack (2026-12-05)

EmbeddingGemma-300M + SigLIP 2 Base patch16-384 (fp32, `eval/models-compact.toml`), same library, queries and
weights, `opal-eval --config eval/models-compact.toml`:

| | Best (So400m) | Compact (Base) |
|---|---|---|
| nDCG@10 | 0.730 | 0.667 |
| Recall@20 | 0.797 | 0.752 |
| MRR | 0.865 | 0.863 |
| Image indexing | 1.8 img/s | 5.0 img/s |
| p95 query | 121 ms | 52 ms |
| Peak RSS (full run) | 4.6 GB | 2.6 GB |
| Download | 6.4 GB | 2.8 GB |

The first result is as good; deeper ranking is weaker (feeling queries q04, q18 and q21 lose most). Default
below 16 GB of memory, where Best's 4.6 GB peak competes with everything else the machine is doing.

## One-scale ranking (2026-12-27)

Rank fusion gave every photo with a scrap of text as much say as one that looks right. Each photo now gets one score
from its look, its words (when it has enough of them), a literal match and the query's mood (`search/score.rs`,
`search/mood.rs`). nDCG@10 / MRR, same libraries and models:

| | Everyday, before | Everyday, now | Quotes, before | Quotes, now |
|---|---|---|---|---|
| Best | 0.460 / 0.687 | **0.833 / 0.958** | 0.715 / 0.905 | **0.735 / 0.929** |
| Compact | 0.447 / 0.643 | **0.831 / 0.936** | 0.648 / 0.863 | **0.682 / 0.905** |

The constants were chosen on these sets with Best; Compact is the closer thing to an unseen test. Feelings have their
own set, graded by hand (`eval/mood/README.md`).

## Tried in December 2026 and not offered

Two newer or larger models, on the same sets and ranking as Best (int8, M4 with 16 GB):

| | Everyday nDCG@10 / MRR | Quotes nDCG@10 | Image step | Download on top of Best |
|---|---|---|---|---|
| Best | **0.837 / 0.967** | 0.728 | 1.5 to 2.0 photos/s | |
| SigLIP 2 Giant (patch16-384) for images | 0.833 / 0.947 | 0.743 | 0.9 photos/s | 1.9 GB |
| EmbeddingGemma 2 for words | not run | level (see below) | | 0.3 GB |

- **SigLIP 2 Giant**: no better on everyday photos, and its quotes gain is inside the run-to-run noise (up to 0.04).
  Half the speed and a bigger download for nothing a person would notice.
- **EmbeddingGemma 2**: with the shipped thresholds 0.655, but its scores sit on another scale. Each model at its own
  best threshold, without the mood part: 0.715 against 0.711. It would mean re-reading every library for no gain.

A larger pack earns a place in Settings only with a clear gain on both sets.
