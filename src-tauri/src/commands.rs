//! Tauri commands: the whole app surface the frontend talks to.
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use opal_core::library::dupes::{duplicate_groups, files_to_trash, trash_plan, NEAR_DUP};
use opal_core::library::thumbnail_path;
use opal_core::search::{filter_only, similar as similar_to, SearchEngine, SearchMode};
use opal_core::store::{ImageRow, LibraryStats, Sort, View};
use opal_core::types::{ContentHash, ImageId, SourceId};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::engine::{Engine, IndexStatus};

type Res<T> = Result<T, String>;
type Eng<'a> = State<'a, Arc<Engine>>;
// Commands that touch the database are `async` (or `command(async)`): a plain command runs on the UI thread, which
// would then freeze whenever indexing holds the one database connection.

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(s)?
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    id: i64,
    thumb: String,
    path: String,
    name: String,
    folder: String,
    /// Display size: the trimmed thumbnail when known, else the original.
    width: u32,
    height: u32,
    /// Original image size, for the viewer.
    full_width: u32,
    full_height: u32,
    mtime: i64,
    /// When the photo was taken (EXIF or file name), Unix seconds; null when unknown.
    taken: Option<i64>,
    /// False when the web view cannot show the original; the viewer asks `display_image` for a copy.
    web_safe: bool,
    /// Videos play in the viewer; `duration` is their length in milliseconds.
    video: bool,
    duration: Option<u64>,
    /// The file could not be decoded (no size was recorded); the reason is in the attention list.
    unreadable: bool,
    favorite: bool,
    /// Stars 0–5, and "none" | "pick" | "reject".
    rating: u8,
    flag: opal_core::store::Flag,
    /// `[x, y, w, h]` of the turned picture when cropped.
    crop: Option<[f32; 4]>,
    /// `[light, contrast, color, warmth]`, each −1 to 1; absent when as taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    adjust: Option<[f32; 4]>,
    /// For a Live Photo's still, the path of its motion.
    live: Option<String>,
    /// For a JPEG a camera wrote beside its RAW: the RAW's path.
    #[serde(skip_serializing_if = "Option::is_none")]
    raw: Option<String>,
    /// A burst's cover: how many shots it stacks (0, left out, otherwise).
    #[serde(skip_serializing_if = "is_zero")]
    burst: u32,
    /// How a search matched: "words" (exact or text), "meaning", "look", "mood". Empty outside search.
    matched: Vec<&'static str>,
    /// A search result that is only among the closest there is; they come after all strong ones.
    weak: bool,
    /// A video found by one of its moments: that moment in seconds (the viewer starts there).
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<f64>,
}

