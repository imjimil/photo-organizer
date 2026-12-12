# Opal next: from a great search engine to a library people recommend

Direction (2026-12-11): the owner approved all seven areas of the 2026-12-11 audit, except localization, and
handed the product and technical calls to the builder. **The bar is UI, UX and accuracy.** People should point to
Opal when they talk about how a desktop app should look, move and behave. Every feature below ships with its
DESIGN.md section (sketch, motion, keyboard, both platforms, light and dark, reduced motion) before code, and
nothing ships without tests and a screenshot check of both looks.

## Why

Opal's search engine is ahead of everything local. The audit found the rest of the experience behind it:
1. People's organizing work lives only in one SQLite file, which can't be exported or backed up.
2. Basic actions people expect are missing (export, share, slideshow, print, undo, compare).
3. Indexing a real library takes hours, and the model download is large.
4. Search accuracy is proven on 249 quote images, not on ordinary photos.
5. Phone photos and cloud folders have no easy way in.
6. Release basics are missing: an updater for direct downloads, accessibility, diagnostics.
7. Smaller gaps: pets, video content, RAW+JPEG pairs and bursts, notes.

## Goals

- Nothing a person does in Opal can be lost to a broken database, and all of it can leave Opal in open formats.
- Every everyday action in Apple Photos or Google Photos exists, and is quicker in Opal.
- Indexing 10,000 photos finishes overnight on an 8 GB laptop and doesn't make the machine unusable. Search
  is useful within minutes.
- Search accuracy is measured on everyday photos as well as quotes, and doesn't regress.
- The app works with a screen reader and with only a keyboard.

## Non-goals (this round)

