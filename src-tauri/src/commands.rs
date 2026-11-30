//! Tauri commands: the whole app surface the frontend talks to.
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use opal_core::library::thumbnail_path;
use opal_core::search::{parse, SearchEngine};
use opal_core::store::{ImageRow, LibraryStats};
use opal_core::types::{ImageId, SourceId};
use serde::Serialize;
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
    width: u32,
    height: u32,
    mtime: i64,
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
        width: r.file.width.unwrap_or(4),
        height: r.file.height.unwrap_or(5),
        mtime: r.file.mtime,
        matched: vec![],
    }
}

#[tauri::command]
pub async fn library(engine: Eng<'_>, offset: usize, limit: usize) -> Res<Vec<Card>> {
    let e = engine.inner().clone();
    blocking(move || Ok(e.store.library_page(offset, limit).map_err(s)?.into_iter().map(|r| card(&e, r)).collect())).await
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
        let m = e.models()?;
        let se = SearchEngine { store: &e.store, text: m.text.as_ref(), image: m.image.as_ref(), weights: m.weights };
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    card: Card,
    text: String,
    source: String,
    size: u64,
    copies: Vec<String>,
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
        Ok(Detail {
            copies: copies.into_iter().filter(|c| c.id != row.id).map(|c| c.abs_path.to_string_lossy().into_owned()).collect(),
            card: card(&e, row),
            text,
            source,
            size,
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
pub fn remove_source(engine: Eng<'_>, id: String) -> Res<()> {
    engine.cancel_index();
    engine.store.remove_source(&SourceId(id)).map_err(s)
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