fn card(e: &Engine, r: ImageRow) -> Card {
    let (folder, name) = r.file.rel_path.rsplit_once('/').map(|(f, n)| (f.to_string(), n.to_string())).unwrap_or_default();
    let name = if name.is_empty() { r.file.rel_path.clone() } else { name };
    let video = opal_core::library::is_video(&r.abs_path);
    let thumb = if r.edit.is_none() {
        thumbnail_path(&e.thumbs, &r.file.content_hash)
    } else {
        // Made on first need; until it can be, the unedited thumbnail stands in.
        opal_core::library::ensure_edited(&e.thumbs, &r.file.content_hash, &r.abs_path, r.edit, opal_core::library::THUMB_EDGE, true)
            .unwrap_or_else(|_| thumbnail_path(&e.thumbs, &r.file.content_hash))
    };
    let (mut width, mut height) = (r.thumb.map(|t| t.0).or(r.file.width).unwrap_or(4), r.thumb.map(|t| t.1).or(r.file.height).unwrap_or(5));
    let (mut full_width, mut full_height) = (r.file.width.unwrap_or(4), r.file.height.unwrap_or(5));
    if r.edit.turns % 2 == 1 {
        (width, height, full_width, full_height) = (height, width, full_height, full_width);
    }
    if let Some([_, _, cw, ch]) = r.edit.crop {
        let cut = |n: u32, f: f32| ((n as f32 * f).round() as u32).max(1);
        (full_width, full_height) = (cut(full_width, cw), cut(full_height, ch));
        (width, height) = (full_width, full_height); // only the shape matters for layout
    }
    Card {
        id: r.id.0,
        thumb: thumb.to_string_lossy().into_owned(),
        path: r.abs_path.to_string_lossy().into_owned(),
        name,
        folder,
        width,
        height,
        full_width,
        full_height,
        crop: r.edit.crop,
        adjust: (r.edit.adjust != [0.0; 4]).then_some(r.edit.adjust),
        mtime: r.file.mtime,
        taken: r.taken_at,
        web_safe: r.edit.is_none() && opal_core::library::decode::web_safe(&r.abs_path), // edited: view Opal's copy
        video,
        duration: r.duration_ms,
        unreadable: r.file.width.is_none(),
        favorite: r.favorite,
        rating: r.rating,
        flag: r.flag,
        live: r.live.map(|p| p.to_string_lossy().into_owned()),
        raw: r.raw.map(|p| p.to_string_lossy().into_owned()),
        burst: r.burst,
        matched: vec![],
        weak: false,
        at: None,
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ViewArg {
    All,
    Favorites,
    Recent,
    Album { id: i64 },
    Folder { id: String },
    Import { id: i64 },
    Hidden,
}

impl From<ViewArg> for View {
    fn from(v: ViewArg) -> Self {
        match v {
            ViewArg::All => View::All,
            ViewArg::Favorites => View::Favorites,
            ViewArg::Recent => View::Recent,
            ViewArg::Album { id } => View::Album(id),
            ViewArg::Folder { id } => View::Folder(SourceId(id)),
            ViewArg::Import { id } => View::Import(id),
            ViewArg::Hidden => View::Hidden,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SortArg {
    #[default]
    Newest,
    Oldest,
    Added,
    Shuffle {
        seed: u32,
    },
}

impl From<SortArg> for Sort {
    fn from(s: SortArg) -> Self {
        match s {
            SortArg::Newest => Sort::Newest,
            SortArg::Oldest => Sort::Oldest,
            SortArg::Added => Sort::RecentlyAdded,
            SortArg::Shuffle { seed } => Sort::Shuffle(seed),
        }
    }
}

#[tauri::command]
pub async fn page(engine: Eng<'_>, view: ViewArg, sort: Option<SortArg>, offset: usize, limit: usize) -> Res<Vec<Card>> {
    let e = engine.inner().clone();
    let sort = sort.unwrap_or_default().into();
    blocking(move || Ok(e.store.page_sorted(&view.into(), sort, offset, limit).map_err(s)?.into_iter().map(|r| card(&e, r)).collect())).await
}

/// How many photos come before this one in a view; none when it isn't there.
#[tauri::command]
pub async fn position(engine: Eng<'_>, view: ViewArg, sort: Option<SortArg>, id: i64) -> Res<Option<usize>> {
    let e = engine.inner().clone();
    let sort = sort.unwrap_or_default().into();
    blocking(move || e.store.position(&view.into(), sort, opal_core::types::ImageId(id)).map_err(s)).await
}

/// Items per month (`"2024-11"`), newest first, for the timeline scrubber.
#[tauri::command]
pub async fn months(engine: Eng<'_>, view: ViewArg) -> Res<Vec<(String, usize)>> {
    let e = engine.inner().clone();
    blocking(move || e.store.months(&view.into()).map_err(s)).await
}

#[derive(Serialize)]
pub struct ChapterDto {
    month: String,
    count: usize,
    covers: Vec<Card>,
    place: Option<String>,
}

/// The library's months with their best photos, for Years and Months.
#[tauri::command]
pub async fn chapters(engine: Eng<'_>, view: ViewArg) -> Res<Vec<ChapterDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let list = e.store.chapters(&view.into(), 7).map_err(s)?;
        Ok(list.into_iter().map(|c| ChapterDto { month: c.month, count: c.count, covers: c.covers.into_iter().map(|r| card(&e, r)).collect(), place: c.place }).collect())
    })
    .await
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Every shot of the burst `id` is the cover of, in the order they were taken.
#[tauri::command(async)]
pub fn burst_members(engine: Eng<'_>, id: i64) -> Res<Vec<Card>> {
    let row = engine.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
    Ok(engine.store.burst_members(&row.file.content_hash).map_err(s)?.into_iter().map(|r| card(&engine, r)).collect())
}

/// The photos among `ids` still in the library, with their content.
fn known(e: &Engine, ids: &[i64]) -> Res<Vec<(i64, ContentHash)>> {
    ids.iter().filter_map(|&id| e.store.image(ImageId(id)).transpose()).map(|r| r.map(|r| (r.id.0, r.file.content_hash)).map_err(s)).collect()
}

fn hashes(e: &Engine, ids: &[i64]) -> Res<Vec<ContentHash>> {
    Ok(known(e, ids)?.into_iter().map(|p| p.1).collect())
}

#[tauri::command(async)]
pub fn set_favorite(engine: Eng<'_>, ids: Vec<i64>, on: bool) -> Res<()> {
    engine.store.set_favorite(&hashes(&engine, &ids)?, on).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDto {
    path: String,
    taken_at: i64,
    bytes: u64,
    items: usize,
    albums: usize,
}

impl From<opal_core::store::backup::BackupInfo> for BackupDto {
    fn from(b: opal_core::store::backup::BackupInfo) -> Self {
        BackupDto { path: b.path.to_string_lossy().into_owned(), taken_at: b.taken_at, bytes: b.bytes, items: b.items, albums: b.albums }
    }
}

/// Library backups, newest first.
#[tauri::command(async)]
pub fn backups(app: AppHandle) -> Res<Vec<BackupDto>> {
    let dir = crate::backups::dir(&app.path().app_data_dir().map_err(s)?);
    Ok(opal_core::store::backup::list(&dir).map_err(s)?.into_iter().map(BackupDto::from).collect())
}

/// Backs the library up now (replacing today's backup) and returns it.
#[tauri::command(async)]
pub fn back_up_now(app: AppHandle, engine: Eng<'_>) -> Res<BackupDto> {
    let data = app.path().app_data_dir().map_err(s)?;
    let made = crate::backups::back_up(&engine.store, &data)?;
    opal_core::store::backup::list(&crate::backups::dir(&data)).map_err(s)?.into_iter().find(|b| b.path == made).map(BackupDto::from).ok_or_else(|| "The backup could not be read back.".into())
}

/// Restores `path` (one of Opal's backups): stops indexing, then restarts Opal, which swaps the library in
/// before it opens it.
#[tauri::command(async)]
pub fn restore_backup(app: AppHandle, engine: Eng<'_>, path: String) -> Res<()> {
    crate::backups::schedule_restore(&app.path().app_data_dir().map_err(s)?, Path::new(&path))?;
    engine.stop_job();
    app.restart()
}

/// Shows the backups folder in Finder or Explorer.
#[tauri::command(async)]
pub fn reveal_backups(app: AppHandle) -> Res<()> {
    let dir = crate::backups::dir(&app.path().app_data_dir().map_err(s)?);
    std::fs::create_dir_all(&dir).map_err(s)?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(&dir).spawn().map_err(s)?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(s)?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(&dir).spawn().map_err(s)?;
    Ok(())
}

/// What happened to the library at launch (a restore, a recovery), once.
#[tauri::command]
pub fn startup_notice(notice: tauri::State<'_, crate::backups::StartupNotice>) -> Option<crate::backups::Notice> {
    notice.0.lock().unwrap_or_else(|p| p.into_inner()).take()
}

/// Sets the note on a photo (all its copies); "" removes it.
#[tauri::command(async)]
pub fn set_note(engine: Eng<'_>, id: i64, note: String) -> Res<()> {
    let row = engine.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
    engine.store.set_note(&row.file.content_hash, &note).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarStatus {
    /// Photos whose sidecars are waiting to be written.
    pending: usize,
    /// Sidecars that could not be written.
    failing: usize,
}

#[tauri::command(async)]
pub fn sidecar_status(engine: Eng<'_>) -> Res<SidecarStatus> {
    Ok(SidecarStatus { pending: engine.store.xmp_dirty_count().map_err(s)?, failing: engine.sidecar_failures.lock().unwrap_or_else(|p| p.into_inner()).len() })
}

/// Queues every photo's sidecars to be written (Settings ▸ Library ▸ Write Files); returns how many photos.
#[tauri::command(async)]
pub fn write_all_sidecars(engine: Eng<'_>) -> Res<usize> {
    engine.store.mark_all_xmp_dirty().map_err(s)
}

/// Hides photos from everything but the Hidden album (`on`), or shows them again.
#[tauri::command(async)]
pub fn set_hidden(engine: Eng<'_>, ids: Vec<i64>, on: bool) -> Res<()> {
    engine.store.set_hidden(&hashes(&engine, &ids)?, on).map_err(s)
}

#[tauri::command(async)]
pub fn set_rating(engine: Eng<'_>, ids: Vec<i64>, stars: u8) -> Res<()> {
    engine.store.set_rating(&hashes(&engine, &ids)?, stars).map_err(s)
}

/// Turns photos a quarter at a time (`quarters` > 0 clockwise) and returns their new cards. Videos are left as
/// they are. Text and look are read again from the turned picture in the background.
#[tauri::command]
pub async fn rotate(app: AppHandle, engine: Eng<'_>, ids: Vec<i64>, quarters: i8) -> Res<Vec<Card>> {
    let e = engine.inner().clone();
    let cards = blocking({
        let e = e.clone();
        move || {
            let rows: Vec<ImageRow> = ids.iter().filter_map(|&id| e.store.image(ImageId(id)).transpose()).collect::<Result<_, _>>().map_err(s)?;
            let rows: Vec<ImageRow> = rows.into_iter().filter(|r| !opal_core::library::is_video(&r.abs_path)).collect();
            e.store.turn(&rows.iter().map(|r| r.file.content_hash.clone()).collect::<Vec<_>>(), quarters).map_err(s)?;
            let mut out = Vec::with_capacity(rows.len());
            for r in rows {
                if let Some(r) = e.store.image(r.id).map_err(s)? {
                    out.push(card(&e, r));
                }
            }
            Ok::<_, String>(out)
        }
    })
    .await?;
    e.nudge(app);
    Ok(cards)
}

/// Moves photos' capture times by `by` seconds (Adjust Date and Time; several keep their order) and returns their
/// new cards. What a file says is kept apart, so a rescan doesn't undo it.
#[tauri::command(async)]
pub fn shift_dates(engine: Eng<'_>, ids: Vec<i64>, by: i64) -> Res<Vec<Card>> {
    engine.store.shift_dates(&hashes(&engine, &ids)?, by).map_err(s)?;
    let rows = ids.iter().filter_map(|&id| engine.store.image(ImageId(id)).transpose());
    rows.map(|r| r.map(|r| card(&engine, r)).map_err(s)).collect()
}

/// Sets where photos were taken (`None`: no location) and returns where each was before, for Undo.
#[tauri::command(async)]
pub fn set_places(engine: Eng<'_>, items: Vec<(i64, Option<[f64; 2]>)>) -> Res<Vec<(i64, Option<[f64; 2]>)>> {
    let ids: Vec<i64> = items.iter().map(|i| i.0).collect();
    let hs = hashes(&engine, &ids)?;
    if hs.len() != items.len() {
        return Err("A photo is no longer in the library.".into());
    }
    let valid = |[lat, lon]: [f64; 2]| (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon);
    if items.iter().any(|i| i.1.is_some_and(|a| !valid(a))) {
        return Err("That place is outside the map.".into());
    }
    let set: Vec<_> = hs.into_iter().zip(&items).map(|(h, i)| (h, i.1.map(|[a, b]| (a, b)))).collect();
    let before = engine.store.set_places(&set).map_err(s)?;
    Ok(ids.into_iter().zip(before.into_iter().map(|b| b.map(|(a, b)| [a, b]))).collect())
}

/// Cities to choose from while typing a place, most populous first.
#[tauri::command]
pub fn find_places(query: String) -> Vec<opal_core::geo::Spot> {
    opal_core::geo::search(&query, 8)
}

/// Crops a photo to `crop` (`[x, y, w, h]`, fractions of the turned picture), or shows it whole with `None`;
/// returns its new card. Text and look are read again from the cropped picture in the background.
#[tauri::command]
pub async fn set_crop(app: AppHandle, engine: Eng<'_>, id: i64, crop: Option<[f32; 4]>) -> Res<Card> {
    let crop = match crop {
        Some([x, y, w, h]) => {
            let fits = [x, y, w, h].iter().all(|v| v.is_finite()) && x >= 0.0 && y >= 0.0 && w >= 0.01 && h >= 0.01 && x + w <= 1.001 && y + h <= 1.001;
            if !fits {
                return Err("That crop is outside the photo".into());
            }
            // Within a hair of the whole picture is no crop at all.
            (x > 0.002 || y > 0.002 || w < 0.998 || h < 0.998).then_some([x, y, w.min(1.0 - x), h.min(1.0 - y)])
        }
        None => None,
    };
    let e = engine.inner().clone();
    let card = blocking({
        let e = e.clone();
        move || {
            let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
            e.store.set_crop(std::slice::from_ref(&row.file.content_hash), crop).map_err(s)?;
            let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
            Ok::<_, String>(card(&e, row))
        }
    })
    .await?;
    e.nudge(app);
    Ok(card)
}

/// Sets a photo's light and color (`[light, contrast, color, warmth]`, each −1 to 1); returns its new card.
#[tauri::command]
pub async fn set_adjust(engine: Eng<'_>, id: i64, adjust: [f32; 4]) -> Res<Card> {
    if !adjust.iter().all(|v| v.is_finite()) {
        return Err("Those adjustments are not numbers".into());
    }
    // Slider rest positions within a hair of zero are zero.
    let adjust = adjust.map(|v| if v.abs() < 0.005 { 0.0 } else { v.clamp(-1.0, 1.0) });
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        e.store.set_adjust(std::slice::from_ref(&row.file.content_hash), adjust).map_err(s)?;
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        Ok(card(&e, row))
    })
    .await
}

/// What Auto would set for a photo's light and color, read from its unedited thumbnail (the photo itself when
/// there is none yet). Nothing is saved: the editor shows it, and Done keeps it.
#[tauri::command]
pub async fn auto_adjust(engine: Eng<'_>, id: i64) -> Res<[f32; 4]> {
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        let thumb = opal_core::library::thumbnail_path(&e.thumbs, &row.file.content_hash);
        let img = opal_core::library::decode::open(&thumb).or_else(|_| opal_core::library::decode::open_max(&row.abs_path, 512).map_err(s)).map_err(s)?;
        Ok(opal_core::library::adjust::auto(&img))
    })
    .await
}

#[tauri::command(async)]
pub fn set_flag(engine: Eng<'_>, ids: Vec<i64>, flag: opal_core::store::Flag) -> Res<()> {
    engine.store.set_flag(&hashes(&engine, &ids)?, flag).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDto {
    id: i64,
    name: String,
    count: usize,
    cover: Option<String>,
}

#[tauri::command(async)]
pub fn albums(engine: Eng<'_>) -> Res<Vec<AlbumDto>> {
    Ok(engine
        .store
        .albums()
        .map_err(s)?
        .into_iter()
        .map(|a| AlbumDto {
            id: a.id,
            name: a.name,
            count: a.count,
            cover: a.cover.map(|h| thumbnail_path(&engine.thumbs, &h).to_string_lossy().into_owned()),
        })
        .collect())
}

#[tauri::command(async)]
pub fn create_album(engine: Eng<'_>, name: String) -> Res<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Album name can't be empty".into());
    }
    engine.store.create_album(name).map_err(s)
}

/// A Google Photos album found in a Takeout folder, not yet an album here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeoutAlbum {
    title: String,
    count: usize,
}

/// Google Photos albums under the library's folders (Takeout marks them with a `metadata.json`), with the photos of
/// each that are in the library, as content hashes; those named like an album here already are left out.
fn takeout_albums_of(engine: &Engine) -> opal_core::error::Result<Vec<(String, Vec<ContentHash>)>> {
    let have: std::collections::HashSet<String> = engine.store.albums()?.into_iter().map(|a| a.name.to_lowercase()).collect();
    let mut out = Vec::new();
    for src in engine.store.list_sources()?.into_iter().filter(|s| s.enabled && s.online) {
        for (title, files) in opal_core::library::takeout::albums(&src.path) {
            if have.contains(&title.to_lowercase()) {
                continue;
            }
            let mut hs = Vec::new();
            for f in files {
                let Ok(rel) = f.strip_prefix(&src.path) else { continue };
                // As the scan names them: components joined with '/', on Windows too.
                let rel = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
                if let Some((_, _, h, _)) = engine.store.known_file(&src.id, &rel)? {
                    hs.push(h);
                }
            }
            if !hs.is_empty() {
                out.push((title, hs));
            }
        }
    }
    Ok(out)
}

#[tauri::command(async)]
pub fn takeout_albums(engine: Eng<'_>) -> Res<Vec<TakeoutAlbum>> {
    Ok(takeout_albums_of(&engine).map_err(s)?.into_iter().map(|(title, hs)| TakeoutAlbum { title, count: hs.len() }).collect())
}

/// Makes the Takeout albums named `titles`; returns how many were made.
#[tauri::command(async)]
pub fn make_takeout_albums(engine: Eng<'_>, titles: Vec<String>) -> Res<usize> {
    let mut made = 0;
    for (title, hs) in takeout_albums_of(&engine).map_err(s)?.into_iter().filter(|(t, _)| titles.contains(t)) {
        let id = engine.store.create_album(&title).map_err(s)?;
        engine.store.add_to_album(id, &hs).map_err(s)?;
        made += 1;
    }
    Ok(made)
}

#[tauri::command(async)]
pub fn rename_album(engine: Eng<'_>, id: i64, name: String) -> Res<()> {
    if name.trim().is_empty() {
        return Err("Album name can't be empty".into());
    }
    engine.store.rename_album(id, &name).map_err(s)
}

#[tauri::command(async)]
pub fn delete_album(engine: Eng<'_>, id: i64) -> Res<()> {
    engine.store.delete_album(id).map_err(s)
}

/// Adds every tag to every image (comma-separated input is split by the app).
#[tauri::command(async)]
pub fn add_tags(engine: Eng<'_>, ids: Vec<i64>, tags: Vec<String>) -> Res<Vec<TagAdded>> {
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    let found = known(&engine, &ids)?;
    let hs: Vec<ContentHash> = found.iter().map(|f| f.1.clone()).collect();
    let added = engine.store.add_tags(&hs, &tags).map_err(s)?;
    Ok(added.into_iter().map(|(tag, new)| TagAdded { tag, ids: ids_with(&found, &new) }).collect())
}

/// A tag and the photos that got it (they didn't have it before): what Undo takes back.
#[derive(Serialize)]
pub struct TagAdded {
    tag: String,
    ids: Vec<i64>,
}

/// The ids among `photos` whose content is in `of`.
fn ids_with(photos: &[(i64, ContentHash)], of: &[ContentHash]) -> Vec<i64> {
    let of: HashSet<&ContentHash> = of.iter().collect();
    photos.iter().filter(|(_, h)| of.contains(h)).map(|(i, _)| *i).collect()
}

#[tauri::command(async)]
pub fn remove_tag(engine: Eng<'_>, ids: Vec<i64>, tag: String) -> Res<()> {
    engine.store.remove_tag(&hashes(&engine, &ids)?, &tag).map_err(s)
}

#[derive(Serialize)]
pub struct ImportDto {
    copied: usize,
    already: usize,
    /// "file: why" for each file that could not be copied.
    failed: Vec<String>,
    /// The user stopped it; what was copied stays.
    stopped: bool,
    /// The import in the sidebar's Imports, when it brought anything in.
    import: Option<i64>,
}

/// Where imports copy to: a folder path, saved by `set_import_target`.
const SETTING_IMPORT_TO: &str = "import_to";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTarget {
    path: String,
    /// "Pictures ▸ Opal": the path from the home folder.
    label: String,
    /// False until the user has imported once or chosen a folder: `path` is then the suggestion.
    chosen: bool,
    online: bool,
}

fn target_label(app: &AppHandle, p: &Path) -> String {
    let rel = app.path().home_dir().ok().and_then(|h| p.strip_prefix(h).ok().map(Path::to_path_buf));
    match rel {
        Some(r) if !r.as_os_str().is_empty() => r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ▸ "),
        _ => p.display().to_string(),
    }
}

/// Where imports go: the chosen folder, else the suggestion, Pictures ▸ Opal.
#[tauri::command(async)]
pub fn import_target(app: AppHandle, engine: Eng<'_>) -> Res<ImportTarget> {
    let chosen = engine.store.setting(SETTING_IMPORT_TO).map_err(s)?.map(std::path::PathBuf::from);
    let path = match &chosen {
        Some(p) => p.clone(),
        None => app.path().picture_dir().map_err(s)?.join("Opal"),
    };
    Ok(ImportTarget { label: target_label(&app, &path), online: chosen.is_none() || path.is_dir(), chosen: chosen.is_some(), path: path.to_string_lossy().into_owned() })
}

/// Makes `path` the import folder: creates it, and adds it to the library unless a library folder holds it.
#[tauri::command(async)]
pub fn set_import_target(app: AppHandle, engine: Eng<'_>, path: String) -> Res<ImportTarget> {
    let p = std::path::PathBuf::from(&path);
    let made = !p.exists();
    std::fs::create_dir_all(&p).map_err(|e| format!("Couldn't make {}: {e}", p.display()))?;
    if import_source(&engine, &p)?.is_none() {
        if let Err(why) = add_source(app.clone(), engine.clone(), path.clone()) {
            if made {
                let _ = std::fs::remove_dir(&p);
            }
            return Err(why);
        }
    }
    #[cfg(target_os = "macos")]
    crate::bookmarks::remember(&app.path().app_data_dir().map_err(s)?, &p);
    engine.store.set_setting(SETTING_IMPORT_TO, &path).map_err(s)?;
    import_target(app, engine)
}

/// The library folder that holds `p` (it, or one it's inside).
fn import_source(e: &Engine, p: &Path) -> Res<Option<SourceId>> {
    let canonical = |x: &Path| x.canonicalize().unwrap_or_else(|_| x.to_path_buf());
    let p = canonical(p);
    Ok(e.store.list_sources().map_err(s)?.into_iter().find(|x| p.starts_with(canonical(&x.path))).map(|x| x.id))
}

/// The import folder and the library folder it's in, ready to copy into.
fn import_dest(e: &Engine) -> Res<(SourceId, std::path::PathBuf)> {
    let to = std::path::PathBuf::from(e.store.setting(SETTING_IMPORT_TO).map_err(s)?.ok_or("Choose where imports go first")?);
    if !to.is_dir() {
        return Err(format!("{} is not available. Connect it, or choose another folder for imports.", to.display()));
    }
    let source = import_source(e, &to)?.ok_or_else(|| format!("{} is no longer in Opal. Choose a folder for imports.", to.display()))?;
    Ok((source, to))
}

/// Takes the one import slot, or says an import is running.
fn claim_import(e: &Arc<Engine>) -> Res<(opal_core::library::CancelToken, ImportSlot)> {
    let mut slot = e.import.lock().unwrap_or_else(|p| p.into_inner());
    if slot.is_some() {
        return Err("An import is already running".into());
    }
    let c = opal_core::library::CancelToken::new();
    *slot = Some(c.clone());
    Ok((c, ImportSlot(e.clone())))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ImportFrom {
    Folder { path: String },
    Phone { id: String },
    Photos,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Survey {
    count: usize,
    bytes: Option<u64>,
    /// How many an earlier import already brought in, when that can be told before copying.
    already: Option<usize>,
    /// Free space where the import goes.
    free: Option<u64>,
}

/// What an import would copy, before it copies: for the Import sheet.
#[tauri::command]
pub async fn survey_import(app: AppHandle, engine: Eng<'_>, from: ImportFrom) -> Res<Survey> {
    let e = engine.inner().clone();
    let target = import_target(app.clone(), engine)?;
    blocking(move || {
        // The suggested folder doesn't exist yet: its disk is its parent's.
        let to = std::path::PathBuf::from(&target.path);
        let free = opal_core::library::free_space(to.ancestors().find(|a| a.is_dir()).unwrap_or(&to));
        let (count, bytes, already) = match from {
            ImportFrom::Folder { path } => {
                let (n, b) = opal_core::library::survey(Path::new(&path));
                (n, Some(b), None)
            }
            ImportFrom::Phone { id } => {
                let known: std::collections::HashSet<String> = e.store.photos_imported().map_err(s)?.into_keys().filter(|k| k.starts_with("phone:")).collect();
                crate::phone::survey(&app, &id, &known, &opal_core::library::CancelToken::new())?
            }
            ImportFrom::Photos => photos_survey(&e)?,
        };
        Ok(Survey { count, bytes, already, free })
    })
    .await
}

#[cfg(target_os = "macos")]
fn photos_survey(e: &Engine) -> Res<(usize, Option<u64>, Option<usize>)> {
    crate::photokit::authorize()?;
    let all = crate::photokit::assets();
    let total = unsafe { all.count() };
    // What's in Photos now that an earlier import brought in (photos deleted from Photos since don't count).
    let known = e.store.photos_imported().map_err(s)?;
    let already = (0..total)
        .filter(|&i| {
            objc2::rc::autoreleasepool(|_| {
                // SAFETY: i is below the fetch result's count.
                let asset = unsafe { all.objectAtIndex(i) };
                known.contains_key(&crate::photokit::id(&asset))
            })
        })
        .count();
    Ok((total, None, Some(already)))
}

#[cfg(not(target_os = "macos"))]
fn photos_survey(_: &Engine) -> Res<(usize, Option<u64>, Option<usize>)> {
    Err("Importing from Photos is for the Mac".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatch {
    id: i64,
    kind: String,
    name: String,
    at: i64,
    count: usize,
    /// One of its photos, for Show in Finder.
    path: Option<String>,
    /// How many files Remove Import would move to the Trash; None for imports from before this history, which
    /// can only be taken off the list.
    removable: Option<usize>,
}

/// The import history, newest first.
#[tauri::command(async)]
pub fn imports(engine: Eng<'_>) -> Res<Vec<ImportBatch>> {
    let rows = engine.store.imports().map_err(s)?;
    rows.into_iter()
        .map(|r| {
            let files = engine.store.import_files(r.id).map_err(s)?;
            let path = files.first().map(|(_, p)| p.to_string_lossy().into_owned());
            let removable = r.folder.is_some().then_some(files.len());
            Ok(ImportBatch { id: r.id, kind: r.kind, name: r.name, at: r.at, count: r.count, path, removable })
        })
        .collect()
}

#[tauri::command(async)]
pub fn rename_import(engine: Eng<'_>, id: i64, name: String) -> Res<()> {
    if name.trim().is_empty() {
        return Err("Give the import a name".into());
    }
    engine.store.rename_import(id, &name).map_err(s)
}

/// Moves the copies an import made to the Trash (the phone, Photos or card keeps its originals), and forgets
/// the import, so importing again brings those photos back. Returns how many files went. An import from before
/// this history is only taken off the list (`import_files` is empty for it).
#[tauri::command]
pub async fn remove_import(app: AppHandle, engine: Eng<'_>, id: i64) -> Res<usize> {
    let e = engine.inner().clone();
    let moved = blocking(move || {
        let files = e.store.import_files(id).map_err(s)?;
        let paths: Vec<_> = files.iter().map(|(_, p)| p.clone()).filter(|p| p.exists()).collect();
        move_to_trash(&paths)?;
        e.store.mark_gone(&files.iter().map(|(i, _)| i.clone()).collect::<Vec<_>>()).map_err(s)?;
        e.store.forget_import(id).map_err(s)?;
        tracing::info!(files = paths.len(), "removed an import");
        Ok(paths.len())
    })
    .await?;
    engine.start_index(app);
    Ok(moved)
}

/// Moves files to the system Trash (Recycle Bin on Windows).
fn move_to_trash(paths: &[std::path::PathBuf]) -> Res<()> {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))] // only macOS changes the delete method
    let mut trash = trash::TrashContext::default();
    // Finder automation (the crate's default) needs an Apple Events permission prompt and entitlement.
    #[cfg(target_os = "macos")]
    trash::macos::TrashContextExtMacos::set_delete_method(&mut trash, trash::macos::DeleteMethod::NsFileManager);
    trash.delete_all(paths).map_err(s)
}

/// Clears the running import when the import ends, however it ends.
struct ImportSlot(Arc<Engine>);

impl Drop for ImportSlot {
    fn drop(&mut self) {
        *self.0.import.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// Stops the running import after the file it is copying.
#[tauri::command]
pub fn cancel_import(engine: Eng<'_>) {
    if let Some(c) = engine.import.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        c.cancel();
    }
}

/// Copies new photos and videos from `from` (a camera card, any folder) into the import folder, by day; emits
/// `import-progress` (`[done, total]`) along the way, then indexes what came in. Recorded in Imports.
#[tauri::command]
pub async fn import_folder(app: AppHandle, engine: Eng<'_>, from: String) -> Res<ImportDto> {
    let e = engine.inner().clone();
    let (source, to) = import_dest(&e)?;
    let from = std::path::PathBuf::from(from);
    let canonical = |x: &Path| x.canonicalize().unwrap_or_else(|_| x.to_path_buf());
    if canonical(&from).starts_with(canonical(&to)) || canonical(&to).starts_with(canonical(&from)) {
        return Err("That folder is where imports go. Choose a card or another folder.".into());
    }
    let (cancel, _slot) = claim_import(&e)?;
    let (kind, name) = opal_core::library::import_label(&from);
    let batch = e.store.begin_import(kind, &name, &source, &to).map_err(s)?;
    let report = blocking({
        let (e, app) = (e.clone(), app.clone());
        move || {
            let step = std::sync::atomic::AtomicUsize::new(0);
            let progress = |done: usize, total: usize| {
                // About a hundred updates for any size of import.
                let at = done * 100 / total.max(1);
                if done == total || at > step.swap(at, std::sync::atomic::Ordering::Relaxed) {
                    let _ = tauri::Emitter::emit(&app, "import-progress", (done, total));
                }
            };
            let r = opal_core::library::import(&e.store, &from, &to, &cancel, &progress).map_err(s);
            if let Ok(r) = &r {
                e.store.add_import_items(batch, &r.hashes).map_err(s)?;
            }
            r
        }
    })
    .await;
    let import = e.store.finish_import(batch).map_err(s)?.then_some(batch);
    let report = report?;
    if report.copied > 0 {
        e.nudge(app);
    }
    let failed = report.failed.into_iter().map(|(p, why)| format!("{}: {why}", p.display())).collect();
    Ok(ImportDto { copied: report.copied, already: report.already, failed, stopped: report.stopped, import })
}

/// Phones and cameras connected over USB that Import can copy from.
#[tauri::command]
pub async fn phones(app: AppHandle) -> Res<Vec<crate::phone::Phone>> {
    blocking(move || crate::phone::list(&app)).await
}

/// Files a staged batch (phone or Photos) like a camera card: remembers what each item was (by its key, so
/// importing again skips it), records what came in under the import, then clears the staging folder.
fn file_staged(e: &Engine, stage: &Path, to: &Path, batch_id: i64, staged: &mut Vec<(String, ContentHash, std::path::PathBuf)>, dto: &mut ImportDto) -> Res<()> {
    let r = opal_core::library::import(&e.store, stage, to, &opal_core::library::CancelToken::new(), &|_, _| {}).map_err(s)?;
    let failed: std::collections::HashSet<_> = r.failed.iter().map(|(p, _)| p.clone()).collect();
    let done: Vec<_> = staged.drain(..).filter(|(_, _, p)| !failed.contains(p)).map(|(k, h, _)| (k, h)).collect();
    e.store.remember_photos_imported(&done).map_err(s)?;
    e.store.add_import_items(batch_id, &r.hashes).map_err(s)?;
    dto.copied += r.copied;
    dto.already += r.already;
    dto.failed.extend(r.failed.into_iter().map(|(p, why)| format!("{}: {why}", p.file_name().unwrap_or_default().to_string_lossy())));
    let _ = std::fs::remove_dir_all(stage);
    Ok(())
}

/// Copies a connected phone's photos and videos into the library folder `source`: staged in the cache in
/// batches, each imported like a camera card (by day, skipping what's already in the library, Live Photos
/// together). Files an earlier phone import brought in are skipped before copying. Emits `import-progress`.
#[tauri::command]
pub async fn import_phone(app: AppHandle, engine: Eng<'_>, id: String, name: String) -> Res<ImportDto> {
    let e = engine.inner().clone();
    let (source, to) = import_dest(&e)?;
    let (cancel, _slot) = claim_import(&e)?;
    let batch_id = e.store.begin_import("phone", &name, &source, &to).map_err(s)?;
    let report = blocking({
        let (e, app) = (e.clone(), app.clone());
        move || {
            let stage = e.display.parent().unwrap_or(&e.display).join("phone-import");
            let _ = std::fs::remove_dir_all(&stage);
            std::fs::create_dir_all(&stage).map_err(s)?;
            let emit = |done: usize, total: usize| {
                let _ = tauri::Emitter::emit(&app, "import-progress", (done, total));
            };
            let known: std::collections::HashSet<String> = e.store.photos_imported().map_err(s)?.into_keys().filter(|k| k.starts_with("phone:")).collect();
            let mut dto = ImportDto { copied: 0, already: 0, failed: Vec::new(), stopped: false, import: None };
            // Each batch: remember what each file is, file them all, forget the staging copies.
            let mut file = |batch: Vec<crate::phone::Staged>| -> Res<()> {
                let mut staged: Vec<(String, ContentHash, std::path::PathBuf)> = batch.into_iter().filter_map(|x| Some((x.key?, ContentHash::from_file(&x.path).ok()?, x.path))).collect();
                file_staged(&e, &stage, &to, batch_id, &mut staged, &mut dto)?;
                std::fs::create_dir_all(&stage).map_err(s)
            };
            let copied = crate::phone::download(&app, &id, &stage, &cancel, &emit, &known, &mut file);
            // What came across before a stop or failure is still filed.
            let leftover = file(Vec::new());
            let _ = std::fs::remove_dir_all(&stage);
            leftover?;
            dto.stopped = cancel.is_cancelled();
            match copied {
                Ok(skipped) => dto.already += skipped,
                Err(_) if dto.stopped => {}
                Err(why) if dto.copied == 0 && dto.already == 0 => return Err(why),
                Err(why) => dto.failed.push(why),
            }
            Ok::<_, String>(dto)
        }
    })
    .await;
    let kept = e.store.finish_import(batch_id).map_err(s)?;
    let mut report = report?;
    report.import = kept.then_some(batch_id);
    if report.copied > 0 {
        e.nudge(app);
    }
    Ok(report)
}

/// Copies the Apple Photos library into the library folder `source` (Mac): originals from PhotoKit, downloaded
/// from iCloud as needed, in batches of 100 staged in the cache and imported like a camera card (so what's already
/// in the library is skipped); then its favorites and albums. Emits `import-progress` over the photos.
#[tauri::command]
pub async fn import_photos_library(app: AppHandle, engine: Eng<'_>) -> Res<ImportDto> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, engine);
        Err("Importing from Photos is for the Mac".into())
    }
    #[cfg(target_os = "macos")]
    {
        use std::collections::HashMap;
        let e = engine.inner().clone();
        let (source, to) = import_dest(&e)?;
        let (cancel, _slot) = claim_import(&e)?;
        let batch_id = e.store.begin_import("photos", "Photos Library", &source, &to).map_err(s)?;
        let report = blocking({
            let (e, app) = (e.clone(), app.clone());
            move || {
                crate::photokit::authorize()?;
                let stage = e.display.parent().unwrap_or(&e.display).join("photos-import");
                let _ = std::fs::remove_dir_all(&stage);
                let all = crate::photokit::assets();
                let total = unsafe { all.count() };
                let mut dto = ImportDto { copied: 0, already: 0, failed: Vec::new(), stopped: false, import: None };
                // What earlier runs brought in is skipped before downloading anything.
                let mut by_id = e.store.photos_imported().map_err(s)?;
                let mut favorites = Vec::new();
                // A batch is staged, imported like a camera card, then deleted: at most 100 items or 2 GB at a time.
                let mut batch: Vec<(String, ContentHash, std::path::PathBuf)> = Vec::new();
                let mut bytes = 0u64;
                let flush = |batch: &mut Vec<(String, ContentHash, std::path::PathBuf)>, dto: &mut ImportDto| if batch.is_empty() { Ok(()) } else { file_staged(&e, &stage, &to, batch_id, batch, dto) };
                for i in 0..total {
                    if cancel.is_cancelled() {
                        dto.stopped = true;
                        break;
                    }
                    objc2::rc::autoreleasepool(|_| {
                        let asset = unsafe { all.objectAtIndex(i) };
                        if by_id.contains_key(&crate::photokit::id(&asset)) {
                            return;
                        }
                        match crate::photokit::export(&asset, &stage.join(i.to_string()), &|| cancel.is_cancelled()) {
                            Ok(x) => {
                                if let Some(h) = x.files.first().and_then(|f| ContentHash::from_file(f).ok()) {
                                    if x.favorite {
                                        favorites.push(h.clone());
                                    }
                                    bytes += x.files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>();
                                    by_id.insert(x.id.clone(), h.clone());
                                    batch.push((x.id, h, x.files[0].clone()));
                                }
                            }
                            Err(_) if cancel.is_cancelled() => {}
                            Err(why) => dto.failed.push(format!("Photo {} of {total}: {why}", i + 1)),
                        }
                    });
                    let _ = tauri::Emitter::emit(&app, "import-progress", (i + 1, total));
                    if batch.len() >= 100 || bytes >= 2 << 30 {
                        flush(&mut batch, &mut dto)?;
                        bytes = 0;
                    }
                }
                flush(&mut batch, &mut dto)?;
                let _ = std::fs::remove_dir_all(&stage);
                // Favorites and albums, by content: they apply as soon as the scan reaches the files.
                e.store.set_favorite(&favorites, true).map_err(s)?;
                let mut have: HashMap<String, i64> = e.store.albums().map_err(s)?.into_iter().map(|a| (a.name.to_lowercase(), a.id)).collect();
                for (title, ids) in crate::photokit::albums() {
                    let hs: Vec<ContentHash> = ids.iter().filter_map(|id| by_id.get(id).cloned()).collect();
                    if hs.is_empty() {
                        continue;
                    }
                    let id = match have.get(&title.to_lowercase()) {
                        Some(&id) => id,
                        None => {
                            let id = e.store.create_album(&title).map_err(s)?;
                            // It came with this import: removing the import takes it along.
                            e.store.tag_album_import(id, batch_id).map_err(s)?;
                            id
                        }
                    };
                    have.insert(title.to_lowercase(), id);
                    e.store.add_to_album(id, &hs).map_err(s)?;
                }
                Ok::<_, String>(dto)
            }
        })
        .await;
        let kept = e.store.finish_import(batch_id).map_err(s)?;
        let mut report = report?;
        report.import = kept.then_some(batch_id);
        if report.copied > 0 {
            e.nudge(app);
        }
        Ok(report)
    }
}

/// Videos, screenshots and RAW files: how many of each the library holds (none-held types left out).
#[tauri::command]
pub async fn media_types(engine: Eng<'_>) -> Res<Vec<(opal_core::search::Kind, usize)>> {
    let e = engine.inner().clone();
    blocking(move || opal_core::search::kind_counts(&e.store).map_err(s)).await
}

/// Every tag and how many photos carry it.
#[tauri::command(async)]
pub fn all_tags(engine: Eng<'_>) -> Res<Vec<(String, usize)>> {
    engine.store.all_tags().map_err(s)
}

#[tauri::command(async)]
pub fn smart_albums(engine: Eng<'_>) -> Res<Vec<opal_core::store::SmartAlbum>> {
    engine.store.smart_albums().map_err(s)
}

/// Saves `query` as a smart album.
#[tauri::command(async)]
pub fn create_smart_album(engine: Eng<'_>, name: String, query: String) -> Res<i64> {
    if name.trim().is_empty() || query.trim().is_empty() {
        return Err("A smart album needs a name and a search".into());
    }
    engine.store.create_smart_album(&name, &query).map_err(s)
}

#[tauri::command(async)]
pub fn rename_smart_album(engine: Eng<'_>, id: i64, name: String) -> Res<()> {
    if name.trim().is_empty() {
        return Err("Album name can't be empty".into());
    }
    engine.store.rename_smart_album(id, &name).map_err(s)
}

#[tauri::command(async)]
pub fn delete_smart_album(engine: Eng<'_>, id: i64) -> Res<()> {
    engine.store.delete_smart_album(id).map_err(s)
}

#[tauri::command(async)]
/// Returns the photos that weren't in the album yet: what Undo takes back.
pub fn add_to_album(engine: Eng<'_>, album: i64, ids: Vec<i64>) -> Res<Vec<i64>> {
    let found = known(&engine, &ids)?;
    let hs: Vec<ContentHash> = found.iter().map(|f| f.1.clone()).collect();
    let new = engine.store.add_to_album(album, &hs).map_err(s)?;
    Ok(ids_with(&found, &new))
}

#[tauri::command(async)]
pub fn remove_from_album(engine: Eng<'_>, album: i64, ids: Vec<i64>) -> Res<()> {
    engine.store.remove_from_album(album, &hashes(&engine, &ids)?).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    cards: Vec<Card>,
    /// Words the user pinned with quotes or `+`, for highlighting.
    exact: Vec<String>,
    /// Filters read from plain language ("last summer", "videos"), shown as removable chips.
    understood: Vec<opal_core::search::Understood>,
    /// Nothing matched strongly: these are only the closest there is.
    closest: bool,
    elapsed_ms: u64,
}

#[tauri::command]
pub async fn search(engine: Eng<'_>, query: String, limit: usize) -> Res<SearchResult> {
    let e = engine.inner().clone();
    blocking(move || {
        let start = std::time::Instant::now();
        let plan = opal_core::search::parse_knowing(&query, &e.store.person_names().map_err(s)?);
        // Filters alone ("videos from 2019") need no models, so they work before the download too.
        let hits = if plan.mode == SearchMode::FilterOnly {
            filter_only(&e.store, &plan, limit * 2).map_err(s)?
        } else {
            let m = e.search_models()?;
            let se = SearchEngine { store: &e.store, text: m.text.as_ref(), image_text: m.image_text.as_ref(), tuning: &m.tuning };
            se.search(&plan, limit * 2).map_err(s)?
        };
        let mut seen = HashSet::new();
        let mut cards = Vec::new();
        for h in hits {
            if cards.len() == limit || !seen.insert(h.content_hash.clone()) {
                continue;
            }
            let Some(row) = e.store.image(h.image_id).map_err(s)? else { continue };
            let mut c = card(&e, row);
            if let Some(t) = h.at {
                // The tile shows the moment that matched, made once beside the thumbnails.
                let frame = e.thumbs.join(format!("{}@{:.1}.jpg", h.content_hash.0, t));
                if frame.exists() || opal_core::library::decode::video_frame_at(std::path::Path::new(&c.path), t, Some(512)).ok().and_then(|f| f.to_rgb8().save(&frame).ok()).is_some() {
                    c.thumb = frame.to_string_lossy().into_owned();
                }
                c.at = Some(t);
            }
            c.weak = !h.strong;
            let k = &h.kinds;
            c.matched = [(k.exact || k.fts, "words"), (k.text_vec, "meaning"), (k.image_vec, "look"), (k.mood, "mood")]
                .into_iter()
                .filter_map(|(on, l)| on.then_some(l))
                .collect();
            cards.push(c);
        }
        let mut exact = plan.exact_phrases.clone();
        exact.extend(plan.include_words.iter().cloned());
        let closest = !cards.is_empty() && cards.iter().all(|c| c.weak);
        Ok(SearchResult { cards, closest, exact, understood: plan.understood.clone(), elapsed_ms: start.elapsed().as_millis() as u64 })
    })
    .await
}

/// Images most like `id` by look and meaning, from stored vectors (no model load).
#[tauri::command]
pub async fn similar(engine: Eng<'_>, id: i64, limit: usize) -> Res<Vec<Card>> {
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        let cfg = e.config();
        let hits = similar_to(&e.store, &cfg.text_model_id(), &cfg.image_model_id(), &row.file.content_hash, limit).map_err(s)?;
        let mut cards = Vec::with_capacity(hits.len());
        for (h, _) in hits {
            if let Some(r) = e.store.images_for_hash(&h).map_err(s)?.into_iter().next() {
                cards.push(card(&e, r));
            }
        }
        Ok(cards)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    card: Card,
    text: String,
    source: String,
    size: u64,
    copies: Vec<String>,
    albums: Vec<i64>,
    tags: Vec<String>,
    /// The people in it, left to right (unnamed ones too), each once.
    people: Vec<PersonRef>,
    /// Camera, exposure and place, when the file carries them.
    facts: Option<opal_core::library::meta::Facts>,
    /// "Paris, France", from the place in `facts`.
    place: Option<String>,
    /// The user's note, "" when none.
    note: String,
    /// The import that brought it in.
    imported: Option<Imported>,
}

#[derive(Serialize)]
pub struct Imported {
    name: String,
    at: i64,
    kind: String,
}

#[tauri::command]
pub async fn image_detail(engine: Eng<'_>, id: i64) -> Res<Detail> {
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        let text = e.store.ocr_text(&row.file.content_hash).map_err(s)?.unwrap_or_default();
        let copies = e.store.images_for_hash(&row.file.content_hash).map_err(s)?;
        let source = e.store.list_sources().map_err(s)?.into_iter().find(|x| x.id == row.file.source_id).map(|x| x.name).unwrap_or_default();
        let size = row.file.size;
        let albums = e.store.albums_for(&row.file.content_hash).map_err(s)?;
        let facts = e.store.facts(&row.file.content_hash).map_err(s)?;
        let tags = e.store.tags_for(&row.file.content_hash).map_err(s)?;
        let note = e.store.note(&row.file.content_hash).map_err(s)?.unwrap_or_default();
        let imported = e.store.import_of(&row.file.content_hash).map_err(s)?.map(|(name, at, kind)| Imported { name, at, kind });
        let mut people: Vec<PersonRef> = Vec::new();
        for f in e.store.faces_in(&row.file.content_hash).map_err(s)?.into_iter().filter(|f| !f.hidden) {
            if let Some(id) = f.person.filter(|p| !people.iter().any(|q| q.id == *p)) {
                people.push(PersonRef { id, name: f.name });
            }
        }
        let place = facts.as_ref().and_then(|f| opal_core::geo::nearest(f.lat?, f.lon?)).map(|p| format!("{}, {}", p.city, p.country));
        Ok(Detail {
            imported,
            note,
            tags,
            people,
            facts,
            place,
            copies: copies.into_iter().filter(|c| c.id != row.id).map(|c| c.abs_path.to_string_lossy().into_owned()).collect(),
            card: card(&e, row),
            text,
            source,
            size,
            albums,
        })
    })
    .await
}