- Localization (owner's call).
- A phone app or any sync. The anti-goals still stand: no accounts, cloud, telemetry or social features.
- Recognizing individual pets (no open model does this well; revisit). "Pets" as a kind is in scope.
- Writing into original files. Sidecars only.

## Anti-goals (a failure even if it works)

- A feature that looks bolted on: a web-app dialog, a generic modal, motion with no meaning, a setting nobody
  needs.
- Surprising writes to people's folders. Sidecars are opt-in and say exactly what they write.
- Forcing cloud downloads (iCloud Drive, OneDrive placeholders) just by scanning.
- A slower or memory-hungrier index in exchange for accuracy no one can measure.

## Constraints

- One UI for both platforms (Tauri 2 + React). Mac App Store build is sandboxed with
  `files.user-selected.read-write` and bookmarks, so sidecars inside chosen folders are allowed.
- Store builds update through their stores. The updater exists only in GitHub builds.
- Models up to ~4 GB in memory; one heavy job at a time; 16 GB is the development machine, 8 GB the target floor.
- House rules from CLAUDE.md: migrations append-only, mock every command, icons in three places, `isMac` for
  platform looks.

## Research summary (sources in the audit and this round)

- **Sidecar naming.** Lightroom writes and reads only `IMG.xmp`. darktable and digiKam write `IMG.CR2.xmp`
  and darktable also *reads* `IMG.xmp`. Lightroom ignores `.CR2.xmp`.
- **Takeout JSON.** Sidecar names are inconsistent: `x.jpg.json`, `x.jpg.supplemental-metadata.json` and
  truncated forms (`.supplemental-me.json`, `.suppl.json`). The duplicate counter can land in the wrong place
  (`image.jpg(1).json`). `geoData` is `0,0` when unknown, and `-edited` copies sit beside the originals.
- **Rust XMP.** `xmp_toolkit` wraps Adobe's C++ SDK, which is heavy, MSVC-only on Windows, and slow to build.
  `xmpkit` is young. Opal already parses XMP by hand. Decision: a small writer that edits only Opal's
  properties inside an existing packet, tested to preserve everything else.
- **Share sheet.** `tauri-plugin-sharekit` uses `NSSharingService` on the Mac and WinRT `DataTransfer` on
  Windows. We'll read its source before adopting it, or write the ~150 lines ourselves with `objc2-app-kit`
  and `windows`, which are already dependencies.
- **Map.** MapLibre with a bundled PMTiles world map roughly doubles in size per zoom level. A useful world map
  is tens of MB, plus fonts. Decision: grow the existing offline Natural Earth map (pan, zoom, clustered
  photo pins) instead of adding a map engine.
- **Captions.** There's no reliable CPU benchmark. Florence-2-base (230M, MIT) and SmolVLM-256M are the
  candidates; we measure both on our own machine and eval before choosing.
- **Accessibility.** WebKit's accessibility tree can go stale when a virtualized list recycles rows. Keep
  `aria-rowcount` and `aria-rowindex` accurate for the whole list, and test with real VoiceOver and Narrator.
- **Bursts.** The usual method: adjacent shots by time, close in perceptual hash or embedding, best shot by
  sharpness and faces.
- **Core ML.** Use the MLProgram format (keeps fp32 unless told otherwise; more operators), static shapes and
  a compiled-model cache. The memory spike came from the default device policy routing to the NPU.

## Approaches considered (overall)

| Approach | Trade-off | Verdict |
|---|---|---|
| One phase per audit item, in audit order | Simple, but undo and export wait behind indexing work | Rejected |
| **Data safety first, then everyday actions, then speed and accuracy, then reach** (chosen) | Each phase ships alone; protects users before adding features | Chosen |
| Big-bang release with everything | Nothing reaches users for months; risky | Rejected |

## Phases (in order; each ships as its own release)

### A. Your work is safe and portable

**A1. XMP sidecars (opt-in).** Settings ▸ Library ▸ "Save ratings, tags and people to sidecar files". The
explanation underneath names the file (`IMG_0001.xmp`), says what's in it, and says Lightroom, darktable and
digiKam read it. Turning it on offers to write sidecars for the existing library, with progress.
- **Which file:** an existing sidecar wins (Lightroom-style first, then darktable-style). Otherwise a RAW
  photo gets `IMG.xmp` (Lightroom, also read by darktable) and anything else gets `IMG.JPG.xmp` (no clash
  between `IMG.JPG` and `IMG.HEIC`). Videos too (`clip.MOV.xmp`).
- **What:**
  - `xmp:Rating` (a reject is −1, Lightroom's convention).
  - `dc:subject` (tags).
  - `lr:hierarchicalSubject` isn't written.
  - `dc:description` (notes, after A3), and `xmp:Label` isn't written.
  - People as MWG regions (`mwg-rs:Regions`, face rectangles plus names), which Lightroom, digiKam and Picasa
    read.
  - Opal's own crop, turns, adjust and pick flag go under an `opal:` namespace, so a reinstall restores
    them. Other apps ignore it.
- **How:**
  - Each written file is a minimal packet. An existing one is edited in place: our properties are
    replaced, everything else is kept byte for byte.
  - Writes are atomic (temp file plus rename) and debounced (2 s after the last change, batched).
  - The watcher ignores `.xmp`.
  - A failure (read-only drive) shows once in Need attention, never as an error dialog.
  - Reading on scan keeps its rule: a sidecar wins only where Opal has no mark, and Opal's own `opal:`
    values restore edits.
- **Test:**
  - Round-trip with real Lightroom, darktable and digiKam sidecars as fixtures.
  - Unknown properties survive.
  - Entities and non-ASCII tags are escaped.
  - A reject reads back as a reject.

**A2. Library backups (automatic, on by default).**
- **When:** once a day, at launch or idle.
- **How:** SQLite's online backup (`VACUUM INTO`) to `backups/opal-YYYY-MM-DD.db`. Keep 7 daily and 4 weekly.
  Thumbnails and vectors aren't backed up: they can be rebuilt, and the backup stays small.
- **Settings ▸ Library ▸ Backups:**
  - "Last backup today at 9:14" and Back Up Now.
  - Show in Finder / Explorer.
  - Restore…: a list of dates with item and album counts. A confirm sheet says what changes, then Opal
    restarts on the restored file and keeps the current one as `before-restore`.
- **Integrity:** `PRAGMA integrity_check` on the copy before keeping it. A corrupt live database at launch
  offers the newest good backup.

**A3. Notes.** One free-text note per content in the info panel, under the title area. It's a growing
textarea with a placeholder ("Add a note"), saved on blur and after 600 ms of idle. It's searchable (FTS,
"Notes" match kind) and written to XMP `dc:description`.

### B. Everyday actions, done better

**B1. Undo and Redo** (⌘Z / ⇧⌘Z; Ctrl on Windows; Edit menu items named for the action: "Undo Rating").
- **Covers:** favorite, rating, flag, tags, album add and remove, rotate, crop, adjust, notes, Remove from
  Theme, Not This Person, rename person, merge people, hide theme or person.
- **How:** a frontend stack of `{label, do, undo}` built from existing commands. It caps at 100 and clears
  when the library changes under it.
- **Trash:** Move to Trash isn't undoable everywhere, so its confirm stays. Its toast offers "Show in Trash".
- **Toast:** after a bulk action (≥ 2 items) a toast says "Rated 12 photos · Undo" for 5 s.

**B2. Export** (⇧⌘E, selection bar, viewer ⋯, palette). A sheet:
- **Format:** Original file / JPEG / PNG (HEIC on the Mac).
- **Size:** Full / Large 2048 / Medium 1024 / Small 640 / custom long edge.
- **Quality:** JPEG slider with an estimated total size.
- **Edits:** "Include edits" (on), "Include location" (on; off strips GPS), "Include ratings, tags and notes"
  (on, written as embedded XMP for JPEG).
- **Names:** "Same as original / Date and time / Title + number".
- **Destination:** Choose…, remembered.

Live Photos export the still (option: both). It runs as an import-style job with progress and Stop. Names never
overwrite: a taken name gets " (2)". The edit renderer is the one that makes display copies (`library::adjust`,
crop, turns). When done, a toast says "Exported 24 photos · Show".

**B3. Share** (the platform share icon in the selection bar and the viewer toolbar; no shortcut).
- **Mac:** `NSSharingServicePicker` anchored to the button: AirDrop, Messages, Mail, Notes.
- **Windows:** the share UI.
- **What goes:** an export at Large with edits and location, staged in a temp folder that's cleaned the next
  day. Originals are shared when "Share originals" is held (⌥ on the Mac, Shift on Windows).

**B4. Slideshow** (viewer ⋯ ▸ Play Slideshow, palette, Space on a selection or album).
- **Look:** full screen, black, the photo fit. The transition is a 900 ms crossfade with a slow 1.04 scale
  ("Ken Burns", off with reduced motion).
- **Timing and controls:** 4 s per photo; videos play through. Controls appear on mouse move and hide after
  2 s: ◀ ▮▮ ▶, speed (3/4/6 s), Shuffle, ✕.
- **Keys:** Space pauses, ←/→ step, Esc ends on the current photo in the viewer.

**B5. Compare** (select 2–4 ▸ Compare, or ⌥C). Side by side, equal panes.
- **Zoom:** zoom and pan are linked (Z or double-click zooms to 100% at the same point in all panes).
- **Ratings:** each pane shows its stars and flag; 1–5 / P / X act on the pane under the pointer or the focused
  one (Tab moves focus).
- **Narrowing:** "Remove from Compare" narrows the set; ending with one opens it in the viewer.

**B6. Print** (⌘P on a selection or in the viewer). A print preview sheet with three layouts (one per page,
two per page, contact sheet of 20) and a "Show titles and dates" checkbox. It renders a print-only page through
the system print dialog (WKWebView/WebView2 `print`). The paper and printer come from the OS.

**B7. Interactive map.** The Places view becomes a pannable, zoomable map:
- **Zoom:** scroll or pinch, ± buttons, double-click; 1–12× on the existing projection.
- **Detail:** Natural Earth coastlines, countries and admin-1 borders at higher zoom (bundled, ~3 MB).
- **Pins:** photo pins clustered into round thumbnails with counts (like Apple Photos). Clicking a cluster
  zooms to it; a single city opens its photos.
- **List:** the list stays below for people who prefer it.
- **Motion:** zoom animates 300 ms with `--ease`, and clusters split and merge with a 200 ms position tween.

**B8. Bring photos in from other apps.**
- **Google Takeout** (automatic when a folder holds Takeout JSON):
  - `photoTakenTime` when the file has no EXIF date, `geoData` when it has no GPS (ignoring 0,0),
    `favorited` → Favorite, `description` → note. Each applies only where Opal has nothing.
  - All sidecar name variants are matched: truncated forms, `(1)` misplacement, `-edited` copies (stacked with
    the original; see E2).
  - Album folders (a `metadata.json` with a title) → a one-time prompt: "Make 14 albums from your Google
    Photos albums?".
- **Apple Photos** (Mac): File ▸ Import ▸ From Photos Library…, through PhotoKit (public API, works in the
  sandbox with Photos permission).
  - Copies originals (downloads from iCloud with progress when needed) into a library folder, the same way
    Import does.
  - Brings over favorites, albums, capture dates, places and Live Photo pairs.
  - The sheet says keywords and people names can't come through PhotoKit, so nothing is promised that won't
    happen.

### C. Fast indexing

Measure first, with `opal-eval` timing per stage on the 249-image set and a 2,000-image everyday set (D1).
Then, in order, keeping each change only if quality holds (nDCG@10 within 0.01) and peak RSS doesn't grow:
1. **Image model on Core ML / DirectML:** MLProgram, static input shape, compiled cache, explicit compute
   units (GPU+ANE), fp16 where accuracy holds. Turn acceleration on by default once memory is proven
   (≤ current CPU peak).
2. **Text model int8** (dynamic quantization) on CPU.
3. **Order:** newest photos first and visible folders first, so search is useful early. The sidebar footer
   says "Search covers 3,200 of 12,400 photos" instead of a bare percent, with an honest ETA after a minute.
4. **Skip work:** dedupe by content hash before models (exists); skip OCR on images with no text regions (a
   fast text-detector probe) if it measures faster overall.
5. **A Compact pack that fits 8 GB:** verify peak RSS ≤ 2.5 GB; Settings shows what each pack needs.

### D. Accuracy on everyday photos

**D1. Eval set 2.**
- **Photos:** 2,000 photos from COCO val2017 (CC BY 4.0). Object labels give objective relevance.
- **Queries:** 60, covering objects, scenes, activities, counts ("two dogs"), text-in-image, vague moods. Graded
  by COCO categories and captions, then spot-checked by hand.
- **Baseline:** stored beside the quote baseline. Every ranking change must hold both baselines.

**D2. Captions (Tier 2, optional download).**
- **Choosing the model:** measure Florence-2-base and SmolVLM-256M (ONNX, CPU and accelerator) for time and
  D1 gain. Ship the winner only if it adds ≥ +0.03 nDCG@10 on D1 and doesn't lower the quote set.
- **What gets captions:** photos only (not screenshots or text-heavy images), after the image stage. The
  caption feeds the text index (meaning) and FTS.
- **UI:** the caption shows in the info panel as "Opal sees: a dog running on a beach at sunset" in secondary
  text. Settings ▸ Models gets a "Descriptions" toggle with size and speed.

**D3. Pets.**
- **Media type:** a Pets entry in Media Types, from zero-shot image scores ("a photo of a dog/cat/pet",
  robust-z like Themes). Search "pets", "dogs" and "cats" use it as a filter chip.
- **Not this round:** individual pets.

**D4. Video content.**
- **Frames:** sample up to 8 frames per video (scene-spread) through the OS decoder (`video_frame`). Each frame
  gets image vectors with its timestamp, and OCR on 3 frames.
- **Search:** a video matches by its best frame. The result opens the viewer at that moment, and the tile
  shows the matched frame.

### E. Stacks

**E1. RAW+JPEG pairs.** The same stem in the same folder is one item (the Live Photo visibility rule).
- **Display:** the JPEG is shown, with a "RAW" pill. The viewer can switch to the RAW (R).
- **Edits and export:** marks apply to both. Export chooses which (default JPEG; "RAW originals" option).

**E2. Bursts and edited copies.**
- **Grouping:** shots ≤ 2 s apart from the same camera, image-vector cosine ≥ 0.92 (tuned on fixtures), form a
  stack. Takeout's `-edited` copies and Opal duplicates stay as they are.
- **Cover:** the pick, else the best (sharpness by Laplacian variance on the 512 px copy, faces with eyes
  found). The tile shows the cover with a stacked edge and count.
- **Opening:** clicking the count opens the stack inline (a row expands with a 260 ms FLIP); the viewer steps
  within it.
- **Choosing:** "Choose Best…" opens Compare on the stack.

### F. Reach

**F1. Cloud folders.**
- **Suggestions:** Add Folder lists the iCloud Drive, OneDrive, Google Drive and Dropbox folders found on the
  machine.
- **Placeholders:** never hydrated. On the Mac, skip dataless files (`SF_DATALESS`). On Windows, skip
  `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` / `OFFLINE`. They're counted and shown as "312 photos are only in
  OneDrive", with a link to the provider's "Always keep on this device".
- **Thumbnails:** a provider thumbnail is used where the OS offers one without a download (Windows shell,
  QuickLook).

**F2. Phone import over USB.** Import shows connected iPhones and Android phones.
- **Mac:** ImageCaptureCore.
- **Windows:** WPD/MTP through the Windows Photos device APIs.
- **Same flow:** dates, skip already-copied, Live Photos.

**F3. Linux (last; experimental).** Builds in CI (AppImage, deb).
- **OCR:** a bundled ONNX OCR (PaddleOCR det+rec) stands in for Vision and Windows OCR, eval-gated against
  them.
- **Formats:** HEIC through `libheif`, RAW through `libraw`, if present; otherwise the "needs" message as on
  Windows.
- **Look:** follows GTK light and dark.

### G. Ship-ready

**G1. Updater (GitHub builds only).**
- **How:** `tauri-plugin-updater` with signed updates from GitHub Releases. It checks at launch and every
  24 h, then downloads quietly.
- **UI:** a small "Update ready · Restart" item at the foot of the sidebar, never a modal. It's off in store
  builds.
- **Release notes:** taken from CHANGELOG.

**G2. Accessibility pass.**
- **Grid:** `role="grid"` with `aria-rowcount` / `aria-rowindex` / `aria-colindex` for the whole library,
  roving tabindex, and arrow keys moving by visual row and column.
  - Each tile's label: "Photo, November 18 2024, 4 stars, Favorite, Paris".
  - Selection is announced through a polite live region ("3 selected"), and so are search result counts.
- **Navigation:** every sheet traps focus and returns it. Every icon button has a name. Focus rings are visible
  in both looks. Reduced transparency is honored.
- **Checks:** contrast checked with tokens. The bar is manual VoiceOver and Narrator runs through a written
  script (add folder, search, open, rate, tag, export).

**G3. Diagnostics.**
- **Help menu:** Help ▸ Save Diagnostic Report… writes a zip with redacted logs (home paths already redacted),
  versions, settings, model pack, library counts and the last panic, if any.
- **Crashes:** a panic hook writes `last-crash.txt`. On the next launch, one line in the sidebar foot says
  "Opal quit unexpectedly · Save Report". Nothing is sent anywhere.

## Quality bar for every phase

- DESIGN.md section first: ASCII sketch, states (empty, loading, error, many), keyboard, motion with curves and
  durations, reduced motion, Mac and Windows looks.
- Tests: Rust integration tests for engine logic; vitest for UI logic. A mock for every new command.
- Screenshots in light and dark, Mac and Windows looks (chrome-headless-shell), compared against the sketch.
- Accuracy: both eval baselines held or improved on any search change.
- Changelog entry in people's words.

## Left to the builder

- Exact thresholds (burst cosine, pets z), tuned on fixtures and recorded in DESIGN.md.
- Whether to use `tauri-plugin-sharekit` or our own share code, after reading its source.
- Map detail levels and cluster radius, tuned by eye.
- Which caption model, decided by measurement only.
