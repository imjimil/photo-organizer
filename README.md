<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Opal icon: a loupe over a 35 mm slide on a lightbox">
</p>

<h1 align="center">Opal</h1>

<p align="center">
  <strong>Find a photo by how it felt.</strong><br>
  A private photo library for macOS and Windows that you can search by feeling, by moment,<br>
  by the words inside an image, or by how it looks. Everything runs on your own computer.
</p>

<p align="center">
  <a href="https://imjimil.github.io/opal/">Website</a> ·
  <a href="https://github.com/imjimil/photo-organizer/releases/latest">Download</a> ·
  <a href="https://apps.microsoft.com/detail/9mzfvscvlj9f">Microsoft Store</a> ·
  <a href="#searching">Search guide</a> ·
  <a href="#building-from-source">Build from source</a> ·
  <a href="#how-it-works">How it works</a>
</p>

<p align="center">
  <a href="https://github.com/imjimil/photo-organizer/actions/workflows/ci.yml"><img src="https://github.com/imjimil/photo-organizer/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows-1f69bf" alt="Platforms: macOS and Windows">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202-15171c" alt="Built with Rust and Tauri 2">
  <img src="https://img.shields.io/badge/network-models%20only-2b7bd6" alt="Network: model downloads only">
</p>

<p align="center">
  <a href="https://imjimil.github.io/opal/">
    <img src="https://imjimil.github.io/opal/img/hope.jpg" alt="Opal showing results for &quot;quiet hope after a long winter&quot;: a Shelley quote about spring, cherry blossom, snowy pines, a dandelion, a sunrise over fog" width="100%">
  </a>
  <br>
  <sub>Results for <em>quiet hope after a long winter</em>. The website shows <a href="https://imjimil.github.io/opal/">the live version</a>.</sub>
</p>

---

You remember how a photo felt long after you forget its date or file name. Opal is built around that.
Type *missing someone*, *slow sunday morning* or *the feeling of being small*, and Opal finds the empty bench,
the coffee and the sleepy dog, the person under the northern lights. It also reads every word inside your
images, so a screenshot, a book page or a recipe card is one quoted phrase away.

Opal is also a full photo library: a timeline you can scrub through years, Themes, Memories, Places, People, albums,
duplicates, ratings and gentle edits. It indexes your folders where they are and never touches the originals.
It has no account, does no uploading and sends no telemetry. The only network traffic is a one-time,
checksum-verified download of the search models.

## Contents