/// Where each line of text sits on the photo, for selecting text in the viewer. Older photos are read once here.
#[tauri::command]
pub async fn text_lines(engine: Eng<'_>, id: i64) -> Res<Vec<opal_core::ocr::TextLine>> {
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        let ocr = opal_core::ocr::native_ocr(e.builtin_dir()).map_err(s)?;
        opal_core::ocr::lines_for(&e.store, ocr.as_ref(), &row.file.content_hash, &row.abs_path).map_err(s)
    })
    .await
}

/// Longest edge of the JPEG copies made for viewing RAW (and HEIC/TIFF on Windows): sharp on a 5K display.
const DISPLAY_EDGE: u32 = 4096;

/// A path the web view can show for `id` at full size: the original, or a JPEG copy made on first use. With
/// `whole`, an edited photo is shown turned but not cropped (for changing the crop). With `raw`, the RAW a camera
/// wrote beside this JPEG, as it came out of the camera.
#[tauri::command]
pub async fn display_image(engine: Eng<'_>, id: i64, whole: Option<bool>, raw: Option<bool>) -> Res<String> {
    let e = engine.inner().clone();
    blocking(move || {
        let row = e.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
        if raw == Some(true) {
            let raw = row.raw.ok_or("This photo has no RAW beside it")?;
            // shortcut: the copy is keyed by the RAW's path, so a RAW rewritten in place keeps its old copy until the cache is cleared.
            let key = ContentHash::from_bytes(raw.to_string_lossy().as_bytes());
            let out = opal_core::library::ensure_display(&e.display, &key, &raw, DISPLAY_EDGE).map_err(s)?;
            return Ok(out.to_string_lossy().into_owned());
        }
        // Whole: turned only, for editing (the editors show their own crop and light over it).
        let edit = if whole == Some(true) { opal_core::store::Edit { crop: None, adjust: [0.0; 4], ..row.edit } } else { row.edit };
        if !edit.is_none() {
            let out = opal_core::library::ensure_edited(&e.display, &row.file.content_hash, &row.abs_path, edit, DISPLAY_EDGE, false).map_err(s)?;
            return Ok(out.to_string_lossy().into_owned());
        }
        if opal_core::library::decode::web_safe(&row.abs_path) {
            return Ok(row.abs_path.to_string_lossy().into_owned());
        }
        let out = opal_core::library::ensure_display(&e.display, &row.file.content_hash, &row.abs_path, DISPLAY_EDGE).map_err(s)?;
        Ok(out.to_string_lossy().into_owned())
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDto {
    id: String,
    name: String,
    path: String,
    online: bool,
    last_scan_at: Option<i64>,
    cloud_only: usize,
}

#[tauri::command(async)]
pub fn sources(engine: Eng<'_>) -> Res<Vec<SourceDto>> {
    Ok(engine
        .store
        .list_sources()
        .map_err(s)?
        .into_iter()
        .map(|x| SourceDto { id: x.id.0, name: x.name, path: x.path.to_string_lossy().into_owned(), online: x.online, last_scan_at: x.last_scan_at, cloud_only: x.cloud_only })
        .collect())
}

/// Folders that likely hold photos and aren't added yet, for Add Folder (sandboxed, home is the app's container,
/// so there are none and the picker is offered alone).
#[tauri::command(async)]
pub fn suggested_folders(app: AppHandle, engine: Eng<'_>) -> Res<Vec<opal_core::library::Suggested>> {
    let home = app.path().home_dir().map_err(s)?;
    let added: Vec<std::path::PathBuf> = engine.store.list_sources().map_err(s)?.into_iter().map(|x| x.path).collect();
    let onedrive = std::env::var_os("OneDrive").map(std::path::PathBuf::from);
    Ok(opal_core::library::suggested_folders(&home, onedrive.as_deref(), &added))
}

#[tauri::command(async)]
pub fn add_source(app: AppHandle, engine: Eng<'_>, path: String) -> Res<()> {
    let p = Path::new(&path);
    if !p.is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    #[cfg(target_os = "macos")]
    crate::bookmarks::remember(&app.path().app_data_dir().map_err(s)?, p);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    engine.store.add_source(&name, p).map_err(s)?;
    app.asset_protocol_scope().allow_directory(p, true).map_err(s)?;
    engine.start_index(app.clone());
    Ok(())
}

#[tauri::command(async)]
pub fn remove_source(app: AppHandle, engine: Eng<'_>, id: String) -> Res<()> {
    engine.stop_job();
    engine.store.remove_source(&SourceId(id)).map_err(s)?;
    engine.rewatch(app.clone());
    engine.start_index(app); // the other folders' indexing was stopped above; carry on with it
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    status: IndexStatus,
    images: usize,
    read: usize,
    understood: usize,
    seen: usize,
    failed: usize,
    /// Hidden photos: the sidebar lists the Hidden album while there are some.
    hidden: usize,
}

#[tauri::command(async)]
pub fn overview(engine: Eng<'_>) -> Res<Overview> {
    let LibraryStats { images, ocr_done, text_done, image_done, failed } = engine.stats()?;
    let status = engine.status.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let hidden = engine.store.hidden_count().map_err(s)?;
    Ok(Overview { status, images, read: ocr_done, understood: text_done, seen: image_done, failed, hidden })
}

#[tauri::command]
pub fn start_index(app: AppHandle, engine: Eng<'_>) {
    engine.start_index(app);
}

#[tauri::command]
pub fn cancel_index(engine: Eng<'_>) {
    engine.cancel_index();
}

#[tauri::command(async)]
pub fn reveal(path: String) -> Res<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("{path} no longer exists"));
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg("-R").arg(p).spawn().map_err(s)?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn().map_err(s)?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn().map_err(s)?;
    Ok(())
}

/// Opens Google Takeout, with only Google Photos chosen, in the default browser. A fixed address: the web view can't
/// open others.
#[tauri::command(async)]
pub fn open_takeout() -> Res<()> {
    const URL: &str = "https://takeout.google.com/settings/takeout/custom/photos";
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(URL).spawn().map_err(s)?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(URL).spawn().map_err(s)?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(URL).spawn().map_err(s)?;
    Ok(())
}

/// Opens a library item in the system's default app (e.g. a video the web view cannot play). Takes an id, not a
/// path, so the web view can only open files that are in the library.
#[tauri::command(async)]
pub fn open_default(engine: Eng<'_>, id: i64) -> Res<()> {
    let row = engine.store.image(ImageId(id)).map_err(s)?.ok_or("Image is no longer in the library")?;
    let p = row.abs_path;
    if !p.exists() {
        return Err(format!("{} no longer exists", p.display()));
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(&p).spawn().map_err(s)?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(&p).spawn().map_err(s)?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(&p).spawn().map_err(s)?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    ready: bool,
    missing_bytes: u64,
    dir: String,
}

#[tauri::command]
pub fn model_status(engine: Eng<'_>) -> ModelStatus {
    let missing_bytes = engine.missing_model_bytes();
    ModelStatus { ready: missing_bytes == 0, missing_bytes, dir: engine.models_dir().to_string_lossy().into_owned() }
}

#[tauri::command]
pub fn download_models(app: AppHandle, engine: Eng<'_>) {
    engine.download_models(app);
}

/// Switches search to another model pack (downloading it if needed).
#[tauri::command(async)]
pub fn set_model_pack(app: AppHandle, engine: Eng<'_>, id: String) -> Res<()> {
    engine.set_pack(&id, app)
}

/// Checks the user's own models in `dir` and switches to them; the error says what failed.
#[tauri::command]
pub async fn use_custom_models(app: AppHandle, engine: Eng<'_>, dir: String) -> Res<()> {
    #[cfg(target_os = "macos")]
    crate::bookmarks::remember(&app.path().app_data_dir().map_err(s)?, Path::new(&dir));
    let e = engine.inner().clone();
    blocking(move || e.use_custom(std::path::PathBuf::from(dir), app)).await
}

/// Deletes a pack that is not in use; returns the bytes freed.
#[tauri::command]
pub async fn remove_model_pack(engine: Eng<'_>, id: String) -> Res<u64> {
    let e = engine.inner().clone();
    blocking(move || e.remove_pack(&id)).await
}

#[tauri::command]
pub fn cancel_download(engine: Eng<'_>) {
    engine.cancel_download();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupGroupDto {
    cards: Vec<Card>,
    /// Suggested files to move to the Trash; everything else in `cards` is kept.
    trash: Vec<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDto {
    #[serde(flatten)]
    memory: opal_core::memories::Memory,
    cover_card: Option<Card>,
}

/// This week in past years, then trips.
#[tauri::command]
pub async fn memories(engine: Eng<'_>) -> Res<Vec<MemoryDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let found = opal_core::memories::memories(&e.store).map_err(s)?;
        let mut out = Vec::with_capacity(found.len());
        for memory in found {
            let cover_card = e.store.image(ImageId(memory.cover)).map_err(s)?.map(|r| card(&e, r));
            out.push(MemoryDto { memory, cover_card });
        }
        Ok(out)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeDto {
    title: String,
    count: usize,
    cover: Card,
    /// Its three best matches, the cover first.
    covers: Vec<Card>,
}

/// The scenes, moods and subjects that recur in the library, strongest first.
#[tauri::command]
pub async fn themes(engine: Eng<'_>) -> Res<Vec<ThemeDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let mut out = Vec::new();
        let basis = e.themes_basis();
        for t in e.store.themes(&basis).map_err(s)? {
            let mut ids = e.store.theme_images(&basis, &t.title).map_err(s)?;
            ids.retain(|id| *id != t.cover);
            ids.insert(0, t.cover);
            let mut covers = Vec::new();
            for id in ids.into_iter().take(3) {
                covers.extend(e.store.image(id).map_err(s)?.map(|r| card(&e, r)));
            }
            if let Some(cover) = covers.first().cloned() {
                out.push(ThemeDto { title: t.title, count: t.count, cover, covers });
            }
        }
        Ok(out)
    })
    .await
}

/// A theme's photos, best match first.
#[tauri::command]
pub async fn theme_photos(engine: Eng<'_>, title: String) -> Res<Vec<Card>> {
    let e = engine.inner().clone();
    let ids = blocking({
        let e = e.clone();
        move || Ok(e.store.theme_images(&e.themes_basis(), &title).map_err(s)?.into_iter().map(|i| i.0).collect())
    })
    .await?;
    cards_of(e, ids).await
}

/// Hides a theme for good: it is not shown again, whatever the next indexing finds.
#[tauri::command(async)]
pub fn hide_theme(engine: Eng<'_>, title: String) -> Res<()> {
    engine.store.hide_theme(&title).map_err(s)
}

/// Shows one hidden theme again (Undo of Hide Theme).
#[tauri::command(async)]
pub fn unhide_theme(engine: Eng<'_>, title: String) -> Res<()> {
    engine.store.unhide_theme(&title).map_err(s)
}

/// Puts photos back in a theme (Undo of Remove from Theme).
#[tauri::command(async)]
pub fn restore_to_theme(engine: Eng<'_>, title: String, ids: Vec<i64>) -> Res<()> {
    engine.store.restore_to_theme(&title, &hashes(&engine, &ids)?).map_err(s)
}

/// Shows every hidden theme again; returns how many come back.
#[tauri::command(async)]
pub fn unhide_themes(engine: Eng<'_>) -> Res<usize> {
    engine.store.unhide_themes().map_err(s)
}

/// Takes photos out of a theme for good.
#[tauri::command(async)]
pub fn remove_from_theme(engine: Eng<'_>, title: String, ids: Vec<i64>) -> Res<()> {
    engine.store.remove_from_theme(&title, &hashes(&engine, &ids)?).map_err(s)
}

/// The cards for these images, in this order (any no longer in the library are left out).
#[tauri::command]
pub async fn cards(engine: Eng<'_>, ids: Vec<i64>) -> Res<Vec<Card>> {
    cards_of(engine.inner().clone(), ids).await
}

async fn cards_of(e: Arc<Engine>, ids: Vec<i64>) -> Res<Vec<Card>> {
    blocking(move || {
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(r) = e.store.image(ImageId(id)).map_err(s)? {
                out.push(card(&e, r));
            }
        }
        Ok(out)
    })
    .await
}

#[derive(Serialize)]
pub struct PersonRef {
    id: i64,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDto {
    id: i64,
    name: Option<String>,
    hidden: bool,
    photos: usize,
    /// A small square picture of their clearest face.
    face: String,
}

/// Everyone found in the library (hidden people too, marked), named first.
#[tauri::command]
pub async fn people(engine: Eng<'_>) -> Res<Vec<PersonDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        Ok(e.store
            .people()
            .map_err(s)?
            .into_iter()
            .map(|p| PersonDto { id: p.id, name: p.name, hidden: p.hidden, photos: p.photos, face: e.faces.join(format!("{}.jpg", p.cover)).to_string_lossy().into_owned() })
            .collect())
    })
    .await
}

