//! SQLite store: sources, images, per-stage status, OCR text (FTS5 trigram) and vectors (sqlite-vec).

pub mod backup;
mod chapters;
mod collections;
mod faces;
mod fixes;
mod fts;
mod imports;
mod matrix;
mod themes;
mod vectors;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

pub use chapters::Chapter;
pub use faces::{FaceRow, NewFace, Person};
pub use fts::FtsQuery;
pub use imports::ImportRow;
pub use matrix::Matrix;
pub use themes::{StoredTheme, ThemeRow};

use crate::error::{Error, Result};
use crate::library::meta::{Facts, Meta};
use crate::types::{ContentHash, ImageId, SourceId, Stage};

/// Bump when [`crate::library::meta`] learns something new: rows probed with an older version are read again.
/// 1: EXIF orientation, camera and place. 2: XMP ratings and keywords. 3: notes and Opal's own values from sidecars.
pub const META_VERSION: i64 = 4; // 4: Google Takeout sidecars

const MIGRATIONS: &[&str] = &[include_str!("schema.sql"), include_str!("migrate_2.sql"), include_str!("migrate_3.sql"), include_str!("migrate_4.sql"), include_str!("migrate_5.sql"), include_str!("migrate_6.sql"), include_str!("migrate_7.sql"), include_str!("migrate_8.sql"), include_str!("migrate_9.sql"), include_str!("migrate_10.sql"), include_str!("migrate_11.sql"), include_str!("migrate_12.sql"), include_str!("migrate_13.sql"), include_str!("migrate_14.sql"), include_str!("migrate_15.sql"), include_str!("migrate_16.sql"), include_str!("migrate_17.sql"), include_str!("migrate_18.sql"), include_str!("migrate_19.sql"), include_str!("migrate_20.sql"), include_str!("migrate_21.sql"), include_str!("migrate_22.sql"), include_str!("migrate_23.sql"), include_str!("migrate_24.sql")];

/// When a photo happened: its capture time, else its file's modified time (matches `idx_images_when`).
pub(crate) const WHEN: &str = "COALESCE(i.taken_at, i.mtime)";

/// Whether alias `$a`'s file is a still a Live Photo's `.mov` (same folder, same name) belongs to.
macro_rules! live_still {
    ($a:literal) => {
        concat!("(", $a, ".rel_path LIKE '%.heic' OR ", $a, ".rel_path LIKE '%.heif' OR ", $a, ".rel_path LIKE '%.jpg' OR ", $a, ".rel_path LIKE '%.jpeg')")
    };
}

/// A camera RAW file, by extension (as `decode::RAW_EXTENSIONS`; SQLite's LIKE ignores ASCII case).
macro_rules! raw_file {
    ($a:literal) => {
        concat!("(", $a, ".rel_path LIKE '%.dng' OR ", $a, ".rel_path LIKE '%.cr2' OR ", $a, ".rel_path LIKE '%.cr3' OR ", $a, ".rel_path LIKE '%.crw' OR ", $a, ".rel_path LIKE '%.nef' OR ", $a, ".rel_path LIKE '%.nrw' OR ", $a, ".rel_path LIKE '%.arw' OR ", $a, ".rel_path LIKE '%.srf' OR ", $a, ".rel_path LIKE '%.sr2' OR ", $a, ".rel_path LIKE '%.raf' OR ", $a, ".rel_path LIKE '%.orf' OR ", $a, ".rel_path LIKE '%.rw2' OR ", $a, ".rel_path LIKE '%.pef' OR ", $a, ".rel_path LIKE '%.srw' OR ", $a, ".rel_path LIKE '%.3fr' OR ", $a, ".rel_path LIKE '%.iiq' OR ", $a, ".rel_path LIKE '%.rwl' OR ", $a, ".rel_path LIKE '%.x3f')")
    };
}

/// The one visible row per content that views show: the lowest id (within `scope`, e.g. a folder).
fn first(scope: &str) -> String {
    format!(
        "i.id = (SELECT MIN(j.id) FROM images j JOIN sources t ON t.id = j.source_id
                 WHERE j.content_hash = i.content_hash AND j.deleted_at IS NULL AND t.enabled = 1 AND t.online = 1 {scope}
                 AND NOT (j.rel_path LIKE '%.mov' AND EXISTS (
                   SELECT 1 FROM images k WHERE k.source_id = j.source_id AND k.stem = j.stem AND k.deleted_at IS NULL
                   AND {still}))
                 AND NOT ({raw} AND EXISTS (
                   SELECT 1 FROM images k WHERE k.source_id = j.source_id AND k.stem = j.stem AND k.deleted_at IS NULL
                   AND {still})))",
        still = live_still!("k"),
        raw = raw_file!("j")
    )
}

/// Visible = image not deleted, source enabled and online, and not the motion half of a Live Photo (a .MOV
/// beside a still of the same name: the still stands for both, see `ImageRow::live`).
/// Visible, bursts aside: what a burst is found among, and what it expands to.
const UNSTACKED: &str = concat!(
    "i.deleted_at IS NULL AND s.enabled = 1 AND s.online = 1 AND NOT (i.rel_path LIKE '%.mov' AND EXISTS (
    SELECT 1 FROM images k WHERE k.source_id = i.source_id AND k.stem = i.stem AND k.deleted_at IS NULL AND ",
    live_still!("k"),
    ")) AND NOT (",
    raw_file!("i"),
    " AND EXISTS (SELECT 1 FROM images k WHERE k.source_id = i.source_id AND k.stem = i.stem AND k.deleted_at IS NULL AND ",
    live_still!("k"),
    "))"
);

