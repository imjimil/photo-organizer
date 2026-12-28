# Indexing speed (Phase C, 2026-12-11)

`opal-eval` on the 244-photo eval library, M-series Mac with 16 GB, CPU unless noted. Times are whole runs
(scan, read text, learn meaning, look at images, search eval). Peak is resident memory sampled each second.
Back-to-back runs heat the Mac: the same image step measured 4.0 to 5.9 photos/s across runs, so compare
per-step rates and expect a few seconds of noise. nDCG@10 moves by up to 0.04 between identical runs (fp32
Best measured 0.684 and 0.728), so a change is kept only if it holds or improves across runs.

## Best pack (SigLIP 2 So400m)

| | Image step | Whole run | nDCG@10 | Download |
|---|---|---|---|---|
| fp32 (before) | 1.1 to 1.2 photos/s | 258 to 280 s | 0.684, 0.728 | 6.4 GB |
| int8 image + text towers, int8 Gemma (now) | 1.5 to 2.0 photos/s | 162 to 204 s | 0.732, 0.737, 0.733 | 1.5 GB |

Peak memory footprint (macOS) 5.09 GB fp32, 4.58 to 4.69 GB int8.

## Compact pack (SigLIP 2 Base)

| | Image step | Text step | nDCG@10 | Peak | Download |
|---|---|---|---|---|---|
| fp32 (before) | 5.7 photos/s | 13.4 photos/s | 0.667 | 4.5 GB | 2.8 GB |
| int8 Gemma, sorted text batches of 8 (now) | 4.0 to 5.9 | 17.8 | 0.658 | 3.8 GB | 1.9 GB |
| everything int8 (rejected) | 5.9 | 32.5 | 0.652 | 3.6 GB | 0.8 GB |

All-int8 Compact lost 0.015 nDCG to fp32 with no faster image step, so its SigLIP Base stays fp32.

## Text batches

Gemma ran 32 texts at a time, each padded to the longest. Sorting by length and running 8 at a time
(`embed/text_onnx.rs`): text step 12.9 → 17.8 photos/s, its peak 3.4 → 2.5 GB, same results.

## Tried and dropped

- **Core ML (image model).** MLProgram can't parse the export (`auto_pad VALID` Conv); rewritten to explicit
  pads it parses but fails "Error in building plan" on GPU and on all units. NeuralNetwork on all units hangs in
  the Neural Engine compiler; on GPU it fails every prediction. Acceleration stays opt-in and off by default.
- **No CPU memory arena.** Peak unchanged (4.2 GB), slightly slower.

## Not reached

Compact's peak is 3.8 GB, not the 2.5 GB the spec hoped for: what remains is the image step with the text
model resident for search. Settings states each pack's memory need.

## Searching 100,000 photos (2026-12-27)

`cargo run --release -p opal-core --example search_speed`, random vectors, one photo in five with words, 600 results,
without the models (about 75 ms more on the same M4):

| | p50 | p95 |
|---|---|---|
| Nearest neighbours from sqlite-vec, repeated deeper: plain search | 964 ms | 997 ms |
| the same with three moods | 1,301 ms | 1,365 ms |
| **Vectors in memory, every photo scored: plain** | **70 ms** | **71 ms** |
| **the same with three moods** | **85 ms** | **85 ms** |
| **plain, in a folder holding 100 of the photos** | **419 ms** | **422 ms** |

The first search after a start reads the vectors, 0.3 to 0.8 s at this size, beside about 1.5 s for the models. They take
about 260 MB at 100,000 photos and are freed with the models after ten idle minutes.

A narrow filter is over the 300 ms target at this size: once few of the best 1,000 photos pass, every photo's row is
read. Filtering in SQL first would fix it, if libraries this big ever make it felt.
