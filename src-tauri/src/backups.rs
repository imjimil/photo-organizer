//! Library backups in the app: a copy a day, a restore that happens on the next launch (the library can't be
//! swapped while it's open), and recovery when the live library file is damaged.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opal_core::store::backup;
use opal_core::store::Store;
use serde::Serialize;

use crate::engine::Engine;

/// Written by Restore, read and removed at the next launch: the backup to restore.
const PENDING: &str = "restore-pending";
/// After launch, the first backup waits this long so it doesn't compete with opening the window.
const FIRST_DELAY: Duration = Duration::from_secs(30);
/// How often a running app checks whether today's backup is due.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

/// Something about the library to tell the user once, after launch.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// "restored" (as asked) | "recovered" (the library file was damaged) | "restoreFailed"
    pub kind: &'static str,
    /// When the backup used was made, Unix seconds.
    pub taken_at: i64,
}

pub struct StartupNotice(pub Mutex<Option<Notice>>);

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

fn db(data_dir: &Path) -> PathBuf {
    data_dir.join("opal.db")
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn taken_at(p: &Path) -> i64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// Asks for `backup` to replace the library at the next launch. Only Opal's own backups are accepted.
pub fn schedule_restore(data_dir: &Path, backup: &Path) -> Result<(), String> {
    let backups = dir(data_dir).canonicalize().map_err(|e| e.to_string())?;
    let chosen = backup.canonicalize().map_err(|_| "That backup is no longer there.".to_string())?;
    if chosen.parent() != Some(backups.as_path()) {
        return Err("Only Opal's own backups can be restored.".into());
    }
    backup::check(&chosen).map_err(|e| format!("That backup can't be used: {e}"))?;
    std::fs::write(data_dir.join(PENDING), chosen.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
}

/// Opens the engine, first doing a restore the user asked for, and, if the library file turns out damaged,
/// putting it aside and opening the newest good backup instead.
pub fn open(data_dir: PathBuf, cache_dir: PathBuf) -> Result<(Engine, Option<Notice>), String> {
    let mut notice = None;
    if let Err(e) = backup::recover_interrupted(&db(&data_dir)) {
        tracing::error!("putting back the library after a restore that stopped: {e}");
    }
    let pending = data_dir.join(PENDING);
    if let Ok(path) = std::fs::read_to_string(&pending) {
        let _ = std::fs::remove_file(&pending);
        let path = PathBuf::from(path.trim());
        notice = Some(match backup::restore(&path, &db(&data_dir)) {
            Ok(()) => Notice { kind: "restored", taken_at: taken_at(&path) },
            Err(e) => {
                tracing::error!("restore from {}: {e}", path.display());
                Notice { kind: "restoreFailed", taken_at: taken_at(&path) }
            }
        });
    }
    match Engine::open(data_dir.clone(), cache_dir.clone()) {
        Ok(e) => Ok((e, notice)),
        Err(err) if db(&data_dir).exists() && backup::check(&db(&data_dir)).is_err() => {
            tracing::error!("library file damaged ({err}); restoring the newest backup");
            let good = backup::list(&dir(&data_dir)).unwrap_or_default().into_iter().find(|b| backup::check(&b.path).is_ok());
            let Some(good) = good else { return Err(format!("Opal's library file is damaged and there is no backup to restore: {err}")) };
            let stamp = now();
            // `restore` keeps the replaced file as opal-before-restore.db; name it for what it is.
            backup::restore(&good.path, &db(&data_dir)).map_err(|e| e.to_string())?;
            let _ = std::fs::rename(data_dir.join("opal-before-restore.db"), data_dir.join(format!("opal-damaged-{stamp}.db")));
            let engine = Engine::open(data_dir, cache_dir)?;
            Ok((engine, Some(Notice { kind: "recovered", taken_at: good.taken_at })))
        }
        Err(err) => Err(err),
    }
}

/// Makes today's backup if there isn't one, and prunes old ones.
pub fn back_up(store: &Store, data_dir: &Path) -> Result<PathBuf, String> {
    let now = now();
    let dir = dir(data_dir);
    let dest = dir.join(backup::name_for(now));
    store.backup_to(&dest).map_err(|e| e.to_string())?;
    backup::rotate(&dir, now).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// A backup each day the app runs: shortly after launch, then whenever the date changes.
pub fn start_daily(engine: &Arc<Engine>, data_dir: PathBuf) {
    let me = Arc::downgrade(engine);
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_DELAY);
        loop {
            let Some(e) = me.upgrade() else { return };
            if backup::backup_due(&dir(&data_dir), now()) {
                match back_up(&e.store, &data_dir) {
                    Ok(p) => tracing::info!("backed up the library to {}", p.display()),
                    Err(err) => tracing::warn!("backup: {err}"),
                }
            }
            drop(e);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_opals_own_backups_can_be_restored() {
        let data = tempfile::tempdir().unwrap();
        let store = Store::open(&db(data.path())).unwrap();
        let made = back_up(&store, data.path()).unwrap();
        let elsewhere = data.path().join("elsewhere.db");
        std::fs::copy(&made, &elsewhere).unwrap();
        assert!(schedule_restore(data.path(), &elsewhere).is_err(), "a file outside the backups folder");
        assert!(schedule_restore(data.path(), &dir(data.path()).join("../elsewhere.db")).is_err(), "a way out of the folder");
        assert!(!data.path().join(PENDING).exists());
        schedule_restore(data.path(), &made).unwrap();
        assert!(data.path().join(PENDING).exists());
    }
}