/// What the library shows, hidden photos aside: a burst shows only its cover (while the cover is there), and any
/// shot of it the user favorited or put in an album.
macro_rules! shown {
    () => { concat!(
    "i.deleted_at IS NULL AND s.enabled = 1 AND s.online = 1 AND NOT (i.rel_path LIKE '%.mov' AND EXISTS (
    SELECT 1 FROM images k WHERE k.source_id = i.source_id AND k.stem = i.stem AND k.deleted_at IS NULL AND ",
    live_still!("k"),
    ")) AND NOT (",
    raw_file!("i"),
    " AND EXISTS (SELECT 1 FROM images k WHERE k.source_id = i.source_id AND k.stem = i.stem AND k.deleted_at IS NULL AND ",
    live_still!("k"),
    ")) AND NOT EXISTS (SELECT 1 FROM bursts b WHERE b.content_hash = i.content_hash AND b.cover = 0
      AND EXISTS (SELECT 1 FROM bursts c JOIN images ci ON ci.content_hash = c.content_hash WHERE c.burst = b.burst AND c.cover = 1 AND ci.deleted_at IS NULL)
      AND NOT EXISTS (SELECT 1 FROM favorites f WHERE f.content_hash = i.content_hash)
      AND NOT EXISTS (SELECT 1 FROM album_items a WHERE a.content_hash = i.content_hash))"
    ) };
}
/// What the Hidden album shows from (with its own filter).
const SHOWN: &str = shown!();
/// What everything else shows: [`SHOWN`] without hidden photos.
const VISIBLE: &str = concat!(shown!(), " AND NOT EXISTS (SELECT 1 FROM hidden hd WHERE hd.content_hash = i.content_hash)");

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e.to_string())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub id: SourceId,
    pub name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub online: bool,
    pub last_scan_at: Option<i64>,
    /// New photos only in the cloud at the last scan (left there, not downloaded).
    pub cloud_only: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageFile {
    pub source_id: SourceId,
    pub rel_path: String,
    pub content_hash: ContentHash,
    pub size: u64,
    pub mtime: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryStats {
    pub images: usize,
    pub ocr_done: usize,
    pub text_done: usize,
    pub image_done: usize,
    pub failed: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageRow {
    pub id: ImageId,
    pub file: ImageFile,
    pub abs_path: PathBuf,
    /// Trimmed thumbnail size, when one has been written.
    pub thumb: Option<(u32, u32)>,
    pub favorite: bool,
    /// When the photo was taken (EXIF or file name), if known; views fall back to `file.mtime`.
    pub taken_at: Option<i64>,
    /// Length, for videos.
    pub duration_ms: Option<u64>,
    /// Stars, 0 (unrated) to 5.
    pub rating: u8,
    pub flag: Flag,
    /// For the still of a Live Photo, its motion: the .MOV of the same name in the same folder.
    pub live: Option<PathBuf>,
    /// For a JPEG or HEIC a camera wrote beside its RAW: that RAW (same name, same folder), hidden behind it.
    pub raw: Option<PathBuf>,
    /// How many shots are stacked behind this one when it is a burst's cover (0 otherwise; see `jobs::bursts`).
    pub burst: u32,
    pub edit: Edit,
}

/// The user's edits to a photo. They shape Opal's own copies (thumbnail, display copy, what the models read);
/// the file itself is never changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edit {
    /// Quarter turns clockwise, 0–3.
    pub turns: u8,
    /// `[x, y, w, h]`, fractions of the picture after its turns.
    pub crop: Option<[f32; 4]>,
    /// `[light, contrast, color, warmth]`, each −1 to 1; all 0 is as taken (see [`crate::library::adjust`]).
    pub adjust: [f32; 4],
}

impl Edit {
    pub fn is_none(&self) -> bool {
        self.turns == 0 && self.crop.is_none() && self.adjust == [0.0; 4]
    }

    pub(crate) fn from_columns(turns: i64, crop: Option<String>, adjust: Option<String>) -> Edit {
        let four = |c: String| {
            let v: Vec<f32> = c.split(' ').filter_map(|n| n.parse().ok()).collect();
            <[f32; 4]>::try_from(v).ok()
        };
        let adjust = adjust.and_then(four).map_or([0.0; 4], |a| a.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }));
        Edit { turns: turns.rem_euclid(4) as u8, crop: crop.and_then(four), adjust }
    }

    pub(crate) fn crop_column(crop: Option<[f32; 4]>) -> Option<String> {
        crop.map(|[x, y, w, h]| format!("{x} {y} {w} {h}"))
    }
}

/// A pick or reject mark, as in Lightroom and Capture One (P / X / U).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flag {
    #[default]
    None,
    Pick,
    Reject,
}

impl Flag {
    pub(crate) fn to_i64(self) -> i64 {
        match self {
            Flag::None => 0,
            Flag::Pick => 1,
            Flag::Reject => -1,
        }
    }

    pub(crate) fn from_i64(v: i64) -> Flag {
        match v {
            1 => Flag::Pick,
            -1 => Flag::Reject,
            _ => Flag::None,
        }
    }
}

/// Order of a page. `Shuffle` carries a seed so paging through one shuffle is consistent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Newest,
    Oldest,
    RecentlyAdded,
    Shuffle(u32),
}

/// What a grid shows. Each lists one row per distinct content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    All,
    Favorites,
    Recent,
    Album(i64),
    Folder(SourceId),
    /// What one import brought in.
    Import(i64),
    /// Photos the user hid, and only those.
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Album {
    pub id: i64,
    pub name: String,
    pub count: usize,
    pub cover: Option<ContentHash>,
}

/// One photo on the timeline: when (capture time, Unix seconds) and where (latitude, longitude).
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub id: ImageId,
    pub taken: Option<i64>,
    pub at: Option<(f64, f64)>,
}

/// A saved search shown as an album.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SmartAlbum {
    pub id: i64,
    pub name: String,
    pub query: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkItem {
    pub content_hash: ContentHash,
    pub abs_path: PathBuf,
    /// Edits to apply before reading the pixels.
    pub edit: Edit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub content_hash: ContentHash,
    pub stage: Stage,
    pub reason: String,
    /// Visible files with this content (empty when all are gone or offline).
    pub files: Vec<ImageRow>,
}

/// What [`Store::purge_orphans`] forgot: content whose thumbnails can go, and faces whose pictures can go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Purged {
    pub hashes: Vec<ContentHash>,
    pub faces: Vec<i64>,
}

pub struct Store {
    conn: Mutex<Connection>,
    /// Vectors search has read into memory ([`matrix`]). Lock this before `conn`, never after,
    /// and never while holding a matrix.
    matrices: Mutex<matrix::Loaded>,
}

pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub(crate) fn register_sqlite_vec() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        #[allow(clippy::missing_transmute_annotations)]
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    });
}

