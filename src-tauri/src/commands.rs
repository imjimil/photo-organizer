//! Tauri commands: the whole app surface the frontend talks to.
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use opal_core::library::dupes::{duplicate_groups, trash_plan, NEAR_DUP};
use opal_core::library::thumbnail_path;
use opal_core::search::{parse, similar as similar_to, SearchEngine};
use opal_core::store::{ImageRow, LibraryStats, Sort, View};
use opal_core::types::{ContentHash, ImageId, SourceId};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::engine::{Engine, IndexStatus};

type Res<T> = Result<T, String>;
type Eng<'a> = State<'a, Arc<Engine>>;

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(s)?
}

#[derive(Serialize)]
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
    favorite: bool,
    /// How a search matched: "words" (exact or text), "meaning", "look". Empty outside search.
    matched: Vec<&'static str>,
}

fn card(e: &Engine, r: ImageRow) -> Card {
    let (folder, name) = r.file.rel_path.rsplit_once('/').map(|(f, n)| (f.to_string(), n.to_string())).unwrap_or_default();
    let name = if name.is_empty() { r.file.rel_path.clone() } else { name };
    Card {
        id: r.id.0,
        thumb: thumbnail_path(&e.thumbs, &r.file.content_hash).to_string_lossy().into_owned(),
        path: r.abs_path.to_string_lossy().into_owned(),
        name,
        folder,
        width: r.thumb.map(|t| t.0).or(r.file.width).unwrap_or(4),
        height: r.thumb.map(|t| t.1).or(r.file.height).unwrap_or(5),
        full_width: r.file.width.unwrap_or(4),
        full_height: r.file.height.unwrap_or(5),
        mtime: r.file.mtime,
        favorite: r.favorite,
        matched: vec![],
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
}

impl From<ViewArg> for View {
    fn from(v: ViewArg) -> Self {
        match v {
            ViewArg::All => View::All,
            ViewArg::Favorites => View::Favorites,
            ViewArg::Recent => View::Recent,
            ViewArg::Album { id } => View::Album(id),
            ViewArg::Folder { id } => View::Folder(SourceId(id)),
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

fn hashes(e: &Engine, ids: &[i64]) -> Res<Vec<ContentHash>> {
    ids.iter().filter_map(|&id| e.store.image(ImageId(id)).transpose()).map(|r| r.map(|r| r.file.content_hash).map_err(s)).collect()
}

#[tauri::command]
pub fn set_favorite(engine: Eng<'_>, ids: Vec<i64>, on: bool) -> Res<()> {
    engine.store.set_favorite(&hashes(&engine, &ids)?, on).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDto {
    id: i64,
    name: String,
    count: usize,
    cover: Option<String>,
}

#[tauri::command]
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

#[tauri::command]
pub fn create_album(engine: Eng<'_>, name: String) -> Res<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Album name can't be empty".into());
    }
    engine.store.create_album(name).map_err(s)
}

#[tauri::command]
pub fn rename_album(engine: Eng<'_>, id: i64, name: String) -> Res<()> {
    if name.trim().is_empty() {
        return Err("Album name can't be empty".into());
    }
    engine.store.rename_album(id, &name).map_err(s)
}

#[tauri::command]
pub fn delete_album(engine: Eng<'_>, id: i64) -> Res<()> {
    engine.store.delete_album(id).map_err(s)
}

#[tauri::command]
pub fn add_to_album(engine: Eng<'_>, album: i64, ids: Vec<i64>) -> Res<()> {
    engine.store.add_to_album(album, &hashes(&engine, &ids)?).map_err(s)
}

#[tauri::command]
pub fn remove_from_album(engine: Eng<'_>, album: i64, ids: Vec<i64>) -> Res<()> {
    engine.store.remove_from_album(album, &hashes(&engine, &ids)?).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    cards: Vec<Card>,
    /// Words the user pinned with quotes or `+`, for highlighting.
    exact: Vec<String>,
    elapsed_ms: u64,
}

#[tauri::command]
pub async fn search(engine: Eng<'_>, query: String, limit: usize) -> Res<SearchResult> {
    let e = engine.inner().clone();
    blocking(move || {
        let start = std::time::Instant::now();
        let plan = parse(&query);
        let m = e.search_models()?;
        let se = SearchEngine { store: &e.store, text: m.text.as_ref(), image_text: m.image_text.as_ref(), weights: m.weights };
        let mut seen = HashSet::new();
        let mut cards = Vec::new();
        for h in se.search(&plan, limit * 2).map_err(s)? {
            if cards.len() == limit || !seen.insert(h.content_hash.clone()) {
                continue;
            }
            let Some(row) = e.store.image(h.image_id).map_err(s)? else { continue };
            let mut c = card(&e, row);
            let k = &h.kinds;
            c.matched = [(k.exact || k.fts, "words"), (k.text_vec, "meaning"), (k.image_vec, "look")]
                .into_iter()
                .filter_map(|(on, l)| on.then_some(l))
                .collect();
            cards.push(c);
        }
        let mut exact = plan.exact_phrases.clone();
        exact.extend(plan.include_words.iter().cloned());
        Ok(SearchResult { cards, exact, elapsed_ms: start.elapsed().as_millis() as u64 })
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
        Ok(Detail {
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDto {
    id: String,
    name: String,
    path: String,
    online: bool,
    last_scan_at: Option<i64>,
}

#[tauri::command]
pub fn sources(engine: Eng<'_>) -> Res<Vec<SourceDto>> {
    Ok(engine
        .store
        .list_sources()
        .map_err(s)?
        .into_iter()
        .map(|x| SourceDto { id: x.id.0, name: x.name, path: x.path.to_string_lossy().into_owned(), online: x.online, last_scan_at: x.last_scan_at })
        .collect())
}

#[tauri::command]
pub fn add_source(app: AppHandle, engine: Eng<'_>, path: String) -> Res<()> {
    let p = Path::new(&path);
    if !p.is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    engine.store.add_source(&name, p).map_err(s)?;
    app.asset_protocol_scope().allow_directory(p, true).map_err(s)?;
    engine.start_index(app.clone());
    Ok(())
}

#[tauri::command]
pub fn remove_source(app: AppHandle, engine: Eng<'_>, id: String) -> Res<()> {
    engine.cancel_index();
    engine.store.remove_source(&SourceId(id)).map_err(s)?;
    engine.rewatch(app);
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
}

#[tauri::command]
pub fn overview(engine: Eng<'_>) -> Res<Overview> {
    let LibraryStats { images, ocr_done, text_done, image_done, failed } = engine.store.stats().map_err(s)?;
    let status = engine.status.lock().unwrap_or_else(|p| p.into_inner()).clone();
    Ok(Overview { status, images, read: ocr_done, understood: text_done, seen: image_done, failed })
}

#[tauri::command]
pub fn start_index(app: AppHandle, engine: Eng<'_>) {
    engine.start_index(app);
}

#[tauri::command]
pub fn cancel_index(engine: Eng<'_>) {
    engine.cancel_index();
}

#[tauri::command]
pub fn reveal(path: String) -> Res<()> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("{path} no longer exists"));
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg("-R").arg(p).spawn().map_err(s)?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn().map_err(s)?;
    Ok(())
}

#[tauri::command]
pub fn copy_file(from: String, to: String) -> Res<()> {
    std::fs::copy(from, to).map(|_| ()).map_err(s)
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

/// Moves files to the system Trash. Each inner list must come from one duplicate group and must leave at
/// least one of that group's files in place; otherwise nothing is moved.
#[tauri::command]
pub async fn trash_duplicates(app: AppHandle, engine: Eng<'_>, groups: Vec<Vec<i64>>) -> Res<usize> {
    let e = engine.inner().clone();
    let moved = blocking(move || {
        let current = duplicate_groups(&e.store, &e.config().image_model_id(), NEAR_DUP).map_err(s)?;
        let mut paths = Vec::new();
        for ids in &groups {
            let ids: HashSet<i64> = ids.iter().copied().collect();
            let group = current
                .iter()
                .find(|g| g.members.iter().any(|m| ids.contains(&m.id.0)))
                .ok_or("These duplicates changed. Review them again.")?;
            if !ids.iter().all(|id| group.members.iter().any(|m| m.id.0 == *id)) {
                return Err("These duplicates changed. Review them again.".into());
            }
            if group.members.iter().all(|m| ids.contains(&m.id.0)) {
                return Err("At least one copy of each quote must stay.".into());
            }
            paths.extend(group.members.iter().filter(|m| ids.contains(&m.id.0)).map(|m| m.abs_path.clone()));
        }
        let n = paths.len();
        trash::delete_all(&paths).map_err(s)?;
        Ok(n)
    })
    .await?;
    engine.start_index(app); // the scan notices the files are gone
    Ok(moved)
}
