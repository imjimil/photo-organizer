# Phase A: your work is safe and portable. Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every rating, flag, tag, note, person name and edit survives a broken database and can leave Opal.
- **Notes:** one note per photo, searchable.
- **Backups:** automatic library backups with restore.
- **Sidecars:** opt-in XMP sidecars that Lightroom, darktable and digiKam read.

**Architecture:**
- **Dirty set:** SQLite triggers record which content changed in a `xmp_dirty` table, so every current and
  future mutation is caught without touching each command.
- **Writer:** a background writer in the app drains it (debounced 2 s) through `opal_core::library::xmp`. That
  module renders Opal's properties and splices them into an existing packet, keeping everything else.
- **Backups:** `VACUUM INTO` copies of `opal.db` with integrity checks and a 7-daily / 4-weekly rotation.
- **Notes:** a new table, an FTS table searched alongside OCR text, and an info-panel field.

**Tech Stack:** Rust (rusqlite, opal-core), Tauri 2 commands, React 19 + TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-12-11-opal-next-design.md` (Phase A).

## Global Constraints

- Never write into original files. Sidecars only, and only when "Save ratings, tags and people to sidecar
  files" is on (setting key `xmp_sidecars`, default off).
- Sidecar file choice:
  1. An existing `IMG.xmp`.
  2. Else an existing `IMG.EXT.xmp`.
  3. Else RAW (`decode::RAW_EXTENSIONS`) gets `IMG.xmp`.
  4. Else `IMG.EXT.xmp` (the extension's case kept).
- Writes are atomic: write `<sidecar>.opal-part`, then rename over the sidecar.
- Backups: `VACUUM INTO`, kept 7 daily + 4 weekly. Thumbnails and vectors are not backed up separately (they
  live in the db; the copy carries them: accepted, see Task 4 note).
- Migrations are append-only: new `migrate_17.sql`, appended to `MIGRATIONS`.
- A new command gets a stand-in in `frontend/src/dev/mock.ts`.
- UI copy: sentence case, plain verbs, no em dashes. Mac says "Finder", Windows says "Explorer".
- Long lines are house style; no rustfmt.

## Review Focus

1. **A sidecar written by Lightroom with properties Opal doesn't know** (`crs:*`, `photoshop:*`, the
   `lr:hierarchicalSubject` list): after Opal writes, every one is still there, unchanged. Test in Task 2.
2. **Tags with `&`, `<`, quotes and non-ASCII** ("Mom & Dad", "Café", "日本"): they round-trip exactly through
   write → read on scan. Test in Task 2.
3. **The same content in two folders** (copies): both files get a sidecar. A read-only folder records one
   failure and doesn't stop the others. Test in Task 3.
4. **Restoring a backup while indexing runs:** the job is cancelled first, the restored file replaces the live
   one only after `integrity_check` passes, and the old db is kept as `opal-before-restore.db`. Test in Task 4.
5. **Watcher loop:** writing `IMG.xmp` beside a photo must not trigger a rescan (`.xmp` isn't relevant to
   `watch::relevant`). Test in Task 3.

---

### Task 1: Notes (store, search, migration)

**Files:**
- Create: `crates/opal-core/src/store/migrate_17.sql`
- Modify: `crates/opal-core/src/store/mod.rs` (MIGRATIONS), `crates/opal-core/src/store/collections.rs`,
  `crates/opal-core/src/store/fts.rs`
- Test: `crates/opal-core/tests/collections.rs`, `crates/opal-core/tests/search.rs`

**Interfaces:**
- Produces:
  - `Store::set_note(&self, h: &ContentHash, note: &str) -> Result<()>`: an empty or whitespace-only note
    deletes it.
  - `Store::note(&self, h: &ContentHash) -> Result<Option<String>>`.
  - `Store::fts` also matches notes.
  - The tables `notes(content_hash TEXT PRIMARY KEY, note TEXT NOT NULL, updated_at INTEGER NOT NULL)`,
    `fts_notes USING fts5(content_hash UNINDEXED, text, tokenize='trigram')` and
    `xmp_dirty(content_hash TEXT PRIMARY KEY)`, plus triggers (below).

`migrate_17.sql` also creates the XMP dirty set and its triggers, so all schema for Phase A lands in one
migration:
- **marks:** `AFTER INSERT` / `AFTER UPDATE` → `INSERT OR IGNORE INTO xmp_dirty VALUES (NEW.content_hash)`.
- **tags and favorites:** the same on `AFTER INSERT` / `AFTER DELETE` (OLD for delete).
- **notes:** the same on insert, update and delete.
- **faces:** `AFTER UPDATE OF person`.
- **people:** `AFTER UPDATE OF name` → insert every `content_hash` from `faces WHERE person = NEW.id`.
- **people delete:** `AFTER DELETE` → the same with `OLD.id`.

- [ ] **Step 1: Write failing tests**
  - In `tests/collections.rs`, `notes_round_trip`: `set_note(h, "  Grandma's 80th  ")` → `note(h) ==
    Some("Grandma's 80th")` (trimmed). `set_note(h, "  ")` → `None`.
  - In `tests/search.rs`, `notes_are_searchable`: an image with OCR "sunset" and note "grandma birthday".
    `store.fts(&FtsQuery{ words: vec!["grandma".into()], ..Default::default() }, 10)` returns its hash once,
    and a query matching both OCR and note still returns it once.
  - In `tests/store.rs`, `changes_mark_xmp_dirty`: `set_rating`, `add_tags`, `set_note` and
    `name_person` each leave the affected hashes in `store.take_xmp_dirty(100)` (Task 3 defines it; for now
    query `xmp_dirty` directly through a `#[cfg(test)]`-free helper `Store::xmp_dirty_count() -> Result<usize>`).
