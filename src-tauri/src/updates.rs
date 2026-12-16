//! Updates for the GitHub builds (feature `updater`; store builds update through their store). Opal checks
//! GitHub Releases at launch and every 24 hours, downloads a newer version quietly, and the sidebar then offers
//! "Update ready · Restart". The download is signed; it is checked before it is installed.
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// A downloaded update waiting for a restart.
#[derive(Default)]
pub struct Ready(Mutex<Option<(Update, Vec<u8>)>>);

pub fn start(app: &AppHandle) {
    app.manage(Ready::default());
    let app = app.clone();
    std::thread::spawn(move || loop {
        if let Err(e) = tauri::async_runtime::block_on(fetch(&app)) {
            tracing::warn!("update check: {e}");
        }
        std::thread::sleep(Duration::from_secs(24 * 3600));
    });
}

async fn fetch(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    if app.state::<Ready>().0.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
        return Ok(());
    }
    let Some(update) = app.updater()?.check().await? else { return Ok(()) };
    // shortcut: the installer is held in memory (tens of MB) until the restart; write it to disk if it grows.
    let bytes = update.download(|_, _| {}, || {}).await?;
    let version = update.version.clone();
    *app.state::<Ready>().0.lock().unwrap_or_else(|p| p.into_inner()) = Some((update, bytes));
    let _ = app.emit("update-ready", version);
    Ok(())
}

/// The version downloaded and waiting for a restart, if any.
#[tauri::command]
pub fn update_ready(ready: State<'_, Ready>) -> Option<String> {
    ready.0.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|(u, _)| u.version.clone())
}

/// Installs the downloaded update and starts the new version. On Windows the installer itself quits Opal.
#[tauri::command]
pub fn install_update(app: AppHandle, ready: State<'_, Ready>) -> Result<(), String> {
    let Some((update, bytes)) = ready.0.lock().unwrap_or_else(|p| p.into_inner()).take() else { return Err("No update is ready.".into()) };
    update.install(bytes).map_err(|e| e.to_string())?;
    app.restart()
}
