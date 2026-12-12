//! Themes as found by `crate::themes::discover`, and the user's corrections to them: a hidden theme and a
//! photo taken out of one stay that way however often the themes are found again.
use std::collections::HashMap;

use rusqlite::params;

use super::vectors::{from_blob, to_blob};
use super::{first, Store, VISIBLE};
use crate::error::{Error, Result};
use crate::types::{ContentHash, ImageId, Stage, VecKind};

/// A theme to keep: its photos as `(content, z)`, best match first.
pub struct StoredTheme {
    pub title: String,
    pub score: f32,
    pub members: Vec<(ContentHash, f32)>,
}

/// A theme as the library shows it: what the user has not hidden or taken out, and is still there.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeRow {
    pub title: String,
    pub count: usize,
    /// The best match's photo.
    pub cover: ImageId,
}

impl Store {
    /// The vocabulary's phrase vectors as `model_id` read them, by prompt.
    pub fn phrase_vectors(&self, model_id: &str) -> Result<HashMap<String, Vec<f32>>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT prompt, vector FROM theme_phrases WHERE model_id = ?")?;
        let rows = stmt.query_map([model_id], |r| Ok((r.get(0)?, from_blob(&r.get::<_, Vec<u8>>(1)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn put_phrase_vectors(&self, model_id: &str, vectors: &[(&str, Vec<f32>)]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (prompt, v) in vectors {
            tx.execute("INSERT OR REPLACE INTO theme_phrases (model_id, prompt, vector) VALUES (?, ?, ?)", params![model_id, prompt, to_blob(v)])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// `(id, content, vector)` of visible content with an id above `after`, ascending, at most `limit`: a
    /// page of a walk over every vector of the model that holds no more than a page in memory.
    pub fn vectors_after(&self, kind: VecKind, model_id: &str, after: i64, limit: usize) -> Result<Vec<(i64, ContentHash, Vec<f32>)>> {
        let table = match self.vec_table(kind, model_id) {
            Ok(t) => t,
            Err(Error::NotFound(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT h.id, h.content_hash, v.embedding FROM hashes h JOIN {table} v ON v.rowid = h.id
             WHERE h.id > ? AND EXISTS (SELECT 1 FROM images i JOIN sources s ON s.id = i.source_id WHERE i.content_hash = h.content_hash AND {VISIBLE})
             ORDER BY h.id LIMIT ?"
        ))?;
        let rows = stmt.query_map(params![after, limit as i64], |r| Ok((r.get(0)?, ContentHash(r.get(1)?), from_blob(&r.get::<_, Vec<u8>>(2)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// When `stage` last finished a photo with `model_id`: themes found before then are out of date.
    pub fn latest_embed(&self, stage: Stage, model_id: &str) -> Result<Option<i64>> {
        Ok(self.conn().query_row(
            "SELECT MAX(updated_at) FROM stage_status WHERE stage = ? AND model_id = ? AND status = 'done'",
            params![stage.as_str(), model_id],
            |r| r.get(0),
        )?)
    }

    /// Replaces every theme with `themes` (strongest first), found with the models `basis` names.
    /// Replaces every pet reading with `pets`.
    pub fn put_pets(&self, pets: &[(ContentHash, crate::pets::Pet)]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM pets", [])?;
        for (h, p) in pets {
            tx.execute("INSERT OR REPLACE INTO pets (content_hash, kind) VALUES (?, ?)", params![h.0, p.as_str()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pet_of(&self, h: &ContentHash) -> Result<Option<crate::pets::Pet>> {
        let kind: Option<String> = self.conn().query_row("SELECT kind FROM pets WHERE content_hash = ?", [&h.0], |r| r.get(0)).ok();
        Ok(kind.as_deref().and_then(crate::pets::Pet::parse))
    }

    pub fn put_themes(&self, basis: &str, themes: &[StoredTheme]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute_batch("DELETE FROM themes; DELETE FROM theme_items;")?;
        for (rank, t) in themes.iter().enumerate() {
            tx.execute("INSERT INTO themes (title, model_id, score, rank) VALUES (?, ?, ?, ?)", params![t.title, basis, t.score, rank as i64])?;
            for (h, z) in &t.members {
                tx.execute("INSERT OR REPLACE INTO theme_items (title, content_hash, z) VALUES (?, ?, ?)", params![t.title, h.0, z])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// The themes found with `basis` that have a photo to show, in the order they were found.
    pub fn themes(&self, basis: &str) -> Result<Vec<ThemeRow>> {
        let conn = self.conn();
        // The cover is the best match, chosen explicitly (not SQLite's bare-column-with-MAX rule, which a richer
        // join can break); ties go to the earliest photo.
        let mut stmt = conn.prepare(&format!(
            "WITH m AS (SELECT t.title, t.rank, i.id, x.z FROM themes t {members} WHERE t.model_id = ?
                          AND NOT EXISTS (SELECT 1 FROM theme_hidden d WHERE d.title = t.title))
             SELECT title, COUNT(*), (SELECT b.id FROM m b WHERE b.title = m.title ORDER BY b.z DESC, b.id LIMIT 1)
             FROM m GROUP BY title ORDER BY MIN(rank)",
            members = members()
        ))?;
        let rows = stmt.query_map([basis], |r| Ok(ThemeRow { title: r.get(0)?, count: r.get::<_, i64>(1)? as usize, cover: ImageId(r.get(2)?) }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The photos of a theme, one per content, best match first.
    pub fn theme_images(&self, basis: &str, title: &str) -> Result<Vec<ImageId>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("SELECT i.id FROM themes t {} WHERE t.model_id = ? AND t.title = ? ORDER BY x.z DESC, i.id", members()))?;
        let rows = stmt.query_map(params![basis, title], |r| Ok(ImageId(r.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn hide_theme(&self, title: &str) -> Result<()> {
        self.conn().execute("INSERT OR IGNORE INTO theme_hidden (title) VALUES (?)", [title])?;
        Ok(())
    }

    /// Shows every hidden theme again. Returns how many there were.
    pub fn unhide_themes(&self) -> Result<usize> {
        Ok(self.conn().execute("DELETE FROM theme_hidden", [])?)
    }

    /// Shows one hidden theme again (undoing Hide Theme).
    pub fn unhide_theme(&self, title: &str) -> Result<()> {
        self.conn().execute("DELETE FROM theme_hidden WHERE title = ?", [title])?;
        Ok(())
    }

    /// Puts photos back in a theme they were taken out of (undoing Remove from Theme).
    pub fn restore_to_theme(&self, title: &str, hashes: &[ContentHash]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute("DELETE FROM theme_removed WHERE title = ? AND content_hash = ?", params![title, h.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_from_theme(&self, title: &str, hashes: &[ContentHash]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute("INSERT OR IGNORE INTO theme_removed (title, content_hash) VALUES (?, ?)", params![title, h.0])?;
        }
        tx.commit()?;
        Ok(())
    }
}

/// Joins a theme `t` to its photos `x` / `i` that are visible and not taken out of it, one per content.
fn members() -> String {
    format!(
        "JOIN theme_items x ON x.title = t.title
         JOIN images i ON i.content_hash = x.content_hash JOIN sources s ON s.id = i.source_id AND {VISIBLE} AND {first}
         AND NOT EXISTS (SELECT 1 FROM theme_removed r WHERE r.title = x.title AND r.content_hash = x.content_hash)",
        first = first("")
    )
}
