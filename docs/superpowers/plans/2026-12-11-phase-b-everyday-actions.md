# Phase B: everyday actions, done better. Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the actions people reach for every day in Apple Photos and Google Photos exist in Opal and feel
better there:
- Undo and Redo.
- Export, Share and Print.
- Slideshow and Compare.
- A map you can explore.
- Bringing photos in from Google Takeout and Apple Photos.

**Architecture:** frontend-led. Most features are React components over existing commands. The engine gains:
- An export job (`opal_core::jobs::export`), reusing the edited-copy renderer and writing a small EXIF block
  of its own.
- Inverse commands where an action has none yet (theme, person).
- Takeout matching in the scan.
- A PhotoKit importer (Mac only).
- Native share pickers, in the app shell.

**Tech Stack:** Rust (opal-core, image, kamadak-exif to read back), Tauri 2 (`window.print()`, objc2-app-kit
`NSSharingServicePicker`, the `windows` crate's `DataTransferManager`), React 19 + TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-12-11-opal-next-design.md` (Phase B, Quality bar).

## Global Constraints

- Every feature gets a DESIGN.md section before its UI is built: an ASCII sketch, its states (empty, loading,
  error, many), keyboard, motion (curves and durations), reduced motion, and the Mac and Windows looks.
- Every new command gets a stand-in in `frontend/src/dev/mock.ts`.
- Every new icon goes in three places: `lib/symbols.ts`, `components/iconsWin.ts` and `components/Icon.tsx`.
- Copy: sentence case, plain verbs, no em dashes, no middle-dot meta strings in new copy. The spec's
  "Rated 12 photos · Undo" becomes a toast with an Undo button.
- Platform differences go through `isMac`. Shortcut text goes through `keyLabel`.
- Screenshots of each UI, light and dark, Mac and Windows looks, using chrome-headless-shell only.
- Original files are never written. Export writes only new files and never overwrites (" (2)").
- One model-heavy job at a time: export decodes photos one by one and does not run alongside indexing's model
  stage.

## Review Focus

1. **Undo after the view changed:**
   - Rating 12 photos, opening another album, then pressing ⌘Z restores each photo's own previous rating
     (they differed). It does not set one value for all.
   - Two quick ⌘Z presses run one after the other, never at the same time.
   - Test: `undo.test.ts`, plus a check in App's logic test.
2. **Export names and formats:**
   - Two photos called `IMG_1.HEIC` in different folders exported as JPEG give `IMG_1.jpg` and `IMG_1 (2).jpg`.
   - A file already in the destination is never replaced.
   - Test: `tests/export.rs`.
3. **Export location:**
   - With "Include location" off, a re-encoded JPEG has no GPS.
   - With it on, it has the photo's latitude and longitude, readable by kamadak-exif.
   - Test: `tests/export.rs`.
4. **Takeout sidecar names:** every variant is matched:
   - `a.jpg.json`
   - `a.jpg.supplemental-metadata.json`
   - `a.jpg.suppl.json`
   - `image(1).jpg` ↔ `image.jpg(1).json`
   - `a-edited.jpg` uses `a.jpg.json`
   - `geoData` 0,0 is ignored.
   - Test: `tests/takeout.rs`.
5. **Not This Person, then undo:** the same faces return to the person and nothing else moves. Merging two
   people by naming and then undoing gives two people again with their own faces. Test: `tests/people.rs`.

---

### Task 1 (B1): Undo and Redo

**Files:**
- Create: `frontend/src/lib/undo.ts`, `frontend/src/lib/undo.test.ts`
- Modify:
  - `frontend/src/App.tsx`: each action records its inverse.
  - `frontend/src/components/Viewer.tsx`: tags, crop, adjust, note.
  - `frontend/src/components/Note.tsx`: one entry per editing session.
  - `src-tauri/src/menu.rs`: custom `undo` and `redo` items.
  - `src-tauri/src/commands.rs`: `set_edit_labels`, and the inverses listed below.
  - `crates/opal-core/src/store/*` (inverses), `frontend/src/api.ts`, `frontend/src/dev/mock.ts`,
    `frontend/src/lib/shortcuts.ts`.
- Test: `undo.test.ts`, `crates/opal-core/tests/people.rs`, `crates/opal-core/tests/themes.rs`

**Interfaces:**
- Produces: `createUndo(limit = 100)` returns `{ push(e: UndoEntry), undo(): Promise<string|null>,
  redo(): Promise<string|null>, clear(), peek(): { undo?: string; redo?: string }, subscribe(fn) }`, where
  `UndoEntry = { label: string; undo(): Promise<void>; redo(): Promise<void> }`.
  - `undo` and `redo` resolve to the label they acted on, or `null` when there's nothing to do.
  - Calls run one at a time; a call made while one is running waits.
  - An entry whose undo throws is dropped, and the error is rethrown so the caller can show it.
- Produces (Rust and commands):
  - `restore_to_theme(title, ids)`
  - `unhide_theme(title)`
  - `remove_from_person(person, ids) -> Vec<FaceId>` (it returns the faces it took off)
  - `assign_faces(person, faces)`
  - `name_person` returns `{ mergedInto: Option<PersonId>, faces: Vec<FaceId> }`
  - `split_faces(faces, name: Option<String>) -> PersonId`, which undoes a merge
- Labels, which are the menu's "Undo X":
  - Rating, Flag, Favorite, Tag, Remove Tag, Add to Album, Remove from Album, Rotate, Crop, Adjust, Note,
    Remove from Theme, Not This Person, Name, Hide Theme, Hide Person.

- [ ] Write `undo.test.ts`:
  - pushing past 100 drops the oldest
  - a push clears redo
  - undo then redo round-trips the labels
  - two undos called together run in order (the second awaits the first)
  - an undo that throws is dropped and rethrows
  - `peek` reflects the stack
- [ ] Run `npx vitest run src/lib/undo.test.ts`. Expected: FAIL (module missing).
- [ ] Implement `undo.ts`. Run it again. Expected: PASS.
- [ ] Write the Rust tests:
  - `not_this_person_then_back` (people.rs): `remove_from_person` then `assign_faces` restores the person's
    face set exactly.
  - `merge_by_name_then_split` (people.rs): naming B like A merges; `split_faces(faces, Some(old))` brings B
    back with only its faces.
  - `theme_removal_restored` (themes.rs).
  - `unhide_one_theme` (themes.rs).
  - Run them. Expected: FAIL (functions missing). Implement them; expected: PASS.
- [ ] App wiring:
  - Each action captures the previous values from the cards it changes, grouped by value, so a mixed
    selection restores each photo's own value.
  - It pushes an entry whose undo and redo re-run the same function without recording.
  - ⌘Z and ⇧⌘Z (Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z on Windows) act on the stack, except in an input or textarea,
    where `document.execCommand('undo' | 'redo')` keeps text editing native.
  - The Mac menu items' text follows `peek()` through `set_edit_labels` ("Undo Rating", or "Undo" greyed out
    when empty).
  - A bulk action (2 or more items) shows a toast with an Undo button for 5 s.
  - The stack clears when a folder is removed, a photo is trashed or the library is restored.
  - Viewer edits (crop, adjust, tags, note) push entries too.