- [ ] **Step 2:** `cargo test -p opal-core --test collections --test search --test store`. Expect compile
  failures on the missing methods.
- [ ] **Step 3: Implement**
  - `set_note` upserts `notes` and replaces the content's `fts_notes` row (delete, then insert the squashed
    text) in one transaction.
  - `Store::fts` runs its existing query on `fts_text` and the same `MATCH` / `LIKE` on `fts_notes`, then merges
    by hash keeping the higher score, sorted best first, truncated to `k`.
- [ ] **Step 4:** Rerun the step 2 command. Expect PASS. Also run `cargo test -p opal-core` (no regressions;
  migrations apply on an old db through `tests/store.rs`).
- [ ] **Step 5: Commit** `feat(notes): a note per photo, found by search`.

### Task 2: XMP render and splice (`library::xmp`)

**Files:**
- Create: `crates/opal-core/src/library/xmp.rs`; fixtures `crates/opal-core/tests/fixtures/xmp/lightroom.xmp`,
  `darktable.CR2.xmp`, `digikam.JPG.xmp`. These are real-world-shaped packets with foreign namespaces:
  `crs:`, `darktable:history`, `digiKam:TagsList`, `lr:hierarchicalSubject`, `photoshop:DateCreated`.
- Modify: `crates/opal-core/src/library/mod.rs` (`pub mod xmp`), `crates/opal-core/src/library/meta.rs`
  (read `opal:` values and `dc:description` through `xmp::parse`)
- Test: `crates/opal-core/tests/xmp.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct Region { pub name: String, pub rect: [f32; 4] } // x y w h, fractions of the file's upright picture
  #[derive(Default, Clone, PartialEq, Debug)]
  pub struct Props {
      pub rating: Option<i8>,          // 0..=5, -1 = reject (written for flag Reject regardless of stars)
      pub tags: Vec<String>,           // dc:subject
      pub note: Option<String>,        // dc:description (x-default)
      pub regions: Vec<Region>,        // mwg-rs:Regions, type Face
      pub opal: OpalProps,             // opal: namespace, http://ns.opal.photos/1.0/
  }
  #[derive(Default, Clone, PartialEq, Debug)]
  pub struct OpalProps { pub favorite: bool, pub flag: i8, pub turns: u8, pub crop: Option<[f32; 4]>, pub adjust: Option<[f32; 4]> }
  pub fn sidecar_for(photo: &Path) -> PathBuf;                 // naming rule from Global Constraints
  pub fn render(existing: Option<&str>, p: &Props) -> String;  // a new packet, or `existing` with Opal's properties replaced
  pub fn parse(xmp: &str) -> Props;                            // what `render` writes, and what other apps write for these fields
  ```
- `meta::Meta` gains `xmp_note: Option<String>` and `xmp_opal: Option<OpalProps>`. The existing
  `xmp_rating` / `xmp_keywords` come from `xmp::parse`, and `rating_in` / `keywords_in` are deleted.