/// How a view is read: `(visible, filter, order, ?1, ?2)`; `?1` is the source id, `?2` the album or import id.
fn listing(view: &View, sort: Sort) -> (&'static str, String, String, String, i64) {
    let album_added = "(SELECT added_at FROM album_items WHERE album_id = ?2 AND content_hash = i.content_hash)";
    // (filter, natural order key)
    let (filter, key): (String, &str) = match view {
        View::All => (first(""), WHEN),
        View::Recent => (first(""), "i.added_at"),
        View::Favorites => (format!("{} AND f.content_hash IS NOT NULL", first("")), "f.added_at"),
        View::Album(_) => (format!("{} AND i.content_hash IN (SELECT content_hash FROM album_items WHERE album_id = ?2)", first("")), album_added),
        View::Folder(_) => (format!("i.source_id = ?1 AND {}", first("AND j.source_id = i.source_id")), WHEN),
        View::Import(_) => (format!("{} AND i.content_hash IN (SELECT content_hash FROM import_items WHERE import_id = ?2)", first("")), "i.added_at"),
        View::Hidden => (format!("{} AND i.content_hash IN (SELECT content_hash FROM hidden)", first("")), "(SELECT hidden_at FROM hidden WHERE content_hash = i.content_hash)"),
    };
    let order = match sort {
        Sort::Newest => format!("{key} DESC, i.id DESC"),
        Sort::Oldest => format!("{key} ASC, i.id ASC"),
        Sort::RecentlyAdded => "i.added_at DESC, i.id DESC".to_string(),
        // A fixed pseudo-random order per seed: stable across pages, different per seed (the seed is a
        // multiplier mod the prime 2^31-1, so each seed is a different permutation). Both factors stay below
        // 2^31, so products stay below i64::MAX (SQLite would otherwise switch to REAL and lose the order).
        Sort::Shuffle(seed) => {
            let mult = 1 + seed % 2_147_483_645;
            format!("((((i.id % 2147483647) * 1103515245 % 2147483647 + 1) * {mult}) % 2147483647), i.id")
        }
    };
    let src = match view {
        View::Folder(id) => id.0.clone(),
        _ => String::new(),
    };
    let album = match view {
        View::Album(id) | View::Import(id) => *id,
        _ => 0,
    };
    let visible = if *view == View::Hidden { SHOWN } else { VISIBLE };
    (visible, filter, order, src, album)
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        register_sqlite_vec();
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Store> {
        register_sqlite_vec();
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Store> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL)")?;
        let current: u32 = conn.query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute("INSERT INTO schema_version (version) VALUES (?)", [i as u32 + 1])?;
            tx.commit()?;
        }
        Ok(Store { conn: Mutex::new(conn), matrices: Mutex::default() })
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self.conn().query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?)
    }

    // ---- sources ----

    /// Adds a folder. The same path again returns the existing source. A folder that is the same as, inside,
    /// or contains an existing source (including through symlinks) is refused: overlapping sources would list
    /// one file twice, and "duplicates" of it could then trash the only copy.
    pub fn add_source(&self, name: &str, path: &Path) -> Result<SourceId> {
        let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let new = canonical(path);
        for s in self.list_sources()? {
            if s.path == path {
                return Ok(s.id);
            }
            let old = canonical(&s.path);
            let why = if old == new {
                "is already in Opal"
            } else if new.starts_with(&old) {
                "is inside a folder Opal already includes"
            } else if old.starts_with(&new) {
                "contains a folder Opal already includes"
            } else {
                continue;
            };
            return Err(Error::InvalidInput(format!("{} {why} (“{}”).", path.display(), s.name)));
        }
        let path = path.to_string_lossy();
        let conn = self.conn();
        let id = ContentHash::from_bytes(format!("{path}:{}", now()).as_bytes()).0[..16].to_string();
        conn.execute(
            "INSERT INTO sources (id, name, path, created_at) VALUES (?, ?, ?, ?)",
            params![id, name, path, now()],
        )?;
        Ok(SourceId(id))
    }

    pub fn list_sources(&self) -> Result<Vec<Source>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id, name, path, enabled, online, last_scan_at, cloud_only FROM sources ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| {
            Ok(Source {
                id: SourceId(r.get(0)?),
                name: r.get(1)?,
                path: PathBuf::from(r.get::<_, String>(2)?),
                enabled: r.get(3)?,
                online: r.get(4)?,
                last_scan_at: r.get(5)?,
                cloud_only: r.get::<_, i64>(6)? as usize,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_source_online(&self, id: &SourceId, online: bool) -> Result<()> {
        self.conn().execute("UPDATE sources SET online = ? WHERE id = ?", params![online, id.0])?;
        Ok(())
    }

    pub fn set_source_scanned(&self, id: &SourceId, cloud_only: usize) -> Result<()> {
        self.conn().execute("UPDATE sources SET last_scan_at = ?, online = 1, cloud_only = ? WHERE id = ?", params![now(), cloud_only as i64, id.0])?;
        Ok(())
    }

    // ---- images ----

    pub fn upsert_image(&self, f: &ImageFile) -> Result<ImageId> {
        let conn = self.conn();
        conn.execute("INSERT OR IGNORE INTO hashes (content_hash) VALUES (?)", [&f.content_hash.0])?;
        let id = conn.query_row(
            "INSERT INTO images (source_id, rel_path, content_hash, size, mtime, width, height, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, unixepoch())
             ON CONFLICT (source_id, rel_path) DO UPDATE SET content_hash = ?3, size = ?4, mtime = ?5,
               width = ?6, height = ?7, deleted_at = NULL
             RETURNING id",
            params![f.source_id.0, f.rel_path, f.content_hash.0, f.size as i64, f.mtime, f.width, f.height],
            |r| r.get(0),
        )?;
        Ok(ImageId(id))
    }

    /// `(size, mtime, hash, metadata version)` of a known, non-deleted file, for skip-unchanged scanning.
    pub fn known_file(&self, source: &SourceId, rel_path: &str) -> Result<Option<(u64, i64, ContentHash, i64)>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT size, mtime, content_hash, meta_v FROM images WHERE source_id = ? AND rel_path = ? AND deleted_at IS NULL",
                params![source.0, rel_path],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, ContentHash(r.get(2)?), r.get(3)?)),
            )
            .optional()?)
    }

    /// Records what a file says about itself: its capture time (per file) and its facts (per content).
    pub fn set_meta(&self, source: &SourceId, rel_path: &str, h: &ContentHash, m: &Meta) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE images SET taken_at = ?, taken_from = ?, meta_v = ? WHERE source_id = ? AND rel_path = ?",
            params![m.taken_at, m.taken_from.map(|t| t.as_str()), META_VERSION, source.0, rel_path],
        )?;
        let f = &m.facts;
        // Marks from the file (Lightroom, darktable…, or a sidecar Opal wrote) are taken only while Opal has none
        // for this content: edits here win.
        let marked: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM marks WHERE content_hash = ?1) OR EXISTS (SELECT 1 FROM favorites WHERE content_hash = ?1)",
            [&h.0],
            |r| r.get(0),
        )?;
        if !marked {
            let o = m.xmp_opal.clone().unwrap_or_default();
            let reject = m.xmp_rating.is_some_and(|r| r < 0) || o.flag < 0;
            let stars = if reject { i64::from(o.stars) } else { i64::from(m.xmp_rating.unwrap_or(0).max(0)) };
            let flag = if reject { Flag::Reject } else { Flag::from_i64(i64::from(o.flag)) };
            if m.xmp_rating.is_some() || m.xmp_opal.is_some() {
                tx.execute(
                    "INSERT INTO marks (content_hash, rating, flag, turns, crop, adjust, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    params![h.0, stars.min(5), flag.to_i64(), i64::from(o.turns % 4), Edit::crop_column(o.crop), o.adjust.map(|[a, b, c, d]| format!("{a} {b} {c} {d}")), now()],
                )?;
            }
            if o.favorite {
                tx.execute("INSERT INTO favorites (content_hash, added_at) VALUES (?, ?)", params![h.0, now()])?;
            }
        }
        if let Some(n) = m.xmp_note.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            let noted: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM notes WHERE content_hash = ?)", [&h.0], |r| r.get(0))?;
            if !noted {
                tx.execute("INSERT INTO notes (content_hash, note, updated_at) VALUES (?, ?, ?)", params![h.0, n, now()])?;
                tx.execute("INSERT INTO fts_notes (content_hash, text) VALUES (?, ?)", params![h.0, fts::squash(n)])?;
            }
        }
        // Keywords likewise, only for content with no tags yet.
        let tagged: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM tags WHERE content_hash = ?)", [&h.0], |r| r.get(0))?;
        if !tagged {
            for k in &m.xmp_keywords {
                tx.execute("INSERT OR IGNORE INTO tags (content_hash, tag, added_at) VALUES (?, ?, ?)", params![h.0, k, now()])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO media (content_hash, make, model, lens, f_number, exposure, iso, focal_mm, lat, lon, orientation, duration_ms)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![h.0, f.make, f.model, f.lens, f.f_number, f.exposure, f.iso, f.focal_mm, f.lat, f.lon, f.orientation, f.duration_ms.map(|d| d as i64)],
        )?;
        fixes::apply(&tx, &h.0)?;
        tx.commit()?;
        Ok(())
    }

    /// The path (in its source) of every visible content's first file.
    /// How many visible photos show a pet (copies counted once, as in [`Store::visible_paths`]).
    pub fn pet_count(&self) -> Result<usize> {
        let sql = format!("SELECT COUNT(*) FROM images i JOIN sources s ON s.id = i.source_id JOIN pets p ON p.content_hash = i.content_hash WHERE {VISIBLE} AND {}", first(""));
        Ok(self.conn().query_row(&sql, [], |r| r.get::<_, i64>(0))? as usize)
    }

    pub fn visible_paths(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let sql = format!("SELECT i.rel_path FROM images i JOIN sources s ON s.id = i.source_id WHERE {VISIBLE} AND {}", first(""));
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How many visible photos are a JPEG or HEIC with its RAW behind it (they count as RAW too).
    pub fn raw_pair_count(&self) -> Result<usize> {
        let sql = format!(
            "SELECT COUNT(*) FROM images i JOIN sources s ON s.id = i.source_id WHERE {VISIBLE} AND {} AND {still}
               AND EXISTS (SELECT 1 FROM images v WHERE v.source_id = i.source_id AND v.stem = i.stem AND v.deleted_at IS NULL AND {raw})",
            first(""),
            still = live_still!("i"),
            raw = raw_file!("v")
        );
        Ok(self.conn().query_row(&sql, [], |r| r.get::<_, i64>(0))? as usize)
    }

    /// Every visible content with a capture time or a GPS position: its first image, when it was taken
    /// (Unix seconds) and where, oldest first (undated last).
    pub fn timeline(&self) -> Result<Vec<Moment>> {
        let conn = self.conn();
        let sql = format!(
            "SELECT MIN(i.id), MIN(i.taken_at), m.lat, m.lon FROM images i JOIN sources s ON s.id = i.source_id
             LEFT JOIN media m ON m.content_hash = i.content_hash
             WHERE {VISIBLE} GROUP BY i.content_hash
             HAVING MIN(i.taken_at) IS NOT NULL OR (m.lat IS NOT NULL AND m.lon IS NOT NULL)
             ORDER BY MIN(i.taken_at) IS NULL, MIN(i.taken_at), MIN(i.id)"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| {
            let at = match (r.get::<_, Option<f64>>(2)?, r.get::<_, Option<f64>>(3)?) {
                (Some(lat), Some(lon)) => Some((lat, lon)),
                _ => None,
            };
            Ok(Moment { id: ImageId(r.get(0)?), taken: r.get(1)?, at })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Corrects a file's pixel size (e.g. once its EXIF orientation is applied).
    pub fn set_size(&self, source: &SourceId, rel_path: &str, width: u32, height: u32) -> Result<()> {
        self.conn().execute("UPDATE images SET width = ?, height = ? WHERE source_id = ? AND rel_path = ?", params![width, height, source.0, rel_path])?;
        Ok(())
    }

    /// Camera, exposure, place and orientation of a content, when it has been read.
    pub fn facts(&self, h: &ContentHash) -> Result<Option<Facts>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT make, model, lens, f_number, exposure, iso, focal_mm, lat, lon, orientation, duration_ms FROM media WHERE content_hash = ?",
                [&h.0],
                |r| {
                    Ok(Facts {
                        make: r.get(0)?,
                        model: r.get(1)?,
                        lens: r.get(2)?,
                        f_number: r.get(3)?,
                        exposure: r.get(4)?,
                        iso: r.get(5)?,
                        focal_mm: r.get(6)?,
                        lat: r.get(7)?,
                        lon: r.get(8)?,
                        orientation: r.get(9)?,
                        duration_ms: r.get::<_, Option<i64>>(10)?.map(|d| d as u64),
                    })
                },
            )
            .optional()?)
    }

    /// Content some file in the library holds now (gone files don't count).
    pub fn hash_present(&self, h: &ContentHash) -> Result<bool> {
        Ok(self.conn().query_row("SELECT EXISTS(SELECT 1 FROM images WHERE content_hash = ? AND deleted_at IS NULL)", [&h.0], |r| r.get(0))?)
    }

    /// Hashes that already exist in the library (any source, including deleted rows).
    pub fn hash_known(&self, h: &ContentHash) -> Result<bool> {
        Ok(self.conn().query_row("SELECT EXISTS(SELECT 1 FROM images WHERE content_hash = ?)", [&h.0], |r| r.get(0))?)
    }

    /// Marks rows of `source` whose rel_path `present` denies as deleted, all at once. Returns how many.
    pub fn mark_missing(&self, source: &SourceId, present: &dyn Fn(&str) -> bool) -> Result<usize> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let rels: Vec<String> = tx
            .prepare("SELECT rel_path FROM images WHERE source_id = ? AND deleted_at IS NULL")?
            .query_map([&source.0], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut n = 0;
        {
            let mut stmt = tx.prepare("UPDATE images SET deleted_at = ? WHERE source_id = ? AND rel_path = ?")?;
            for rel in rels.iter().filter(|r| !present(r)) {
                n += stmt.execute(params![now(), source.0, rel])?;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    /// Marks files the app itself removed (moved to the Trash) as gone now, without waiting for a rescan.
    pub fn mark_gone(&self, ids: &[ImageId]) -> Result<()> {
        let conn = self.conn();
        let mut stmt = conn.prepare("UPDATE images SET deleted_at = ? WHERE id = ? AND deleted_at IS NULL")?;
        for id in ids {
            stmt.execute(params![now(), id.0])?;
        }
        Ok(())
    }

    fn image_rows(&self, filter: &str, p: &[&dyn rusqlite::ToSql]) -> Result<Vec<ImageRow>> {
        self.image_rows_where(VISIBLE, filter, p)
    }

    fn image_rows_where(&self, visible: &str, filter: &str, p: &[&dyn rusqlite::ToSql]) -> Result<Vec<ImageRow>> {
        let conn = self.conn();
        let sql = format!(
            "SELECT i.id, i.source_id, i.rel_path, i.content_hash, i.size, i.mtime, i.width, i.height, s.path,
                    th.width, th.height, f.content_hash IS NOT NULL, i.taken_at, m.duration_ms,
                    COALESCE(k.rating, 0), COALESCE(k.flag, 0),
                    CASE WHEN {still}
                      THEN (SELECT v.rel_path FROM images v WHERE v.source_id = i.source_id AND v.stem = i.stem
                            AND v.deleted_at IS NULL AND v.rel_path LIKE '%.mov' LIMIT 1) END,
                    COALESCE(k.turns, 0), k.crop, k.adjust,
                    CASE WHEN {still}
                      THEN (SELECT v.rel_path FROM images v WHERE v.source_id = i.source_id AND v.stem = i.stem
                            AND v.deleted_at IS NULL AND {raw} LIMIT 1) END,
                    (SELECT COUNT(*) FROM bursts b2 WHERE b2.burst = (SELECT b.burst FROM bursts b WHERE b.content_hash = i.content_hash))
             FROM images i JOIN sources s ON s.id = i.source_id
             LEFT JOIN marks k ON k.content_hash = i.content_hash
             LEFT JOIN media m ON m.content_hash = i.content_hash
             LEFT JOIN thumbs th ON th.content_hash = i.content_hash
             LEFT JOIN favorites f ON f.content_hash = i.content_hash
             WHERE {visible} AND {filter}",
            still = live_still!("i"),
            raw = raw_file!("v")
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(p, |r| {
            let rel: String = r.get(2)?;
            let root = PathBuf::from(r.get::<_, String>(8)?);
            Ok(ImageRow {
                id: ImageId(r.get(0)?),
                abs_path: root.join(&rel),
                thumb: match (r.get::<_, Option<u32>>(9)?, r.get::<_, Option<u32>>(10)?) {
                    (Some(w), Some(h)) => Some((w, h)),
                    _ => None,
                },
                favorite: r.get(11)?,
                taken_at: r.get(12)?,
                duration_ms: r.get::<_, Option<i64>>(13)?.map(|d| d as u64),
                rating: r.get::<_, i64>(14)?.clamp(0, 5) as u8,
                flag: Flag::from_i64(r.get(15)?),
                live: r.get::<_, Option<String>>(16)?.map(|v| root.join(v)),
                raw: r.get::<_, Option<String>>(20)?.map(|v| root.join(v)),
                burst: r.get(21)?,
                edit: Edit::from_columns(r.get(17)?, r.get(18)?, r.get(19)?),
                file: ImageFile {
                    source_id: SourceId(r.get(1)?),
                    rel_path: rel,
                    content_hash: ContentHash(r.get(3)?),
                    size: r.get::<_, i64>(4)? as u64,
                    mtime: r.get(5)?,
                    width: r.get(6)?,
                    height: r.get(7)?,
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Photos with a capture time, bursts unstacked, one row per content, in the order they were taken: what
    /// bursts are found among.
    pub fn burst_candidates(&self) -> Result<Vec<ImageRow>> {
        self.image_rows_where(UNSTACKED, &format!("i.taken_at IS NOT NULL AND {} ORDER BY i.taken_at, i.id", first("")), &[])
    }

    /// Every shot of the burst `h` is in (its cover included), in the order they were taken; empty if none.
    pub fn burst_members(&self, h: &ContentHash) -> Result<Vec<ImageRow>> {
        let filter = format!("i.content_hash IN (SELECT content_hash FROM bursts WHERE burst = (SELECT burst FROM bursts WHERE content_hash = ?)) AND {} ORDER BY {WHEN}, i.id", first(""));
        self.image_rows_where(UNSTACKED, &filter, &[&h.0])
    }

    /// The camera (make and model) of every content that names one.
    pub fn cameras(&self) -> Result<std::collections::HashMap<ContentHash, String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT content_hash, COALESCE(make, '') || '|' || COALESCE(model, '') FROM media WHERE make IS NOT NULL OR model IS NOT NULL")?;
        let rows = stmt.query_map([], |r| Ok((ContentHash(r.get(0)?), r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Replaces every burst: each is its shots and which of them is the cover.
    pub fn put_bursts(&self, bursts: &[(Vec<ContentHash>, usize)]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM bursts", [])?;
        for (shots, cover) in bursts {
            for (i, h) in shots.iter().enumerate() {
                tx.execute("INSERT OR IGNORE INTO bursts (content_hash, burst, cover) VALUES (?, ?, ?)", params![h.0, shots[0].0, i == *cover])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn images_for_hash(&self, h: &ContentHash) -> Result<Vec<ImageRow>> {
        self.image_rows("i.content_hash = ?", &[&h.0])
    }

    /// Most recently modified visible images.
    /// Every visible row, newest first by the timeline's date (capture time, else modified time).
    pub fn recent_images(&self, limit: usize) -> Result<Vec<ImageRow>> {
        self.image_rows(&format!("1 ORDER BY {WHEN} DESC, i.id DESC LIMIT ?"), &[&(limit.min(i64::MAX as usize) as i64)])
    }

    pub fn put_thumb(&self, h: &ContentHash, width: u32, height: u32) -> Result<()> {
        self.conn().execute("INSERT OR REPLACE INTO thumbs (content_hash, width, height) VALUES (?, ?, ?)", params![h.0, width, height])?;
        Ok(())
    }

    pub fn thumb_size(&self, h: &ContentHash) -> Result<Option<(u32, u32)>> {
        Ok(self.conn().query_row("SELECT width, height FROM thumbs WHERE content_hash = ?", [&h.0], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    /// One row by id, also when it waits behind a burst's cover (it was opened from the burst).
    pub fn image(&self, id: ImageId) -> Result<Option<ImageRow>> {
        Ok(self.image_rows_where(UNSTACKED, "i.id = ?", &[&id.0])?.pop())
    }

    /// One page of a view: one row per distinct content (its lowest visible id; within a folder view,
    /// the lowest id in that folder). `Newest` is each view's natural order (capture time, else modified time,
    /// for the library and folders; added-to-collection time for Favorites and albums; added-to-library time for
    /// Recent); `Oldest` reverses it.
    pub fn page_sorted(&self, view: &View, sort: Sort, offset: usize, limit: usize) -> Result<Vec<ImageRow>> {
        let (visible, filter, order, src, album) = listing(view, sort);
        self.image_rows_where(visible, &format!("{filter} ORDER BY {order} LIMIT ?3 OFFSET ?4"), &[&src, &album, &(limit as i64), &(offset as i64)])
    }

    /// How many photos come before `id` in a view, as [`Store::page_sorted`] orders it; `None` when it isn't there.
    pub fn position(&self, view: &View, sort: Sort, id: ImageId) -> Result<Option<usize>> {
        let (visible, filter, order, src, album) = listing(view, sort);
        let conn = self.conn();
        // `?n = ?n` binds what a view does not use.
        let mut stmt = conn.prepare(&format!(
            "SELECT i.id FROM images i JOIN sources s ON s.id = i.source_id
             LEFT JOIN media m ON m.content_hash = i.content_hash LEFT JOIN favorites f ON f.content_hash = i.content_hash
             WHERE {visible} AND {filter} AND (?1 = ?1) AND (?2 = ?2) ORDER BY {order}"
        ))?;
        let mut rows = stmt.query(rusqlite::params![src, album])?;
        let mut at = 0;
        while let Some(r) = rows.next()? {
            if r.get::<_, i64>(0)? == id.0 {
                return Ok(Some(at));
            }
            at += 1;
        }
        Ok(None)
    }

    /// How many items each month holds (`"2024-11"`, local time), newest first, for the library or a folder in
    /// their natural order; empty for other views. Counts match [`Store::page_sorted`]: one row per content.
    pub fn months(&self, view: &View) -> Result<Vec<(String, usize)>> {
        let (filter, src) = match view {
            View::All => (first(""), String::new()),
            View::Folder(id) => (format!("i.source_id = ?1 AND {}", first("AND j.source_id = i.source_id")), id.0.clone()),
            _ => return Ok(Vec::new()),
        };
        let conn = self.conn();
        // `?1 = ?1` binds the folder id even for the library, which does not otherwise use it.
        let sql = format!(
            "SELECT strftime('%Y-%m', {WHEN}, 'unixepoch', 'localtime') AS m, COUNT(*)
             FROM images i JOIN sources s ON s.id = i.source_id
             WHERE {VISIBLE} AND {filter} AND (?1 = ?1) GROUP BY m ORDER BY m DESC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([&src], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Counts over visible distinct content. Meaning and look count only work done by the models in use, so
    /// after a model switch they show what is left to redo.
    pub fn stats(&self, text_model: &str, image_model: &str) -> Result<LibraryStats> {
        let conn = self.conn();
        let sql = format!(
            "WITH v AS (SELECT DISTINCT i.content_hash h FROM images i JOIN sources s ON s.id = i.source_id WHERE {VISIBLE})
             SELECT (SELECT COUNT(*) FROM v),
                    (SELECT COUNT(*) FROM stage_status x JOIN v ON v.h = x.content_hash WHERE x.stage = 'ocr' AND x.status = 'done'),
                    (SELECT COUNT(*) FROM stage_status x JOIN v ON v.h = x.content_hash WHERE x.stage = 'text_embed' AND x.status = 'done' AND x.model_id = ?1),
                    (SELECT COUNT(*) FROM stage_status x JOIN v ON v.h = x.content_hash WHERE x.stage = 'image_embed' AND x.status = 'done' AND x.model_id = ?2),
                    (SELECT COUNT(DISTINCT x.content_hash) FROM stage_status x JOIN v ON v.h = x.content_hash WHERE x.status = 'failed' AND x.stage <> 'image_next')"
        );
        Ok(conn.query_row(&sql, [text_model, image_model], |r| {
            let n = |i: usize| r.get::<_, i64>(i).map(|v| v as usize);
            Ok(LibraryStats { images: n(0)?, ocr_done: n(1)?, text_done: n(2)?, image_done: n(3)?, failed: n(4)? })
        })?)
    }

    /// Forgets a source and its images; derived data stays keyed by content for reuse.
    pub fn remove_source(&self, id: &SourceId) -> Result<()> {
        self.conn().execute("DELETE FROM sources WHERE id = ?", [&id.0])?;
        Ok(())
    }

    pub fn visible_hashes(&self) -> Result<HashSet<ContentHash>> {
        let conn = self.conn();
        let sql = format!("SELECT DISTINCT i.content_hash FROM images i JOIN sources s ON s.id = i.source_id WHERE {VISIBLE}");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| Ok(ContentHash(r.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ---- stages ----

    /// Whether any of `(stage, model_id)` has work left, so a caller can skip loading models when idle.
    pub fn has_pending(&self, stages: &[(Stage, &str)]) -> Result<bool> {
        for (stage, model) in stages {
            if !self.pending(*stage, model, 1)?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Visible hashes with no `done` row for `model_id` and no `failed` row for `stage`.
    /// `TextEmbed` additionally requires OCR to be done.
    pub fn pending(&self, stage: Stage, model_id: &str, limit: usize) -> Result<Vec<WorkItem>> {
        self.pending_except(stage, model_id, model_id, limit)
    }

    /// Like [`Store::pending`], but content already done by `except` (a fallback engine) is not pending either,
    /// so a degraded engine neither reads it again nor reloads models just to skip it.
    pub fn pending_except(&self, stage: Stage, model_id: &str, except: &str, limit: usize) -> Result<Vec<WorkItem>> {
        let needs_ocr = if stage == Stage::TextEmbed {
            "AND EXISTS (SELECT 1 FROM stage_status o WHERE o.content_hash = i.content_hash AND o.stage = 'ocr' AND o.status = 'done')"
        } else {
            ""
        };
        // Newest first, so search is useful early for the photos people look for most.
        // `MIN(i.id)` is the only aggregate, so SQLite takes `s.path` and `i.rel_path` from that one row; a second
        // aggregate (e.g. `MIN(i.rel_path)`) could pair one copy's folder with another copy's file name.
        let sql = format!(
            "SELECT i.content_hash, s.path, i.rel_path, MIN(i.id) AS first,
                    COALESCE((SELECT k.turns FROM marks k WHERE k.content_hash = i.content_hash), 0),
                    (SELECT k.crop FROM marks k WHERE k.content_hash = i.content_hash),
                    (SELECT k.adjust FROM marks k WHERE k.content_hash = i.content_hash)
             FROM images i JOIN sources s ON s.id = i.source_id
             WHERE {VISIBLE} AND NOT EXISTS (
               SELECT 1 FROM stage_status t WHERE t.content_hash = i.content_hash AND t.stage = ?1
                 AND (t.status = 'failed' OR t.model_id IN (?2, ?4))) {needs_ocr}
             GROUP BY i.content_hash ORDER BY (SELECT COALESCE(f.taken_at, f.mtime) FROM images f WHERE f.id = first) DESC, first LIMIT ?3"
        );
        let conn = self.conn();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![stage.as_str(), model_id, limit as i64, except], |r| {
            Ok(WorkItem {
                content_hash: ContentHash(r.get(0)?),
                abs_path: PathBuf::from(r.get::<_, String>(1)?).join(r.get::<_, String>(2)?),
                edit: Edit::from_columns(r.get(4)?, r.get(5)?, r.get(6)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_stage(&self, stage: Stage, h: &ContentHash, model_id: &str, status: &str, error: Option<&str>) -> Result<()> {
        self.conn().execute(
            "INSERT OR REPLACE INTO stage_status (content_hash, stage, model_id, status, error, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            params![h.0, stage.as_str(), model_id, status, error, now()],
        )?;
        Ok(())
    }

    pub fn mark_done(&self, stage: Stage, h: &ContentHash, model_id: &str) -> Result<()> {
        self.set_stage(stage, h, model_id, "done", None)
    }

    pub fn mark_failed(&self, stage: Stage, h: &ContentHash, reason: &str) -> Result<()> {
        self.set_stage(stage, h, "", "failed", Some(reason))
    }

    /// The image model being switched to has looked at everything: its marks take over from the old model's. The
    /// old vectors go with the next cleanup ([`Store::purge_orphans`]).
    pub fn promote_next(&self, model_id: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM stage_status WHERE stage = 'image_next' AND status = 'done' AND model_id <> ?", [model_id])?;
        tx.execute("UPDATE OR REPLACE stage_status SET stage = 'image_embed' WHERE stage = 'image_next'", [])?;
        tx.commit()?;
        Ok(())
    }

    /// Forgets that `stage` was done for `h`, so the next run does it again.
    pub fn redo_stage(&self, stage: Stage, h: &ContentHash) -> Result<()> {
        self.conn().execute("DELETE FROM stage_status WHERE content_hash = ? AND stage = ?", params![h.0, stage.as_str()])?;
        Ok(())
    }

    /// Clears one image's failures so it is retried on the next run.
    pub fn retry_failed_hash(&self, h: &ContentHash) -> Result<()> {
        self.conn().execute("DELETE FROM stage_status WHERE status = 'failed' AND content_hash = ?", [&h.0])?;
        Ok(())
    }

    /// Clears failures so they are retried on the next run.
    pub fn retry_failed(&self) -> Result<usize> {
        Ok(self.conn().execute("DELETE FROM stage_status WHERE status = 'failed'", [])?)
    }

    /// Failed stages, oldest first, each with the visible files it affects.
    pub fn failures(&self) -> Result<Vec<Failure>> {
        let rows: Vec<(String, String, Option<String>)> = {
            let conn = self.conn();
            let mut stmt = conn.prepare("SELECT content_hash, stage, error FROM stage_status WHERE status = 'failed' AND stage <> 'image_next' ORDER BY updated_at")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut out = Vec::with_capacity(rows.len());
        for (h, stage, reason) in rows {
            let stage = Stage::ALL.into_iter().find(|s| s.as_str() == stage).ok_or_else(|| Error::Db(format!("bad stage {stage}")))?;
            let h = ContentHash(h);
            let files = self.images_for_hash(&h)?;
            out.push(Failure { content_hash: h, stage, reason: reason.unwrap_or_default(), files });
        }
        Ok(out)
    }

    // ---- cleanup ----

    /// Forgets what was worked out for content that no file has had for `grace_secs` (text, vectors, faces,
    /// camera facts, thumbnail sizes, stage marks), and drops vector tables of models no photo is done with.
    /// The user's own choices (favorites, albums, tags, ratings, edits) stay, so a photo that comes back is as
    /// they left it. A file on an offline drive still counts as had. Returns what went, so the caller can delete
    /// the matching files (thumbnails, face pictures).
    pub fn purge_orphans(&self, grace_secs: i64) -> Result<Purged> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let had = "EXISTS (SELECT 1 FROM images i WHERE i.content_hash = hashes.content_hash AND i.deleted_at IS NULL)";
        tx.execute(&format!("UPDATE hashes SET orphaned_at = NULL WHERE orphaned_at IS NOT NULL AND {had}"), [])?;
        tx.execute(&format!("UPDATE hashes SET orphaned_at = ? WHERE orphaned_at IS NULL AND NOT {had}"), [now()])?;
        let cutoff = now().saturating_sub(grace_secs);
        let gone = "SELECT content_hash FROM hashes WHERE orphaned_at <= ?1";
        let hashes: Vec<ContentHash> = {
            let mut stmt = tx.prepare(&format!("{gone} ORDER BY id"))?;
            let rows = stmt.query_map([cutoff], |r| Ok(ContentHash(r.get(0)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let faces: Vec<i64> = {
            let mut stmt = tx.prepare(&format!("SELECT id FROM faces WHERE content_hash IN ({gone}) ORDER BY id"))?;
            let rows = stmt.query_map([cutoff], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        if !hashes.is_empty() {
            let tables: Vec<String> = {
                let mut stmt = tx.prepare("SELECT table_name FROM vec_tables")?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for t in tables {
                tx.execute(&format!("DELETE FROM {t} WHERE rowid IN (SELECT id FROM hashes WHERE orphaned_at <= ?1)"), [cutoff])?;
            }
            for t in ["ocr", "fts_text", "media", "thumbs", "stage_status", "faces", "theme_items", "frames"] {
                tx.execute(&format!("DELETE FROM {t} WHERE content_hash IN ({gone})"), [cutoff])?;
            }
            // Unnamed people left with no faces are gone (a name is kept: it is the user's).
            tx.execute("DELETE FROM people WHERE name IS NULL AND NOT EXISTS (SELECT 1 FROM faces f WHERE f.person = people.id)", [])?;
            // The row goes too: its id keys the vector tables, and a returning photo gets a fresh one.
            tx.execute("DELETE FROM hashes WHERE orphaned_at <= ?1", [cutoff])?;
        }
        // A model's vectors are read only for photos whose stage it last completed; with none left, its table is dead weight.
        let dead: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT table_name FROM vec_tables v WHERE NOT EXISTS (SELECT 1 FROM stage_status x WHERE x.status = 'done'
                   AND x.model_id = v.model_id AND x.stage IN (CASE v.kind WHEN ?1 THEN ?2 ELSE ?3 END, CASE v.kind WHEN ?1 THEN 'image_next' END))",
            )?;
            let rows = stmt.query_map(
                params![crate::types::VecKind::Image.as_str(), Stage::ImageEmbed.as_str(), Stage::TextEmbed.as_str()],
                |r| r.get(0),
            )?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for t in dead {
            tx.execute_batch(&format!("DROP TABLE {t}"))?;
            tx.execute("DELETE FROM vec_tables WHERE table_name = ?", [&t])?;
        }
        tx.execute("DELETE FROM frames WHERE NOT EXISTS (SELECT 1 FROM stage_status x WHERE x.model_id = frames.model_id AND x.status = 'done')", [])?;
        tx.commit()?;
        drop(conn);
        self.forget_matrices();
        Ok(Purged { hashes, faces })
    }

    // ---- OCR text ----

    pub fn put_ocr(&self, h: &ContentHash, engine: &str, text: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let old: Option<String> = tx.query_row("SELECT text FROM ocr WHERE content_hash = ?", [&h.0], |r| r.get(0)).optional()?;
        if old.as_deref().is_some_and(|o| o != text) {
            // The words changed (e.g. the accurate OCR model replaced fallback text): the meaning vector is stale.
            tx.execute("DELETE FROM stage_status WHERE content_hash = ? AND stage = 'text_embed'", [&h.0])?;
            let tables: Vec<String> = {
                let mut stmt = tx.prepare("SELECT table_name FROM vec_tables WHERE kind = 'text_quote'")?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for t in tables {
                tx.execute(&format!("DELETE FROM {t} WHERE rowid = (SELECT id FROM hashes WHERE content_hash = ?)"), [&h.0])?;
            }
        }
        // Line boxes stay while the words do; new words drop them until the caller stores new ones.
        tx.execute(
            "INSERT INTO ocr (content_hash, engine, text) VALUES (?1, ?2, ?3)
             ON CONFLICT (content_hash) DO UPDATE SET engine = ?2, text = ?3, lines = CASE WHEN ocr.text = ?3 THEN ocr.lines END",
            params![h.0, engine, text],
        )?;
        tx.execute("DELETE FROM fts_text WHERE content_hash = ?", [&h.0])?;
        tx.execute("INSERT INTO fts_text (content_hash, text) VALUES (?, ?)", params![h.0, fts::squash(text)])?;
        tx.commit()?;
        drop(conn);
        if old.is_some_and(|o| o != text) {
            self.matrix_forget_words(h)?;
        }
        Ok(())
    }

    // ---- settings ----

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn().query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn().execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?, ?)", [key, value])?;
        Ok(())
    }

    pub fn put_ocr_lines(&self, h: &ContentHash, lines: &[crate::ocr::TextLine]) -> Result<()> {
        let json = serde_json::to_string(lines).map_err(|e| Error::Db(e.to_string()))?;
        self.conn().execute("UPDATE ocr SET lines = ? WHERE content_hash = ?", params![json, h.0])?;
        Ok(())
    }

    /// The recognized lines with their boxes; `None` when the text was read without them (or not at all).
    pub fn ocr_lines(&self, h: &ContentHash) -> Result<Option<Vec<crate::ocr::TextLine>>> {
        let json: Option<String> = self.conn().query_row("SELECT lines FROM ocr WHERE content_hash = ?", [&h.0], |r| r.get(0)).optional()?.flatten();
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
    }

    pub fn ocr_text(&self, h: &ContentHash) -> Result<Option<String>> {
        Ok(self.conn().query_row("SELECT text FROM ocr WHERE content_hash = ?", [&h.0], |r| r.get(0)).optional()?)
    }
}