- [Features](#features)
- [Searching](#searching)
- [Privacy](#privacy)
- [Installing](#installing)
- [Search models](#search-models)
- [How it works](#how-it-works)
- [Building from source](#building-from-source)
- [Testing and search quality](#testing-and-search-quality)
- [Bring your own models](#bring-your-own-models)
- [Project layout](#project-layout)
- [Contributing](#contributing)
- [Credits](#credits)

## Features

### Search by feeling, moment, words and look

| | |
|---|---|
| <img src="https://imjimil.github.io/opal/img/missing.jpg" alt="Results for missing someone"> | **By feeling.** Opal understands mood, not only objects. A feeling finds the empty bench, the late light on the water and the letter you saved. |
| <img src="https://imjimil.github.io/opal/img/sunday.jpg" alt="Results for slow sunday morning"> | **By a moment.** Describe the scene in your own words: coffee, a dog under a blanket, breakfast by the window. |
| <img src="https://imjimil.github.io/opal/img/words.jpg" alt="A Robert Frost poem with the matched words highlighted in the transcribed text"> | **By the words inside.** Text in every image is read on device, so screenshots, book pages, recipes and signs are all searchable. You can select it right on the photo and copy it out. |
| <img src="https://imjimil.github.io/opal/img/facts.jpg" alt="Results for beach last summer, with Summer 2026 shown as the understood date"> | **By when and where.** Dates, places, kinds and cameras in plain language: *beach last summer*, *screenshots from March*, *taken with the X100V*. Opal shows what it understood as chips you can remove. |

Results arrive as you type. Search is one keystroke away from every screen (<kbd>⌘F</kbd> / <kbd>Ctrl F</kbd>).

### A library that feels at home on your computer

| | |
|---|---|
| <img src="https://imjimil.github.io/opal/img/library.jpg" alt="The library grouped by month"> | **Timeline.** Years, Months and every photo, with one zoom between them. Justified rows (the default), a square grid or a details list, and a slider for photo size. A scrubber on the right edge jumps to any date at once. |
| <img src="https://imjimil.github.io/opal/img/memories.jpg" alt="Memories: This week in 2025, Iceland, New York, Italy and France"> | **Memories.** Trips away from home and *this week* in past years, built from when and where photos were taken. |
| <img src="https://imjimil.github.io/opal/img/places.jpg" alt="Places: a world map with pins and photos grouped by country"> | **Places.** GPS turned into city and country names offline, from the bundled GeoNames data. |
| <img src="https://imjimil.github.io/opal/img/dark.jpg" alt="The library in dark appearance"> | **Native on both platforms.** It follows the system's light and dark appearance, uses the system's materials and accent colour, and has Snap Layouts on Windows 11. |

Also included:

- **Collections.** One page for memories, people, places, themes, media types, tags and imports. Pin the ones you use to the sidebar.
- **Themes.** The scenes, moods and subjects that recur in *your* library gather on their own: *Golden hour*, *Dogs*, *Snowy peaks*, and for words, *Missing someone* or *Finding home*. Each photo is matched on device against about 170 hand-written themes, by how it looks and by what its words say, and joins one only when the match clearly stands out. Hide a theme, take a photo out, or keep a theme as an album; your changes stay.
- **People.** Faces are found and grouped on device (YuNet + SFace). Name a person, merge or hide them, and search with `person:"Maya"`.
- **Duplicates.** It catches identical files and near-copies (resized, recompressed or lightly cropped) that look alike *and* carry the same words, and suggests which copy to keep.
- **Albums, smart albums and tags.** Save any search as a smart album.
- **Ratings and flags.** Rate with 1 to 5 stars and pick or reject with <kbd>P</kbd> / <kbd>X</kbd> / <kbd>U</kbd>. Ratings and keywords already in XMP sidecars from Lightroom are read in.
- **Non-destructive edits.** Crop, rotate, light, contrast, colour and warmth. The original file is never rewritten.
- **Every format.** JPEG, PNG, WebP, GIF, BMP and TIFF are decoded in Rust. HEIC, HEIF, AVIF and camera RAW use the system decoder (ImageIO on macOS, WIC on Windows). Videos and Live Photos are supported too.
- **Command palette.** <kbd>⌘K</kbd> / <kbd>Ctrl K</kbd> goes to any view, album or folder, or changes a layout or setting.
- **Import** from a camera card or any folder.
- **Folder watching.** Anything added, moved or removed is picked up automatically.

## Searching

Type naturally. These all work:

| You type | Opal finds |
|---|---|
| `quiet hope after a long winter` | photos and saved quotes with that mood |
| `a dog asleep on the sofa` | the scene, described in your words |
| `"the grief stays"` | images containing that exact phrase |
| `visual: dark rainy window` | the look only, ignoring any text in the image |
| `beach last summer` | beaches, limited to last summer's dates |
| `screenshots from march` | screenshots, limited to March |
| `taken with the X100V` | photos from that camera |

You can combine plain words with operators:

| Operator | Meaning |
|---|---|
| `"exact phrase"` | The image's text must contain this phrase |
| `+word` / `-word` | The word must or must not appear |
| `visual:` or `type:visual` | Search by what is in the frame only |
| `has:text` | Only images that contain text |
| `person:"Name"` | Photos of a named person |
| `tag:"Road trip"` or `#travel` | Photos with that tag |
| `in:Folder` / `-in:Folder` | Include or exclude a folder |
| `after:2024-06` / `before:2025` | Date range |
| `rating:4+` | At least four stars |
| `camera:x100v` | Camera make or model |

## Privacy

Opal is local-first by design, not by setting.

- **Your photos never leave your computer.** Text recognition, embeddings, face grouping, places and search all run on your machine.
- **Opal goes online for two things.** On first run Opal downloads the search models from Hugging Face over HTTPS, at pinned revisions, and checks each file against a SHA-256 hash. The copy from GitHub also asks GitHub once a day whether there is a newer version, and downloads it; store copies leave that to their store. Neither request says anything about you or your library. There is no telemetry, no analytics and no account.
- **Your files stay where they are.** Opal indexes folders in place. Edits, ratings, albums and people live in Opal's own database. Originals are never moved or rewritten.
- **Your data is in a single SQLite file** in the app data folder:
  - macOS: `~/Library/Application Support/com.opal.gallery/`
  - Windows: `%APPDATA%\com.opal.gallery\`

  Thumbnails sit in the app cache folder and can be rebuilt. When a photo has been gone from every folder
  for 30 days, Opal forgets what it worked out about it (text, analysis, faces, thumbnails). Your favorites,
  albums, tags, ratings and edits are kept, so a photo that comes back returns as you left it.

## Installing

Download the latest build from [Releases](https://github.com/imjimil/photo-organizer/releases/latest) and add a
folder of photos. You can browse right away. Search turns on once the models finish downloading.

Opal is always free here on GitHub. It is also on the [Microsoft Store](https://apps.microsoft.com/detail/9mzfvscvlj9f)
as a paid app, for automatic updates and to support development. It is the same app.

**Requirements**

| | |
|---|---|
| macOS | macOS 13.4 or later on Apple silicon (M1 or later). Core ML acceleration |
| Windows | Windows 10 or 11 with WebView2 (built into Windows 11). DirectML acceleration on any DirectX 12 GPU |
| Memory | 16 GB for the Best models, 8 GB for Compact. Opal suggests the right pack for your machine |
| Disk | 1.5 GB (Best) or 1.9 GB (Compact) for models, plus about 40 MB for People |

On Windows, HEIC needs Microsoft's free *HEIF Image Extensions* and camera RAW needs the *Raw Image Extension*.
Both come from the Microsoft Store, and Raw ships with recent Windows 11.

## Search models

Opal offers two packs, chosen by a measured bake-off (see [How it works](#how-it-works)):

| Pack | Meaning (text) | Look (image) | Size | Best for |
|---|---|---|---|---|
| **Best** | EmbeddingGemma 300M | SigLIP 2 So400m, 384 px | 1.5 GB | 16 GB machines. Finds the most, especially by feeling |
| **Compact** | EmbeddingGemma 300M | SigLIP 2 Base, 384 px | 1.9 GB | 8 GB machines. About 3× faster to index |

People uses YuNet (face detection, MIT) and SFace (face recognition, Apache 2.0) from the OpenCV model zoo,
about 39 MB, whichever pack you choose. Text recognition uses the OS engine: Apple Vision on macOS,
`Windows.Media.Ocr` on Windows. You can switch packs or remove one in **Settings ▸ Search & People**.

## How it works

```
                    ┌────────────────────── Tauri 2 shell (src-tauri) ──────────────────────┐
  React 19 UI  ───▶ │  commands  ·  window & menus  ·  logging  ·  single instance  ·  trash │
  (frontend/)       └───────────────────────────────┬───────────────────────────────────────┘
                                                    │
                                    opal-core (crates/opal-core), pure Rust
   ┌──────────────┬──────────────┬─────────────────┼──────────────┬──────────────┬─────────────┐
   │ library      │ jobs         │ search          │ store        │ faces        │ geo, memories│
   │ scan, hash,  │ background   │ parse → plan,   │ SQLite +     │ YuNet detect,│ offline      │
   │ decode,      │ stages:      │ understand,     │ FTS5 trigram │ SFace embed, │ GeoNames,    │
   │ thumbs, meta,│ OCR → text   │ hybrid recall,  │ + sqlite-vec │ grouping     │ trips, this  │
   │ watch, dupes │ embed → image│ one-scale rank, │              │              │ week         │
   │              │ embed → faces│ similar         │              │              │              │
   └──────────────┴──────────────┴─────────────────┴──────────────┴──────────────┴─────────────┘
                     ONNX Runtime (Core ML on macOS, DirectML on Windows, CPU fallback)
```

**Indexing.** A scan walks each source, hashes files with BLAKE3, reads EXIF, GPS and XMP, and writes
thumbnails. Browsing works as soon as that is done. Four background stages then fill in what search needs, with
each stage's status kept per image:

1. **OCR.** The OS text recogniser reads every line with its position, so the viewer can lay selectable text over the photo.
2. **Text embedding.** EmbeddingGemma turns that text into a meaning vector.
3. **Image embedding.** SigLIP 2 turns the pixels into a vector in the same space as text queries.
4. **Faces.** YuNet finds faces and SFace turns each into an identity vector for grouping.

Indexing is resumable across restarts and yields to the machine: it backs off on battery and under memory
pressure. **Settings ▸ Performance** sets how hard it works. It is built for 100,000+ items.

**Searching.** A query is parsed into a plan: operators, quoted phrases, and plain language that means a filter
(*last summer*, *screenshots*, *taken with the X100V*). Everything left over is search text. That text is
embedded twice: by the text model against OCR meaning vectors, and by SigLIP's text tower against image vectors.
Every candidate then gets one score, measured against what is ordinary in this library: how far its look stands
out, plus what its words mean (only where there are enough words to mean something), plus how well it fits the
query's mood. A search like *blurry sunset after the worst day* reads as exhausted and sad, and lifts photos and
quotes that feel that way; *a bicycle* has no mood. Strong matches show first, weaker ones on request. Quoted phrases are
matched exactly through the FTS5 trigram index and pinned to the top. Vectors live in `sqlite-vec`, beside
everything else, in one SQLite file.

**Why these models.** Candidates were scored on a labelled eval set of 21 queries across moment, feeling, exact
and visual searches (nDCG@10 primary), measured on a 16 GB M4 MacBook:

| Configuration | nDCG@10 | Recall@20 | MRR |
|---|---|---|---|
| **EmbeddingGemma 300M + SigLIP 2 So400m (RRF)** | **0.739** | **0.820** | **0.917** |
| Qwen3-Embedding 0.6B + SigLIP 2 So400m | 0.707 | 0.782 | 0.933 |
| EmbeddingGemma alone | 0.680 | 0.765 | 0.929 |
| SigLIP 2 So400m alone | 0.632 | 0.705 | 0.881 |
| CLIP ViT-B/32 alone | 0.500 | 0.575 | 0.694 |
| Keyword search (FTS) alone | 0.407 | 0.461 | 0.667 |

The models were chosen with rank fusion (RRF). The one-scale score that replaced it holds the quote set (0.735) and
nearly doubles a second set of 60 searches over 2,000 everyday photos, from 0.460 to 0.833. The full report is in [`eval/bakeoff-report.md`](eval/bakeoff-report.md).

## Building from source

**Prerequisites**

- [Rust](https://rustup.rs) stable
- [Node.js](https://nodejs.org) 22 and npm
- The [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS: Xcode Command Line Tools on macOS; Microsoft C++ Build Tools and WebView2 on Windows

```sh
git clone https://github.com/imjimil/photo-organizer.git
cd photo-organizer
npm install                 # Tauri CLI
npm ci --prefix frontend    # UI dependencies

npm run dev:desktop         # run the app with hot reload
npm run build:desktop       # build a release bundle (.app/.dmg on macOS, .msi/.exe on Windows)
```

**Working on the UI in a browser.** `npm run dev` serves the frontend alone at `http://localhost:5173` with
an in-browser stand-in for the Rust backend (`frontend/src/dev/mock.ts`). Add `?platform=mac` or `?platform=win`
to preview either platform's design, or `?setup=1` to preview the first-run model download.

**Logs** are written to the app's log folder. **Settings ▸ Help ▸ Copy diagnostics** copies the version,
library counts and recent log lines (never images or their text) for a bug report.

## Testing and search quality

```sh
cargo test -p opal-core                                 # engine: scan, decode, search, faces, dupes, memories…
cargo clippy -p opal-core --all-targets -- -D warnings
cargo clippy -p opal -- -D warnings                     # the Tauri app

cd frontend
npx tsc -b && npx eslint src && npx vitest run          # types, lint, unit tests
```

CI runs all of this on macOS and Windows for every push and pull request.

**Measuring search quality.** `opal-eval` indexes a library and scores it against `eval/queries.yaml` and
`eval/labels.jsonl` (nDCG@10, Recall@20, MRR, and how right and complete the shown matches are), with an optional baseline to catch regressions:

```sh
cargo run --release -p opal-core --bin opal-eval -- \
  --library ~/Pictures/eval-set --db /tmp/eval.db --models-dir <models folder> \
  --baseline eval/baseline.json
```

Pass `--config eval/models-compact.toml` to score another model set, and `--update-baseline` to accept new numbers.

## Bring your own models

Power users can point Opal at their own ONNX models in **Settings ▸ Models ▸ Your own models**. The folder
holds an `opal-models.toml` and the files laid out as `<folder>/<hf_repo>/<file>`:

```toml
[text_embedder]
hf_repo = "onnx-community/embeddinggemma-300m-ONNX"
onnx_file = "onnx/model.onnx"
tokenizer_file = "tokenizer.json"
dim = 768
max_tokens = 512
query_prefix = "task: search result | query: "
doc_prefix = "title: none | text: "

[image_embedder]
hf_repo = "onnx-community/siglip2-so400m-patch16-384-ONNX"
vision_onnx = "onnx/vision_model.onnx"
text_onnx = "onnx/text_model.onnx"
tokenizer_file = "tokenizer.json"
image_size = 384
dim = 1152
text_max_tokens = 64

[fusion]
w_fts = 0.0
w_text_vec = 1.0
w_image_vec = 1.0
```

Before switching, Opal loads the models and runs a sanity check: obvious sentence and colour matches must rank
first. If the check fails, Opal tells you what failed and keeps the current models.

## Project layout

```
crates/opal-core/      the engine, no UI: library, jobs, search, store, faces, ocr, embed, models, geo
  src/bin/opal-eval.rs   search-quality harness
  tests/                 integration tests with fixtures
  data/                  bundled GeoNames places and countries (CC BY 4.0)
src-tauri/             the desktop shell: Tauri commands, window, menus, logging
frontend/              React 19 + TypeScript + Vite UI
  src/components/        Grid, Viewer, Sidebar, SearchField, Memories, Places, People, Duplicates…
  src/dev/mock.ts        browser stand-in for the backend
eval/                  eval queries, labels, model configs and the bake-off report
PRODUCT.md, DESIGN.md  what Opal is for, and how it looks and behaves
```

## Contributing

Issues and pull requests are welcome. Before you open a PR:

- Read [`PRODUCT.md`](PRODUCT.md) and [`DESIGN.md`](DESIGN.md). Opal says no to accounts, cloud features, telemetry and anything that sends photos off the machine.
- Run the checks in [Testing](#testing-and-search-quality). Windows-only code is verified in CI.
- If a change touches search ranking or models, include `opal-eval` numbers before and after.

## Credits

- Sample photos on the website and in this README are from [Unsplash](https://unsplash.com). The quotes are in the public domain.
- Place names from [GeoNames](https://www.geonames.org) (CC BY 4.0).
- Models: [EmbeddingGemma](https://huggingface.co/google/embeddinggemma-300m) (Gemma Terms of Use), [SigLIP 2](https://huggingface.co/google/siglip2-so400m-patch16-384) (Apache 2.0), [YuNet and SFace](https://github.com/opencv/opencv_zoo) (MIT, Apache 2.0), with ONNX exports from [onnx-community](https://huggingface.co/onnx-community).
- Built with [Tauri](https://tauri.app), [ONNX Runtime](https://onnxruntime.ai) via [`ort`](https://github.com/pykeio/ort), [SQLite](https://sqlite.org), [sqlite-vec](https://github.com/asg017/sqlite-vec), and [React](https://react.dev).