**Splicing rule (the algorithm the tests don't fully pin):**
- Find the first `<rdf:Description` element.
- Remove Opal-owned properties wherever they appear inside `rdf:RDF`, in both attribute form (`xmp:Rating="3"`)
  and element form (`<dc:subject>…</dc:subject>`): `xmp:Rating`, `dc:subject`, `dc:description`,
  `mwg-rs:Regions`, `opal:*`.
- Insert the freshly rendered elements just before that Description's closing tag. If it's self-closing,
  rewrite it to open/close.
- Add the missing `xmlns:` declarations (`xmp`, `dc`, `mwg-rs`, `stArea`, `stDim`, `opal`) to that element.
- Everything outside the removed spans is copied byte for byte.
- Text is escaped as `&amp; &lt; &gt; &quot;`. Parsing decodes those plus `&apos;` and numeric references.
- Write `xmp:Rating` only when `rating` is Some; write tags only when non-empty, and likewise the note and
  regions. An empty Props on an existing file removes only Opal's properties.

**Regions:** MWG `stArea` is centre-based (`stArea:x`, `stArea:y` = centre; `w`, `h`; `stArea:unit="normalized"`),
with `mwg-rs:AppliedToDimensions` set to the file's upright pixel size. Convert from Opal's top-left rect.
Verify the orientation convention against an `exiftool -struct -XMP-mwg-rs:all` dump of a digiKam-tagged,
EXIF-rotated photo before merging; record the finding in DESIGN.md.

- [ ] **Step 1: Write failing tests** in `tests/xmp.rs`:
  - `new_packet_round_trips`: `parse(&render(None, &p)) == p` for
    `p = Props{ rating: Some(4), tags: ["Mom & Dad","Café","日本","a<b"], note: Some("line one\nline \"two\""),
    regions: [Region{ name: "Maya", rect: [0.1,0.2,0.3,0.4] }], opal: OpalProps{ favorite: true, flag: 1,
    turns: 3, crop: Some([0.1,0.1,0.8,0.8]), adjust: Some([0.2,-0.1,0.0,0.5]) } }`. Floats compare within 1e-4.
  - `keeps_foreign_properties`: for each fixture, `render(Some(fixture), &p)` still contains every line of the
    fixture outside Opal's properties. Assert specific substrings (`crs:Exposure2012="+0.35"`,
    `<lr:hierarchicalSubject>`, `darktable:history`). `parse` of the result equals `p`.
  - `replaces_not_duplicates`: rendering twice over the same text yields exactly one `xmp:Rating` and one
    `<dc:subject>`.
  - `reads_lightroom_reject`: a fixture with `xmp:Rating="-1"` parses to `rating == Some(-1)`.
  - `sidecar_naming`: in a temp dir, `a.CR2` with nothing beside it → `a.xmp`; `a.JPG` → `a.JPG.xmp`;
    `b.JPG` with an existing `b.xmp` → `b.xmp`; `c.NEF` with an existing `c.NEF.xmp` → `c.NEF.xmp`.
  - In `tests/meta.rs`, `meta_reads_sidecar_note_and_opal`: a JPEG fixture with a sidecar from `render` has
    `Meta.xmp_note` and `Meta.xmp_opal` set.
- [ ] **Step 2:** `cargo test -p opal-core --test xmp --test meta`. Expect compile failures.
- [ ] **Step 3: Implement** `xmp.rs` as specified. No XML crate (hand-written, like `meta.rs`).
- [ ] **Step 4:** Rerun. Expect PASS. Also run `cargo test -p opal-core --test meta --test scan` (the existing
  rating and keyword import still passes).
- [ ] **Step 5: Commit** `feat(xmp): write Opal's ratings, tags, notes and people into XMP, keeping the rest`.

### Task 3: Sidecar writer job and restore on scan

**Files:**
- Modify:
  - `crates/opal-core/src/store/collections.rs` (or a new `store/xmp.rs`)
  - `crates/opal-core/src/store/mod.rs` (`set_meta` restores `opal:` values and the note)
  - `crates/opal-core/src/library/watch.rs` (only if `.xmp` counts as relevant today)
  - `src-tauri/src/engine.rs`, `src-tauri/src/commands.rs`
- Create: `crates/opal-core/src/jobs/sidecars.rs`
- Test: `crates/opal-core/tests/sidecars.rs`, `crates/opal-core/tests/watch.rs`

