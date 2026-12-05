# Opal as a full photo library: roadmap and project 1 design

Approved direction (2026-12-05): Opal grows from a quote search engine into a complete local photo library that
rivals Apple Photos and Google Photos while keeping search deeper than both. The owner handed product and
technical calls to the builder. See PRODUCT.md for principles and anti-goals.

## Why

Nobody ships Google-level understanding with Apple-level polish, fully local, on both macOS and Windows.
Apple Photos is Mac-only and library-bound; Google Photos is cloud; Immich needs a server; Excire is local but
dated. Opal already has the hard part (a Rust engine with OCR, text and image vectors, fusion search).

## Approaches considered

| Approach | Trade-off | Verdict |
|---|---|---|
| Evolve Tauri + Rust core + React (chosen) | One UI for both OSes, styled per platform; web UI must be tuned hard to feel native | Keeps the engine, ships features once |
| Native UI per OS (SwiftUI / WinUI 3) over the Rust core | Most native feel; doubles every UI feature, slows everything | Rejected |
| Managed library (import/copy files like Apple Photos) | Easier invariants; takes ownership of users' files | Rejected: index folders in place |

## Roadmap (in order)

1. **Foundation**: capture date, camera and GPS metadata, EXIF orientation, filename dates for screenshots,
   timeline by capture date; then RAW (OS decoders) and video (OS thumbnails, playback), Live Photo pairing.
2. **Design system v3 + shell**: new visual language per OS; layouts (justified, square, masonry, details
   list); Years / Months / Days timeline with a scrubber; customizable sidebar; command palette.
3. **Search v2 + models**: query understanding (dates, places, people, camera, kinds) into filter chips;
   select text in photos; model manager with quality tiers by RAM; bring-your-own ONNX model; eval-gated.
4. **Organize**: ratings, flags, color labels, tags with auto keywords, smart albums, notes, metadata edits
   (XMP sidecars), batch actions.
5. **Discover**: people (local face recognition), places (map), automatic categories (screenshots, documents,
   receipts, quotes), memories.
6. **Viewer + editing**: non-destructive crop and adjustments, compare, slideshow, export.
7. **Import**: Apple Photos library, Google Takeout (JSON sidecars), Lightroom XMP.
8. **Production**: 100k+ scale, auto-update, signed installers, accessibility, localization.

## Project 1a: metadata foundation (this change)

- **Capture time** (`taken_at`, Unix seconds, absolute): EXIF `DateTimeOriginal` (then `DateTimeDigitized`,
  then `DateTime`) with `OffsetTimeOriginal` when present; without an offset the wall time is read in the
  machine's time zone (what Apple Photos does). No EXIF: a date in the file name (`Screenshot 2024-05-01 at
  10.12.33`, `IMG_20240501_101233`, `PXL_20240501_101233123`, `WhatsApp Image 2024-05-01 at 10.12.33`,
  `2024-05-01 10-12-33`). Neither: none, and views fall back to the file's modified time.
  Stored per file (`images.taken_at`, file names differ between copies) with its source (`exif`, `name`).
- **Media facts** per content (`media` table): camera make and model, lens, f-number, exposure, ISO, focal
  length, GPS latitude/longitude, EXIF orientation.
- **Orientation**: decoding applies EXIF orientation, so thumbnails and image vectors are upright. Thumbnails
  move to a new cache folder (`thumbs-v3`) and rotated images already analyzed are re-analyzed once.
- **Backfill**: rows from earlier versions are probed once on the next scan (`images.meta_v`).
- **Views**: "newest" orders by capture time, falling back to modified time; day headers use it too; the
  viewer's info panel shows camera, exposure and location.

Left to later sub-projects: RAW, video, Live Photos, map display, reverse geocoding.
