//! Library backups: a copy of the database a day, `opal-YYYY-MM-DD.db` (local date), kept for 7 days, then
//! one a week for 4 weeks. A copy carries everything, vectors included, so a restore needs no re-indexing.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{Datelike, Local, NaiveDate, TimeZone};
use rusqlite::{Connection, OpenFlags};

use super::Store;
use crate::error::{Error, Result};

const DAILY: usize = 7;
const WEEKLY: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct BackupInfo {
    pub path: PathBuf,
    /// When it was made (the file's modified time), Unix seconds.
    pub taken_at: i64,
    pub bytes: u64,
    /// Photos (contents) and albums in it.
    pub items: usize,
    pub albums: usize,
}

fn local_date(ts: i64) -> NaiveDate {
    Local.timestamp_opt(ts, 0).single().map_or_else(|| chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default().date_naive(), |t| t.date_naive())
}

/// The backup file name for the day of `ts`.
pub fn name_for(ts: i64) -> String {
    format!("opal-{}.db", local_date(ts))
}

/// The date in a backup's name, if it is one.
fn date_of(path: &Path) -> Option<NaiveDate> {
    let name = path.file_name()?.to_str()?;
    NaiveDate::parse_from_str(name.strip_prefix("opal-")?.strip_suffix(".db")?, "%Y-%m-%d").ok()
}

fn dated(dir: &Path) -> Vec<(NaiveDate, PathBuf)> {
    let mut v: Vec<(NaiveDate, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((date_of(&e.path())?, e.path()))).collect();
    v.sort();
    v
}

/// No backup has today's date yet.
pub fn backup_due(dir: &Path, now: i64) -> bool {
    !dir.join(name_for(now)).exists()
}

/// Keeps the newest 7 backups, then the newest of each of the 4 weeks before them; removes the rest. Files
/// that aren't dated backups (a copy kept before a restore) are left alone. Returns what was removed.
pub fn rotate(dir: &Path, _now: i64) -> Result<Vec<PathBuf>> {
    let all = dated(dir);
    let mut keep: HashSet<&PathBuf> = all.iter().rev().take(DAILY).map(|(_, p)| p).collect();
    let mut weeks = Vec::new();
    for (d, p) in all.iter().rev().skip(DAILY) {
        let week = (d.iso_week().year(), d.iso_week().week());
        if !weeks.contains(&week) {
            if weeks.len() == WEEKLY {
                break;
            }
            weeks.push(week);
            keep.insert(p);
        }
    }
    let mut removed = Vec::new();
    for (_, p) in &all {
        if !keep.contains(p) {
            std::fs::remove_file(p)?;
            removed.push(p.clone());
        }
    }
    Ok(removed)
}

fn open_read_only(db: &Path) -> Result<Connection> {
    if !db.is_file() {
        return Err(Error::InvalidInput(format!("{} is not there", db.display())));
    }
    super::register_sqlite_vec();
    Ok(Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?)
}

/// The file is a whole, readable Opal library (`PRAGMA integrity_check`).
pub fn check(db: &Path) -> Result<()> {
    let conn = open_read_only(db)?;
    let verdict: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|e| Error::InvalidInput(format!("not a library: {e}")))?;
    if verdict != "ok" {
        return Err(Error::InvalidInput(format!("the library file is damaged: {verdict}")));
    }
    conn.query_row("SELECT COUNT(*) FROM images", [], |r| r.get::<_, i64>(0)).map_err(|e| Error::InvalidInput(format!("not an Opal library: {e}")))?;
    Ok(())
}

/// Backups in `dir`, newest first.
pub fn list(dir: &Path) -> Result<Vec<BackupInfo>> {
    let mut out = Vec::new();
    for (_, path) in dated(dir).into_iter().rev() {
        let meta = std::fs::metadata(&path)?;
        let taken_at = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        let counts = open_read_only(&path).and_then(|c| {
            let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).map(|v| v as usize);
            Ok((n("SELECT COUNT(DISTINCT content_hash) FROM images WHERE deleted_at IS NULL")?, n("SELECT COUNT(*) FROM albums")?))
        });
        let Ok((items, albums)) = counts else { continue }; // unreadable: not offered
        out.push(BackupInfo { path, taken_at, bytes: meta.len(), items, albums });
    }
    Ok(out)
}

/// The live database with its `-wal` and `-shm` files.
fn with_journals(db: &Path) -> [PathBuf; 3] {
    let name = db.file_name().unwrap_or_default().to_string_lossy().into_owned();
    [db.to_path_buf(), db.with_file_name(format!("{name}-wal")), db.with_file_name(format!("{name}-shm"))]
}

/// Replaces the library at `live` (which must not be open) with `backup`, keeping the one it replaces as
/// `opal-before-restore.db` beside it. A damaged backup is refused and nothing changes.
pub fn restore(backup: &Path, live: &Path) -> Result<()> {
    check(backup)?;
    let part = live.with_file_name("opal-restoring.db.part");
    std::fs::copy(backup, &part)?;
    let kept = live.with_file_name("opal-before-restore.db");
    let moves: Vec<(PathBuf, PathBuf)> = with_journals(live).into_iter().zip(with_journals(&kept)).filter(|(from, _)| from.exists()).collect();
    for (_, to) in &moves {
        let _ = std::fs::remove_file(to);
    }
    let mut done = 0;
    let mut result = Ok(());
    for (from, to) in &moves {
        result = std::fs::rename(from, to);
        if result.is_err() {
            break;
        }
        done += 1;
    }
    if result.is_ok() {
        result = std::fs::rename(&part, live);
    }
    if let Err(e) = result {
        // Something held a file (an antivirus scan, the search indexer): put back what moved.
        for (from, to) in moves[..done].iter().rev() {
            let _ = std::fs::rename(to, from);
        }
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    Ok(())
}

/// Puts the library back if a restore stopped after setting it aside and before the backup took its place.
pub fn recover_interrupted(live: &Path) -> Result<()> {
    if live.exists() {
        return Ok(());
    }
    for (from, to) in with_journals(live).iter().zip(with_journals(&live.with_file_name("opal-before-restore.db"))) {
        if to.exists() && !from.exists() {
            std::fs::rename(&to, from)?;
        }
    }
    Ok(())
}

impl Store {
    /// A consistent copy of the whole library at `dest` (made beside it, checked, then put in place).
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let part = dest.with_file_name(format!("{}.part", dest.file_name().unwrap_or_default().to_string_lossy()));
        let _ = std::fs::remove_file(&part);
        self.conn().execute("VACUUM INTO ?", [part.to_string_lossy()])?;
        if let Err(e) = check(&part) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        std::fs::rename(&part, dest)?;
        Ok(())
    }
}