**Interfaces:**
- Consumes: `xmp::{Props, OpalProps, Region, sidecar_for, render, parse}` (Task 2), `xmp_dirty` (Task 1).
- Produces:
  - `Store::take_xmp_dirty(&self, limit: usize) -> Result<Vec<ContentHash>>`: removes and returns.
  - `Store::mark_all_xmp_dirty(&self) -> Result<usize>`: every visible content; used by "write for the whole
    library".
  - `Store::xmp_props(&self, h: &ContentHash) -> Result<xmp::Props>`: assembles marks, favorites, tags, note,
    and named non-hidden faces mapped back to the upright original through the inverse of crop then turns.
  - `jobs::sidecars::write_dirty(store: &Store, roots: &dyn Fn(&SourceId) -> Option<PathBuf>, cancel: &CancelToken) -> Result<SidecarReport>`
    with `pub struct SidecarReport { pub written: usize, pub failed: Vec<(String, String)> }` (path, reason).
    It writes one sidecar per visible file of each content. A failure is recorded with
    `mark_failed(Stage::Sidecar, …)` only if a Stage fits; otherwise it goes in the report, which the app
    logs and shows in Need attention via the existing failures list. Decide by reading `Stage` and choose
    the smaller change.
  - App setting key `xmpSidecars` (store key `xmp_sidecars`, "1"/"0") in `SettingsDto` as `xmp_sidecars: bool`.
  - Command `write_all_sidecars() -> Res<usize>` (queues the whole library and returns the count).
- Restore on scan:
  - `set_meta` applies `xmp_opal` (favorite, flag, turns, crop, adjust) only for content with no `marks` row
    and not a favorite.
  - It applies `xmp_note` only when the content has no note, the same rule as ratings today.

**Inverse face mapping** (the one piece of math tests must pin): a face rect `r` in the edited picture →
turned picture: `x = c.x + r.x*c.w`, `y = c.y + r.y*c.h`, `w = r.w*c.w`, `h = r.h*c.h` (crop `c`, else
identity). Then undo `turns` quarter-turns clockwise. One quarter back maps `(x,y,w,h)` → `(y, 1-x-w, h, w)`.
Verify the direction against `turn` in `collections.rs` / `library::thumbs` and write the test from it, not
from this line.

- [ ] **Step 1: Write failing tests** in `tests/sidecars.rs`:
  - `writes_for_every_copy`: one content in two sources, rating 4, tag "beach". After `write_dirty`, both
    sidecars exist and `xmp::parse` gives rating 4 and tags `["beach"]`. `take_xmp_dirty` is empty afterwards.
  - `read_only_folder_reports_and_continues`: chmod one source dir 0o555 (unix only, `#[cfg(unix)]`). The
    report has 1 failure and the other copy is written.
  - `reject_writes_minus_one`: `set_flag(Reject)` with 3 stars writes `xmp:Rating="-1"` and
    `opal:Flag="-1"`.
  - `face_maps_back_through_crop_and_turn`: a face at `[0.5,0.5,0.25,0.25]` in a photo cropped
    `[0,0,0.5,0.5]` and turned once gives the expected rect (computed by hand from the verified direction).
  - `scan_restores_from_sidecar`: write sidecars, open a fresh store on the same folder and scan. Rating,
    flag, favorite, tags, note, crop and turns are back.
  - In `tests/watch.rs`, `xmp_writes_do_not_trigger`: writing `a.JPG.xmp` and `a.xmp` beside a watched photo
    fires no change within the debounce.
- [ ] **Step 2:** `cargo test -p opal-core --test sidecars --test watch`. Expect failures.
- [ ] **Step 3: Implement** the store methods and the job.
- [ ] **Step 4: Wire the app** in `engine.rs`: a sidecar thread that wakes every 2 s while `xmp_sidecars` is
  "1", calls `write_dirty`, and logs the report. It isn't a model-heavy job, so it doesn't take the indexing
  gate. While the setting is off, the dirty set still fills, so turning it on later and choosing "Write for
  all photos" covers everything. `set_setting("xmpSidecars", …)` stores it. `write_all_sidecars` calls
  `mark_all_xmp_dirty`.
- [ ] **Step 5:** Rerun step 2, then `cargo test --workspace`. Expect PASS.
- [ ] **Step 6: Commit** `feat(xmp): keep sidecar files up to date, and restore from them on scan`.

### Task 4: Library backups