/// The photos someone is in, newest first.
#[tauri::command]
pub async fn person_photos(engine: Eng<'_>, id: i64) -> Res<Vec<Card>> {
    let ids = engine.store.person_images(id).map_err(s)?.into_iter().map(|i| i.0).collect();
    cards_of(engine.inner().clone(), ids).await
}

/// Names someone (empty: forgets the name). A name someone else has merges the two; returns who has the name.
#[tauri::command(async)]
pub fn name_person(engine: Eng<'_>, id: i64, name: String) -> Res<Named> {
    // Quotes would end a `person:"…"` search; one space between words, as typed names vary.
    let name = name.replace(['"', '“', '”'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > 80 {
        return Err("Names can be up to 80 characters".into());
    }
    let faces = engine.store.person_faces(id).map_err(s)?;
    let person = engine.store.name_person(id, Some(&name)).map_err(s)?;
    Ok(Named { person, merged: if person == id { Vec::new() } else { faces } })
}

/// Who carries the name now, and the faces that moved to them when naming merged two people (for Undo).
#[derive(Serialize)]
pub struct Named {
    person: i64,
    merged: Vec<i64>,
}

/// Undo of Not This Person and of a merge: the person exists again as they were, with these faces.
#[tauri::command(async)]
pub fn restore_person(engine: Eng<'_>, person: i64, name: Option<String>, hidden: bool, faces: Vec<i64>) -> Res<()> {
    engine.store.restore_person(person, name.as_deref(), hidden, &faces).map_err(s)
}

#[tauri::command(async)]
pub fn hide_person(engine: Eng<'_>, id: i64, hidden: bool) -> Res<()> {
    engine.store.hide_person(id, hidden).map_err(s)
}

/// "Not this person": takes them out of these photos for good.
#[tauri::command(async)]
pub fn remove_from_person(engine: Eng<'_>, person: i64, ids: Vec<i64>) -> Res<Vec<i64>> {
    engine.store.remove_from_person(person, &hashes(&engine, &ids)?).map_err(s)
}

#[derive(Serialize)]
pub struct CityDto {
    city: String,
    country: String,
    cc: String,
    count: usize,
    lat: f64,
    lon: f64,
    cover: Option<Card>,
}

/// Geotagged photos by city, biggest first, with a cover photo each.
#[tauri::command]
pub async fn places(engine: Eng<'_>) -> Res<Vec<CityDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let mut out = Vec::new();
        for c in opal_core::geo::places(&e.store).map_err(s)? {
            for x in c.cities {
                let cover = e.store.image(opal_core::types::ImageId(x.cover)).map_err(s)?.map(|r| card(&e, r));
                out.push(CityDto { city: x.city, country: c.country.clone(), cc: c.cc.clone(), count: x.count, lat: x.lat, lon: x.lon, cover });
            }
        }
        out.sort_by_key(|c| std::cmp::Reverse(c.count));
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn duplicates(engine: Eng<'_>) -> Res<Vec<DupGroupDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let groups = duplicate_groups(&e.store, &e.config().image_model_id(), NEAR_DUP).map_err(s)?;
        let mut out = Vec::with_capacity(groups.len());
        for g in groups {
            let trash = trash_plan(&e.store, &g).map_err(s)?.into_iter().map(|id| id.0).collect();
            out.push(DupGroupDto { cards: g.members.into_iter().map(|r| card(&e, r)).collect(), trash });
        }
        Ok(out)
    })
    .await
}

/// Moves files to the system Trash. Each inner list is the files to drop from one duplicate group; the request
/// is re-checked against freshly computed groups (one copy of each quote always stays, never the same file twice).
#[tauri::command]
pub async fn trash_duplicates(app: AppHandle, engine: Eng<'_>, groups: Vec<Vec<i64>>) -> Res<usize> {
    let e = engine.inner().clone();
    let moved = blocking(move || {
        let current = duplicate_groups(&e.store, &e.config().image_model_id(), NEAR_DUP).map_err(s)?;
        let paths = files_to_trash(&current, &groups)?;
        move_to_trash(&paths)?;
        // Gone from the library at once, so the next look at duplicates (and every grid) no longer shows them.
        e.store.mark_gone(&groups.iter().flatten().map(|&id| ImageId(id)).collect::<Vec<_>>()).map_err(s)?;
        tracing::info!(files = paths.len(), "moved duplicates to the Trash");
        Ok(paths.len())
    })
    .await?;
    engine.start_index(app); // the scan notices the files are gone
    Ok(moved)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureDto {
    id: i64,
    name: String,
    path: String,
    thumb: Option<String>,
    /// "reading" | "understanding" | "looking", matching the indexing phases.
    stage: &'static str,
    reason: String,
}

/// Images that could not be indexed, with the reason. Files no longer in the library are left out.
#[tauri::command]
pub async fn failures(engine: Eng<'_>) -> Res<Vec<FailureDto>> {
    let e = engine.inner().clone();
    blocking(move || {
        let mut out = Vec::new();
        for f in e.store.failures().map_err(s)? {
            let Some(row) = f.files.into_iter().next() else { continue };
            let thumb = thumbnail_path(&e.thumbs, &f.content_hash);
            out.push(FailureDto {
                id: row.id.0,
                name: row.file.rel_path.rsplit('/').next().unwrap_or(&row.file.rel_path).to_string(),
                path: row.abs_path.to_string_lossy().into_owned(),
                thumb: thumb.exists().then(|| thumb.to_string_lossy().into_owned()),
                stage: match f.stage {
                    opal_core::types::Stage::Ocr => "reading",
                    opal_core::types::Stage::TextEmbed => "understanding",
                    opal_core::types::Stage::ImageEmbed | opal_core::types::Stage::ImageNext => "looking",
                    opal_core::types::Stage::Faces => "people",
                },
                reason: f.reason,
            });
        }
        let sidecars: Vec<(String, (ImageId, String))> = e.sidecar_failures.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (side, (id, reason)) in sidecars {
            let Some(row) = e.store.image(id).map_err(s)? else { continue };
            let thumb = thumbnail_path(&e.thumbs, &row.file.content_hash);
            out.push(FailureDto {
                id: row.id.0,
                name: side.rsplit(['/', '\\']).next().unwrap_or(&side).to_string(),
                path: side.clone(),
                thumb: thumb.exists().then(|| thumb.to_string_lossy().into_owned()),
                stage: "saving",
                reason,
            });
        }
        Ok(out)
    })
    .await
}

/// Clears failures (all, or only `ids`) and starts indexing so they are tried again.
#[tauri::command(async)]
pub fn retry_failed(app: AppHandle, engine: Eng<'_>, ids: Option<Vec<i64>>) -> Res<()> {
    // Sidecars that could not be written are tried again by the writer; they come back here if they still fail.
    let retry: Vec<ImageId> = {
        let mut failures = engine.sidecar_failures.lock().unwrap_or_else(|p| p.into_inner());
        let picked: Vec<String> = failures.iter().filter(|(_, (id, _))| ids.as_ref().is_none_or(|ids| ids.contains(&id.0))).map(|(k, _)| k.clone()).collect();
        picked.iter().filter_map(|k| failures.remove(k)).map(|(id, _)| id).collect()
    };
    let hashes: Vec<ContentHash> = retry.into_iter().filter_map(|id| engine.store.image(id).ok().flatten()).map(|r| r.file.content_hash).collect();
    engine.store.mark_xmp_dirty(&hashes).map_err(s)?;
    match ids {
        None => {
            engine.store.retry_failed().map_err(s)?;
        }
        Some(ids) => {
            for id in ids {
                if let Some(row) = engine.store.image(ImageId(id)).map_err(s)? {
                    engine.store.retry_failed_hash(&row.file.content_hash).map_err(s)?;
                }
            }
        }
    }
    engine.start_index(app);
    Ok(())
}

/// Plain-text report for bug reports: versions, machine, index counts and recent log lines, home folder hidden.
#[tauri::command(async)]
pub fn diagnostics(app: AppHandle, engine: Eng<'_>) -> Res<String> {
    let st = engine.stats()?;
    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);
    let log_dir = app.path().app_log_dir().map_err(s)?;
    let text = format!(
        "Opal {version}\nOS: {os} {arch}\nMemory: {avail} free of {total}\nModels: {models} ({ready})\n\
         Compute: GPU {gpu}, speed {speed}, {cores} cores\n\
         Library: {images} images, {read} text read, {understood} understood, {seen} analyzed, {failed} need attention\n\
         Index: {status:?}\n{crash}\n--- recent log ---\n{log}\n",
        version = app.package_info().version,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        avail = gb(opal_core::sys::available_memory()),
        total = gb(opal_core::sys::total_memory()),
        gpu = if opal_core::runtime::accelerate() { opal_core::runtime::accelerator().unwrap_or("on") } else { "off" },
        speed = opal_core::runtime::speed().as_str(),
        cores = opal_core::runtime::cores(),
        models = engine.models_dir().display(),
        ready = if engine.missing_model_bytes() == 0 { "ready" } else { "missing" },
        images = st.images,
        read = st.ocr_done,
        understood = st.text_done,
        seen = st.image_done,
        failed = st.failed,
        status = engine.status.lock().unwrap_or_else(|p| p.into_inner()).clone(),
        log = crate::logging::tail(&log_dir, 200),
        crash = crate::logging::last_crash(&log_dir).map(|c| format!("\n--- last crash ---\n{c}\n")).unwrap_or_default(),
    );
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    Ok(crate::logging::redact_home(&text, &home))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    index_on_battery: bool,
    people: bool,
    use_gpu: bool,
    /// "gentle" | "balanced" | "full"
    index_speed: &'static str,
    xmp_sidecars: bool,
    stack_bursts: bool,
}

#[tauri::command(async)]
pub fn settings(engine: Eng<'_>) -> Res<SettingsDto> {
    let get = |k: &str| engine.store.setting(k).map_err(s);
    Ok(SettingsDto {
        index_on_battery: get(crate::engine::SETTING_INDEX_ON_BATTERY)?.as_deref() != Some("0"),
        people: engine.people_enabled(),
        use_gpu: get(crate::engine::SETTING_USE_GPU)?.as_deref() == Some("1"),
        index_speed: opal_core::runtime::speed().as_str(),
        xmp_sidecars: get(crate::engine::SETTING_XMP_SIDECARS)?.as_deref() == Some("1"),
        stack_bursts: get(opal_core::jobs::STACK_BURSTS)?.as_deref() != Some("0"),
    })
}

/// `value` is "true"/"false" for switches, or the option's name.
#[tauri::command(async)]
pub fn set_setting(app: AppHandle, engine: Eng<'_>, key: String, value: String) -> Res<()> {
    let flag = || match value.as_str() {
        "true" => Ok("1"),
        "false" => Ok("0"),
        v => Err(format!("{key} expects true or false, not {v}")),
    };
    match key.as_str() {
        "indexOnBattery" => engine.store.set_setting(crate::engine::SETTING_INDEX_ON_BATTERY, flag()?).map_err(s),
        "xmpSidecars" => engine.store.set_setting(crate::engine::SETTING_XMP_SIDECARS, flag()?).map_err(s),
        "stackBursts" => {
            engine.store.set_setting(opal_core::jobs::STACK_BURSTS, flag()?).map_err(s)?;
            opal_core::jobs::refresh_bursts(&engine.store, &engine.config().image_model_id()).map(|_| ()).map_err(s)
        }
        "people" => {
            let on = flag()?;
            engine.store.set_setting(crate::engine::SETTING_PEOPLE, on).map_err(s)?;
            if on == "1" {
                engine.inner().clone().nudge(app);
                Ok(())
            } else {
                engine.forget_people()
            }
        }
        "useGpu" => {
            engine.store.set_setting(crate::engine::SETTING_USE_GPU, flag()?).map_err(s)?;
            engine.apply_compute_settings();
            engine.reload_models();
            Ok(())
        }
        "indexSpeed" => {
            let speed = opal_core::runtime::Speed::parse(&value).ok_or_else(|| format!("unknown speed {value}"))?;
            engine.store.set_setting(crate::engine::SETTING_INDEX_SPEED, speed.as_str()).map_err(s)?;
            engine.apply_compute_settings();
            engine.reload_models();
            Ok(())
        }
        _ => Err(format!("unknown setting {key}")),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// Short name of the job ("Meaning").
    title: &'static str,
    /// What the model does for the user.
    role: &'static str,
    name: String,
    repo: String,
    bytes: u64,
    ready: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    version: String,
    models: Vec<ModelInfo>,
    /// The model sets search can use, best first.
    packs: Vec<PackInfo>,
    /// The folder of the user's own models, while those are in use.
    custom_models: Option<String>,
    /// Free space on the drive models are kept on, when it can be told.
    free_bytes: Option<u64>,
    models_dir: String,
    /// Built-in text recognition this platform provides.
    ocr: &'static str,
    /// "Core ML" / "DirectML"; null where no accelerator is built in.
    accelerator: Option<&'static str>,
    cores: usize,
    memory_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    id: &'static str,
    name: &'static str,
    summary: &'static str,
    bytes: u64,
    /// Every file is on disk.
    downloaded: bool,
    /// What choosing it downloads: packs share files.
    to_download: u64,
    /// Being switched to: the active pack searches until this one has seen every photo.
    switching: bool,
    /// Bytes on disk that only this pack uses (what Remove frees).
    on_disk: u64,
    active: bool,
    /// What this machine's memory suggests.
    recommended: bool,
    /// Measured trade-offs: how much it finds next to Best, photos per minute, peak memory while indexing.
    finds_pct: u8,
    photos_per_min: u32,
    peak_gb: f32,
}

fn model_name(repo: &str) -> String {
    let r = repo.to_ascii_lowercase();
    if r.contains("embeddinggemma") {
        "EmbeddingGemma 300M".into()
    } else if r.contains("siglip2-so400m") {
        "SigLIP 2 So400m".into()
    } else if r.contains("siglip2-base") {
        "SigLIP 2 Base".into()
    } else {
        repo.rsplit('/').next().unwrap_or(repo).into()
    }
}

/// Bytes of every file under `path`.
fn dir_bytes(path: &std::path::Path) -> u64 {
    std::fs::read_dir(path)
        .map(|rd| rd.flatten().map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_bytes(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        }).sum())
        .unwrap_or(0)
}

#[tauri::command]
pub fn system_info(app: AppHandle, engine: Eng<'_>) -> SystemInfo {
    use opal_core::models::download::missing as missing_in;
    let cfg = engine.config();
    let dir = engine.models_dir();
    let builtin = engine.builtin_dir();
    let active = engine.pack();
    let active_files = active.map_or(&[][..], |p| p.files);
    let missing = missing_in(builtin, active_files);
    let memory = opal_core::sys::total_memory();
    let next = engine.next_pack();
    let recommended = opal_core::models::choose_pack(None, |_| false, memory).id;
    let mut packs: Vec<PackInfo> = opal_core::models::PACKS
        .iter()
        .filter(|p| p.legacy_of.is_none())
        .map(|p| {
            // Earlier full-size files in use count as this pack (they search the same).
            let is_active = active.is_some_and(|a| a.id == p.id || a.legacy_of == Some(p.id));
            let own = p.files.iter().filter(|f| !active_files.iter().any(|a| a.repo == f.repo && a.path == f.path));
            PackInfo {
                id: p.id,
                name: p.name,
                summary: p.summary,
                bytes: p.bytes(),
                to_download: if is_active { 0 } else { missing_in(builtin, p.files).iter().map(|f| f.size).sum() },
                switching: next.is_some_and(|n| n.id == p.id),
                downloaded: is_active || missing_in(builtin, p.files).is_empty(),
                on_disk: if is_active { 0 } else { own.filter_map(|f| std::fs::metadata(f.dest(builtin)).ok()).map(|m| m.len()).sum() },
                active: is_active,
                recommended: p.id == recommended,
                finds_pct: p.finds_pct,
                photos_per_min: p.photos_per_min,
                peak_gb: p.peak_gb,
            }
        })
        .collect();
    packs.sort_by_key(|p| p.finds_pct); // small to large, as the cards read
    let model = |title: &'static str, role: &'static str, repo: &str| ModelInfo {
        title,
        role,
        name: model_name(repo),
        repo: repo.to_string(),
        bytes: if active.is_some() { active_files.iter().filter(|f| f.repo == repo).map(|f| f.size).sum() } else { dir_bytes(&dir.join(repo)) },
        ready: !missing.iter().any(|f| f.repo == repo),
    };
    SystemInfo {
        version: app.package_info().version.to_string(),
        models: vec![
            model("Meaning", "Finds photos by what their words mean", &cfg.text_embedder.hf_repo),
            model("Visual search", "Finds images by what they show", &cfg.image_embedder.hf_repo),
        ],
        packs,
        custom_models: active.is_none().then(|| dir.display().to_string()),
        free_bytes: opal_core::library::free_space(builtin.ancestors().find(|a| a.is_dir()).unwrap_or(builtin)),
        models_dir: dir.display().to_string(),
        ocr: if cfg!(target_os = "macos") { "Apple Vision" } else if cfg!(windows) { "Windows OCR" } else { "ocrs" },
        accelerator: opal_core::runtime::accelerator(),
        cores: opal_core::runtime::cores(),
        memory_bytes: memory,
    }
}

/// The Edit menu's Undo and Redo say what they act on ("Undo Rating"); `None` greys the item out. Mac only:
/// Windows has no menu bar.
#[tauri::command]
pub fn set_edit_labels(app: AppHandle, undo: Option<String>, redo: Option<String>) -> Res<()> {
    #[cfg(target_os = "macos")]
    if let Some(items) = app.try_state::<crate::menu::EditItems>() {
        for (item, verb, label) in [(&items.undo, "Undo", undo), (&items.redo, "Redo", redo)] {
            item.set_text(label.as_deref().map_or_else(|| verb.to_string(), |l| format!("{verb} {l}"))).map_err(s)?;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, undo, redo);
    Ok(())
}

/// Export settings as the sheet sends them.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDto {
    /// "original", "jpeg" or "png".
    format: String,
    quality: u8,
    long_edge: Option<u32>,
    edits: bool,
    location: bool,
    metadata: bool,
    /// "original", "date" or "title".
    naming: String,
    title: String,
    live_video: bool,
    #[serde(default)]
    raw: bool,
}

impl ExportDto {
    fn options(self) -> opal_core::jobs::ExportOptions {
        use opal_core::jobs::{ExportOptions, Format, Naming};
        let format = match self.format.as_str() {
            "jpeg" => Format::Jpeg { quality: self.quality },
            "png" => Format::Png,
            _ => Format::Original,
        };
        let naming = match self.naming.as_str() {
            "date" => Naming::DateTime,
            "title" if !self.title.trim().is_empty() => Naming::Title(self.title),
            _ => Naming::Original,
        };
        ExportOptions { format, long_edge: self.long_edge, edits: self.edits, location: self.location, metadata: self.metadata, naming, live_video: self.live_video, raw: self.raw }
    }
}

/// About how many bytes an export would write.
#[tauri::command(async)]
pub fn export_estimate(engine: Eng<'_>, ids: Vec<i64>, options: ExportDto) -> Res<u64> {
    let ids: Vec<ImageId> = ids.into_iter().map(ImageId).collect();
    opal_core::jobs::estimate(&engine.store, &ids, &options.options()).map_err(s)
}

#[derive(Serialize)]
pub struct ExportedDto {
    written: usize,
    /// The first file written, to show in Finder or Explorer.
    first: Option<String>,
    failed: Vec<String>,
    stopped: bool,
}

struct ExportSlot(Arc<Engine>);

impl Drop for ExportSlot {
    fn drop(&mut self) {
        *self.0.export.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// Writes copies of these photos into `dest`; emits `export-progress` (`[done, total]`) along the way.
#[tauri::command]
pub async fn export_photos(app: AppHandle, engine: Eng<'_>, ids: Vec<i64>, options: ExportDto, dest: String) -> Res<ExportedDto> {
    let e = engine.inner().clone();
    let dest = std::path::PathBuf::from(dest);
    if !dest.is_dir() {
        return Err(format!("{} is not available", dest.display()));
    }
    let cancel = {
        let mut slot = e.export.lock().unwrap_or_else(|p| p.into_inner());
        if slot.is_some() {
            return Err("An export is already running".into());
        }
        let c = opal_core::library::CancelToken::new();
        *slot = Some(c.clone());
        c
    };
    let _slot = ExportSlot(e.clone());
    let opts = options.options();
    let ids: Vec<ImageId> = ids.into_iter().map(ImageId).collect();
    let report = blocking(move || {
        let step = std::sync::atomic::AtomicUsize::new(0);
        let progress = |done: usize, total: usize| {
            let at = done * 100 / total.max(1);
            if done == total || at > step.swap(at, std::sync::atomic::Ordering::Relaxed) {
                let _ = tauri::Emitter::emit(&app, "export-progress", (done, total));
            }
        };
        opal_core::jobs::export(&e.store, &ids, &opts, &dest, &cancel, &progress).map_err(s)
    })
    .await?;
    let failed = report.failed.into_iter().map(|(id, why)| format!("{}: {why}", id.0)).collect();
    Ok(ExportedDto { written: report.written.len(), first: report.written.first().map(|p| p.to_string_lossy().into_owned()), failed, stopped: report.stopped })
}

/// Stops the running export after the file it is writing.
#[tauri::command]
pub fn cancel_export(engine: Eng<'_>) {
    if let Some(c) = engine.export.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        c.cancel();
    }
}

/// The system share picker for these photos: copies (2048 pixels, with edits) or, with `originals`, the files
/// themselves. Copies are staged in the cache and swept a day later (`share::sweep`).
#[tauri::command]
pub async fn share(app: AppHandle, window: tauri::WebviewWindow, engine: Eng<'_>, ids: Vec<i64>, originals: bool, anchor: crate::share::Anchor) -> Res<()> {
    use opal_core::jobs::{ExportOptions, Format, Naming};
    let e = engine.inner().clone();
    let ids: Vec<ImageId> = ids.into_iter().map(ImageId).collect();
    let files = if originals {
        ids.iter().filter_map(|id| e.store.image(id.clone()).transpose()).map(|r| r.map(|r| r.abs_path).map_err(s)).collect::<Res<Vec<_>>>()?
    } else {
        let dir = crate::share::stage_dir(&app.path().app_cache_dir().map_err(s)?, crate::share::now());
        std::fs::create_dir_all(&dir).map_err(s)?;
        let opts = ExportOptions { format: Format::Jpeg { quality: 90 }, long_edge: Some(2048), edits: true, location: true, metadata: true, naming: Naming::Original, live_video: false, raw: false };
        let report = blocking(move || opal_core::jobs::export(&e.store, &ids, &opts, &dir, &opal_core::library::CancelToken::new(), &|_, _| {}).map_err(s)).await?;
        if report.written.is_empty() {
            return Err(report.failed.first().map_or_else(|| "Nothing to share".to_string(), |(_, why)| why.clone()));
        }
        report.written
    };
    crate::share::show(&window, files, anchor)
}

/// The web view's errors go into Opal's log beside the engine's, so a report shows both.
#[tauri::command]
pub fn log_client(message: String) {
    let message: String = message.chars().take(2000).collect(); // the web view is trusted, but a log line has a size
    tracing::warn!(target: "opal::web", "{message}");
}

/// The first line of the last crash, if Opal quit unexpectedly since the user last saw it.
#[tauri::command]
pub fn crash_notice(app: AppHandle) -> Res<Option<String>> {
    let dir = app.path().app_log_dir().map_err(s)?;
    Ok(crate::logging::last_crash(&dir).map(|c| c.lines().next().unwrap_or_default().to_string()))
}

#[tauri::command]
pub fn forget_crash(app: AppHandle) -> Res<()> {
    crate::logging::forget_crash(&app.path().app_log_dir().map_err(s)?);
    Ok(())
}