- [ ] DESIGN.md "Undo" section. Screenshots of the toast with Undo, Mac and Windows, light and dark.
- [ ] Checks: `npx tsc -b && npx eslint src && npx vitest run`, `cargo test --workspace`, clippy. Commit
  `feat(undo): undo and redo for every everyday action`.

### Task 2 (B2): Export

**Files:**
- Create:
  - `crates/opal-core/src/jobs/export.rs`
  - `crates/opal-core/src/library/exif_write.rs` (a minimal EXIF APP1 for JPEG: DateTimeOriginal,
    Orientation 1, GPS latitude, longitude and altitude)
  - `frontend/src/components/ExportSheet.tsx`, `crates/opal-core/tests/export.rs`
- Modify: `crates/opal-core/src/jobs/mod.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `api.ts`,
  `mock.ts`, `App.tsx` (⇧⌘E, the selection bar, the palette), `Viewer.tsx` (the ⋯ menu), `menu.rs`
  (File ▸ Export…).

**Interfaces:**
- `ExportOptions { format: Original | Jpeg { quality: u8 } | Png | Heic, long_edge: Option<u32>,
  edits: bool, location: bool, metadata: bool, naming: Original | DateTime | Title(String),
  live_video: bool }`
- `export(store, ids: &[ImageId], opts, dest: &Path, cancel, progress: impl Fn(done, total)) ->
  Result<ExportReport { written: Vec<PathBuf>, failed: Vec<(ImageId, String)>, stopped: bool }>`
- Command `export_photos(ids, options, dest)`, which emits `export-progress`.
- Command `pick_export_folder()`, which remembers the last folder (setting `export_dir`).

- [ ] Tests (`tests/export.rs`):
  - `names_never_collide`
  - `existing_file_is_kept`
  - `jpeg_size_and_quality`: the long edge is respected and never upscaled
  - `edits_are_applied`: a crop changes the aspect
  - `location_on_and_off`
  - `metadata_embeds_xmp`: rating, tags and note read back with `xmp::parse` from the JPEG's XMP
  - `original_is_byte_identical`
  - `live_photo_still_and_optionally_video`
  - `date_time_naming`
  - Run them. Expected: FAIL. Implement them. Expected: PASS.
- [ ] Renderer: decode with `decode::open_max` at the requested edge (×8 cap like `ensure_edited`), then
  `turned` → `cropped` → resize Lanczos3 → `adjust::apply`. Write atomically (`.opal-part` then rename).
- [ ] Format choices:
  - HEIC only on the Mac (ImageIO via `objc2-image-io`). Elsewhere the choice isn't offered.
  - Videos are always copied as originals, and the sheet says so when the selection has any.
  - With Format = Original, the edits, location and metadata switches give way to one line: "Files are copied
    exactly as they are."
- [ ] The sheet:
  - Built on the existing `Sheet`.
  - The estimated total size updates live: originals use their byte size; JPEG uses pixels × bytes per pixel
    for the quality, fitted on fixtures and noted in DESIGN.md.
  - The destination row ("Choose…") is remembered.
  - Primary button: "Export 24 Photos".
  - It runs as a job with progress in the sidebar status, like Import, with Stop.
  - Afterwards a toast says "Exported 24 photos", with a Show button.
- [ ] DESIGN.md "Export" section. Screenshots. Checks. Commit `feat(export): export photos with or without
  edits, sized and named`.

### Task 3 (B3): Share

**Files:**
- Create: `src-tauri/src/share.rs` (Mac `NSSharingServicePicker`; Windows `DataTransferManager` through
  `IDataTransferManagerInterop::ShowShareUIForWindow`)
- Modify: `src-tauri/Cargo.toml` features, `commands.rs`, `lib.rs`, `api.ts`, `mock.ts`, App (selection bar),
  Viewer (toolbar), and icons (the share icon in three places).

**Interfaces:**
- Command `share(ids, originals: bool, anchor: {x, y, w, h})`. It stages files with `export`
  (Large 2048, edits, location) in `cache/share/<timestamp>/`, then opens the picker anchored to the button's
  rectangle.
- `share::sweep(cache)` at launch removes staged folders older than a day.

- [ ] `share::sweep` unit test: old folders go, today's stay. RED, then GREEN.
- [ ] Holding ⌥ (Mac) or Shift (Windows) on the button shares originals. The button's tooltip says so.
- [ ] Windows is verified in CI (build) plus the WebView2 preview. Mac is verified by running the app.
- [ ] DESIGN.md "Share". Screenshots of the button in place. Checks. Commit `feat(share): share photos from the
  selection bar and the viewer`.

### Task 4 (B4): Slideshow

**Files:**
- Create: `frontend/src/components/Slideshow.tsx`, `frontend/src/lib/slideshow.ts` (+ test),
  `frontend/src/styles/slideshow.css`
- Modify: App (palette, Space on an album or selection), Viewer ⋯ ("Play Slideshow").

**Interfaces:** `nextIndex(i, n, shuffleOrder)` and `shuffle(n, seed)` in `lib/slideshow.ts`.

- [ ] Tests:
  - a shuffle is a permutation and is stable for a seed
  - the order wraps at the end
  - a video's duration overrides the photo interval
- [ ] Look:
  - Full screen, black background.
  - A 900 ms crossfade with a 1.04 scale over each photo's time. Reduced motion gives a plain cut.
  - Controls show on mouse move and hide after 2 s: ◀ ▮▮ ▶, speed 3/4/6 s, Shuffle, ✕.
- [ ] Keys: Space pauses; ←/→ step; Esc ends on the current photo, in the viewer. The next image is preloaded.
- [ ] DESIGN.md "Slideshow". Screenshots. Checks. Commit `feat(slideshow): slideshow from any album, search or
  selection`.

### Task 5 (B5): Compare

**Files:**
- Create: `frontend/src/components/Compare.tsx`, `frontend/src/lib/compare.ts` (+ test),
  `frontend/src/styles/compare.css`
- Modify: App (selection bar "Compare" when 2–4 are selected, ⌥C), shortcuts.

**Interfaces:** `linkedZoom(state, pane, point)`, `panes(n)` (layout: 2 side by side, 3 in a row, 4 in a 2×2).

- [ ] Tests:
  - zooming at a point keeps that point under the cursor in every pane
  - removing a pane narrows the set; one left opens the viewer
- [ ] Each pane shows its stars and flag. 1–5, P and X act on the pane under the pointer or the focused one;
  Tab moves focus.
- [ ] DESIGN.md "Compare". Screenshots. Checks. Commit `feat(compare): compare 2 to 4 photos side by side`.

### Task 6 (B6): Print

**Files:**
- Create: `frontend/src/components/PrintSheet.tsx`, `frontend/src/styles/print.css` (with `@media print`)
- Modify: App (⌘P), Viewer, menu.rs (File ▸ Print…).

- [ ] A preview sheet with three layouts:
  - one per page
  - two per page
  - a contact sheet of 20
  It also has a "Show titles and dates" checkbox, and a Print button that calls `window.print()`.
- [ ] Printing:
  - Only the print container prints (`@media print` hides the app).
  - Images use the display copies at 2048, so print is sharp but light.
  - Printing waits for every image to load.
- [ ] `lib/print.ts` `pages(items, layout)` gets a vitest test: 20 per contact page, odd counts, an empty
  selection.
- [ ] DESIGN.md "Print". Screenshots of the preview and of the print rendering (puppeteer
  `emulateMediaType('print')`). Checks. Commit `feat(print): print photos, one or two per page or as a
  contact sheet`.

### Task 7 (B7): Interactive map

**Files:**
- Modify: `frontend/src/components/Places.tsx`, `frontend/src/lib/places.ts` (+ test), `frontend/src/lib/land.ts`
- Create: `frontend/src/lib/cluster.ts` (+ test), `frontend/public/map/admin1.json` (Natural Earth 1:50m
  admin-1 lines, simplified; public domain)

**Interfaces:** `cluster(points, zoom, radiusPx) -> Cluster[]` (a grid then merge; stable ids so transitions
can tween), and `view` transform helpers (`zoomAt`, `clampPan`).

- [ ] Tests:
  - clustering is deterministic
  - a cluster's count equals the sum of its points
  - zooming in splits a cluster into its children (its ids are a subset)
  - pan is clamped to the world
- [ ] Map:
  - Zoom 1–12× by wheel, pinch, ± buttons and double-click.
  - Clusters are round thumbnails with counts. A click zooms to the cluster, or opens the city's photos when
    it's a single place.
  - Motion: a 300 ms `--ease` zoom and a 200 ms position tween. Reduced motion jumps.
  - The list stays below.
- [ ] DESIGN.md "Places" updated. Screenshots at several zooms. Checks. Commit `feat(places): a map you can zoom
  and pan, with photo clusters`.

### Task 8 (B8): Bring photos in from other apps

**Files:**
- Create: `crates/opal-core/src/library/takeout.rs`, `crates/opal-core/tests/takeout.rs`, fixtures under
  `tests/fixtures/takeout/`, `src-tauri/src/photokit.rs` (Mac)
- Modify: `meta.rs` (Takeout values where EXIF has none), `scan.rs`, `commands.rs`, App (the prompt to make
  albums), menu.rs (File ▸ Import ▸ From Photos Library…), Info.plist and entitlements (Photos usage).

**Interfaces:**
- `takeout::sidecar(photo: &Path) -> Option<PathBuf>`
- `takeout::read(json) -> TakeoutMeta { taken_at, geo, favorited, description }`
- `takeout::albums(root) -> Vec<(title, Vec<PathBuf>)>`

- [ ] Tests:
  - every name variant from Review Focus 4
  - `geoData` 0,0 is ignored
  - values apply only where Opal has nothing
  - album folders are found by `metadata.json`
- [ ] The scan applies Takeout values only when the file has none, and only once (through META_VERSION).
  After a scan that finds Takeout albums, App asks once: "Make 14 albums from your Google Photos albums?"
- [ ] PhotoKit (Mac):
  - Asks for Photos access.
  - Copies originals into the chosen library folder like Import, downloading from iCloud with progress.
  - Carries favorites, albums, dates, places and Live Photo pairs.
  - The sheet states that keywords and people names don't come through.
- [ ] DESIGN.md "Import from other apps". Screenshots. Checks. Commit `feat(import): Google Takeout and Apple
  Photos`.