**Files:**
- Create: `crates/opal-core/src/store/backup.rs`
- Modify: `crates/opal-core/src/store/mod.rs` (`mod backup`), `src-tauri/src/engine.rs`,
  `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (register), launch path for corrupt-db recovery
- Test: `crates/opal-core/tests/backup.rs`

**Interfaces:**
- Produces:
  ```rust
  pub struct BackupInfo { pub path: PathBuf, pub taken_at: i64, pub bytes: u64, pub items: usize, pub albums: usize }
  impl Store {
      pub fn backup_to(&self, dest: &Path) -> Result<()>;   // VACUUM INTO a .part file, integrity_check on the copy, rename
  }
  pub fn backup_due(dir: &Path, now: i64) -> bool;          // no backup with today's local date
  pub fn rotate(dir: &Path, now: i64) -> Result<Vec<PathBuf>>; // keep newest per day for 7 days, newest per ISO week for 4 weeks; returns removed
  pub fn list(dir: &Path) -> Result<Vec<BackupInfo>>;      // newest first; counts read by opening each read-only
  pub fn check(db: &Path) -> Result<()>;                    // PRAGMA integrity_check == "ok"
  ```
- Names: `backups/opal-YYYY-MM-DD.db` (local date). Back Up Now on a day that has one replaces it.
- Commands:
  - `backups() -> Res<Vec<BackupDto>>`.
  - `back_up_now() -> Res<BackupDto>`.
  - `restore_backup(path: String) -> Res<()>`:
    1. Cancel the jobs.
    2. Check the file.
    3. Close the store, copy the live db to `opal-before-restore.db`, and copy the backup over the live db
       (and remove `-wal` / `-shm`).
    4. `app.restart()`.
  - `reveal_backups() -> Res<()>`, through the existing reveal helper.
- At launch (in `lib.rs` before `Engine::open`):
  - If `check(opal.db)` fails, keep the bad file as `opal-damaged-<date>.db`, restore the newest good backup,
    and set a flag `restored_from` that the frontend reads once (shown as a toast).
  - Then, after open, run `backup_due` → `backup_to` + `rotate` on a background thread.

Size note: the copy includes vectors (~5 KB per photo per model, so ~100 MB for 10k photos). Accepted, so a
restore needs no re-indexing; `rotate` bounds it to 11 copies. Show the size in Settings so it's never a
surprise.

- [ ] **Step 1: Write failing tests** in `tests/backup.rs`:
  - `backup_is_a_working_copy`: a store with 3 images, an album and a rating → `backup_to` → `Store::open` on
    the copy sees the rating.
  - `rotate_keeps_7_daily_4_weekly`: files named for 60 consecutive days → after `rotate` at day 60, exactly
    7 dailies plus the newest of each of the 4 preceding ISO weeks remain (assert the exact name list).
  - `check_rejects_garbage`: a file of random bytes → `check` is Err.
  - `backup_due_once_a_day`: false right after a backup today, true with only yesterday's.
  - `restore_flow_keeps_previous` (store-level helper `backup::restore(backup: &Path, live: &Path) -> Result<()>`,
    used by the command): after restore, `live` has the backup's data and `opal-before-restore.db` has the
    old.
- [ ] **Step 2:** `cargo test -p opal-core --test backup`. Expect failures.
- [ ] **Step 3: Implement** `backup.rs` and the commands. Mocks: `backups` returns two entries, `backUpNow` adds
  one, and `restoreBackup` resolves.
- [ ] **Step 4:** Rerun, then `cargo test --workspace`. Expect PASS.
- [ ] **Step 5: Commit** `feat(backup): daily library backups with restore`.

### Task 5: UI (notes field, Library settings, restore sheet) and docs

**Files:**
- Modify:
  - `frontend/src/api.ts`, `frontend/src/dev/mock.ts`
  - `frontend/src/components/Viewer.tsx` (info panel), `frontend/src/components/SettingsSheet.tsx`
  - `frontend/src/styles/*.css` (only the classes needed)
  - `src-tauri/src/commands.rs` (`Detail.note`, `set_note` command), `src-tauri/src/lib.rs`
  - `DESIGN.md` (Notes, Sidecars, Backups sections), `CHANGELOG.md` (`## Unreleased` entry)
- Create: `frontend/src/lib/note.ts` + `note.test.ts` (save-timing logic)
- Test: `frontend/src/lib/note.test.ts`

**Interfaces:**
- Consumes: `Store::set_note` / `note`, `backups`, `back_up_now`, `restore_backup`, `reveal_backups`,
  `write_all_sidecars`, setting `xmpSidecars`.
- Produces:
  - `api.setNote(id: number, note: string): Promise<void>`, `Detail.note: string`.
  - `api.backups(): Promise<Backup[]>`, where
    `Backup = { path: string, takenAt: number, bytes: number, items: number, albums: number }`.
  - `api.backUpNow(): Promise<Backup>`, `api.restoreBackup(path: string): Promise<void>`,
    `api.revealBackups(): Promise<void>`, `api.writeAllSidecars(): Promise<number>`.
  - `Settings.xmpSidecars: boolean`.
- `lib/note.ts`: `createNoteSaver(save: (text: string) => Promise<void>, idleMs = 600)` returns
  `{ change(text), flush() }`. It saves after `idleMs` of quiet and on `flush` (blur or closing the viewer),
  never saves the same text twice, and never saves the text it was opened with.

**Design (write into DESIGN.md first, then build to it):**

```
Info panel                         Settings ▸ Library
┌───────────────────────────┐      ┌──────────────────────────────────────────────────────────┐
│ ★★★★☆   Pick  Reject       │      │ Sidecar files                                     [ ◯ ]  │
│ Add a note                │      │ Saves ratings, tags, notes and people next to each photo │
│ (grows as you type)       │      │ in an .xmp file (IMG_0001.xmp) that Lightroom, darktable │
│ ───────────────────────── │      │ and digiKam read. Your photos are never changed.         │
│ Text in photo …           │      │   Write for all 12,408 photos          [Write Files]     │
└───────────────────────────┘      │ ──────────────────────────────────────────────────────── │
                                   │ Backups                                                  │
                                   │ Last backup today at 9:14 · 11 kept · 412 MB             │
                                   │   [Back Up Now]  [Show in Finder]  [Restore…]            │
                                   └──────────────────────────────────────────────────────────┘
Restore sheet: a list of dates ("Today, 9:14 · 12,408 items · 23 albums"), one selected; the note "Opal restarts
with your library as it was then. Your current library is kept as a copy." Buttons: Cancel, Restore (default).
```

**Notes field:**
- **Look:** a borderless textarea in body type, placeholder in `--label-3`. On focus it shows a hairline
  `--sep` underline that animates in (120 ms `--ease`).
- **Size:** it grows with content (to 8 lines, then scrolls).
- **Keys:** ⌘↩ / Ctrl+↩ or Esc ends editing (Esc reverts unsaved text). Keyboard shortcuts in the viewer are
  ignored while it has focus.
- **Saved:** a tiny "Saved" in `--label-3` fades in for 900 ms after a save. With reduced motion it appears
  without the fade.

**Sidecars switch on:**
- **Flow:** shows "Write for all photos" with the visible count. Writing shows progress in the row
  ("Writing 1,240 of 12,408…"), then "Up to date".
- **Errors:** files that couldn't be written appear in Need attention with the reason ("The folder is
  read-only").

**Restore:**
- **Sheet:** the existing `Sheet` component.
- **After restart:** a toast says "Restored your library from Dec 9".
- **Damaged database:** after automatic recovery at launch, the toast says "Opal's library file was damaged.
  It was restored from your backup of Dec 10."

- [ ] **Step 1: Write the failing test** `note.test.ts`, with fake timers:
  - `change('a'); change('ab')` → no save before 600 ms, exactly one save with 'ab' at 600 ms.
  - `flush()` saves pending text immediately.
  - The same text twice saves once.
  - Opening with "x" and flushing without a change saves nothing.
- [ ] **Step 2:** `cd frontend && npx vitest run src/lib/note.test.ts`. Expect FAIL.
- [ ] **Step 3: Implement** `note.ts`, the field in the info panel, the Settings rows, the restore sheet, the
  api and mock entries, the `set_note` command and `Detail.note`. Write the DESIGN.md sections and the
  CHANGELOG entry ("Notes", "Sidecar files", "Backups", in people's words).
- [ ] **Step 4: Verify**
  - `cd frontend && npx tsc -b && npx eslint src && npx vitest run`.
  - `cargo +1.100 clippy --workspace --all-targets -- -D warnings`.
  - `cargo test --workspace`.
  - Screenshots of the info panel with a note, Settings ▸ Library and the restore sheet. Use the browser
    preview (`npm run dev`) with chrome-headless-shell only, in light and dark, Mac and Windows looks.
  - Compare against the sketch.
- [ ] **Step 5: Commit** `feat(notes,backup,xmp): notes field, sidecar and backup settings`.
