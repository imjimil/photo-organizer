//! Dates and places a person set (Adjust Date and Time, Adjust Location). They are kept apart from what the
//! files say, so a rescan reading the file again doesn't undo them.
use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::Store;
use crate::error::Result;
use crate::types::ContentHash;

/// Puts the fixes for `h` back over what [`Store::set_meta`] just read from its file.
pub(super) fn apply(conn: &Connection, h: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE images SET taken_at = (SELECT taken_at FROM fixes WHERE content_hash = ?1) WHERE content_hash = ?1 AND EXISTS (SELECT 1 FROM fixes WHERE content_hash = ?1 AND taken_at IS NOT NULL)", [h])?;
    conn.execute(
        "UPDATE media SET lat = (SELECT lat FROM fixes WHERE content_hash = ?1), lon = (SELECT lon FROM fixes WHERE content_hash = ?1)
         WHERE content_hash = ?1 AND EXISTS (SELECT 1 FROM fixes WHERE content_hash = ?1 AND place = 1)",
        [h],
    )?;
    Ok(())
}

impl Store {
    /// Moves each content's capture time by `by` seconds (from its file's time when it has none), so a set of
    /// photos keeps its order. Copies of one content move once.
    pub fn shift_dates(&self, hashes: &[ContentHash], by: i64) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut seen = HashSet::new();
        for h in hashes.iter().filter(|h| seen.insert(&h.0)) {
            let Some(was) = tx
                .query_row("SELECT MIN(COALESCE(taken_at, mtime)) FROM images WHERE content_hash = ? AND deleted_at IS NULL", [&h.0], |r| r.get::<_, Option<i64>>(0))
                .optional()?
                .flatten()
            else {
                continue;
            };
            let at = was.saturating_add(by);
            tx.execute("INSERT INTO fixes (content_hash, taken_at) VALUES (?1, ?2) ON CONFLICT (content_hash) DO UPDATE SET taken_at = ?2", params![h.0, at])?;
            tx.execute("UPDATE images SET taken_at = ? WHERE content_hash = ?", params![at, h.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Sets where each content was taken (`None`: no location) and returns where each was before, in order.
    pub fn set_places(&self, items: &[(ContentHash, Option<(f64, f64)>)]) -> Result<Vec<Option<(f64, f64)>>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut before = Vec::with_capacity(items.len());
        for (h, at) in items {
            let was: Option<(Option<f64>, Option<f64>)> = tx.query_row("SELECT lat, lon FROM media WHERE content_hash = ?", [&h.0], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            before.push(was.and_then(|(a, b)| a.zip(b)));
            let (lat, lon) = (at.map(|a| a.0), at.map(|a| a.1));
            tx.execute(
                "INSERT INTO fixes (content_hash, place, lat, lon) VALUES (?1, 1, ?2, ?3) ON CONFLICT (content_hash) DO UPDATE SET place = 1, lat = ?2, lon = ?3",
                params![h.0, lat, lon],
            )?;
            // A file not read yet has no facts row: start one, and its reading keeps the fix.
            tx.execute("INSERT OR IGNORE INTO media (content_hash) VALUES (?)", [&h.0])?;
            tx.execute("UPDATE media SET lat = ?, lon = ? WHERE content_hash = ?", params![lat, lon, h.0])?;
        }
        tx.commit()?;
        Ok(before)
    }
}
