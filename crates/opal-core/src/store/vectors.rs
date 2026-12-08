use rusqlite::{params, OptionalExtension};

use super::Store;
use crate::error::{Error, Result};
use crate::types::{ContentHash, VecKind};

/// A vector as SQLite stores it: little-endian `f32`s, as sqlite-vec reads them.
pub(super) fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub(super) fn from_blob(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

impl Store {
    /// Creates (once) the sqlite-vec table for `(kind, model_id)` with cosine distance.
    pub fn ensure_vec_table(&self, kind: VecKind, model_id: &str, dim: usize) -> Result<()> {
        let conn = self.conn();
        let existing: Option<i64> = conn
            .query_row("SELECT dim FROM vec_tables WHERE kind = ? AND model_id = ?", params![kind.as_str(), model_id], |r| r.get(0))
            .optional()?;
        match existing {
            Some(d) if d as usize == dim => Ok(()),
            Some(d) => Err(Error::InvalidInput(format!("{model_id} registered with dim {d}, got {dim}"))),
            None => {
                let name = format!("vec_{}_{}", kind.as_str(), &ContentHash::from_bytes(model_id.as_bytes()).0[..12]);
                conn.execute_batch(&format!(
                    "CREATE VIRTUAL TABLE {name} USING vec0(embedding float[{dim}] distance_metric=cosine)"
                ))?;
                conn.execute(
                    "INSERT INTO vec_tables (kind, model_id, table_name, dim) VALUES (?, ?, ?, ?)",
                    params![kind.as_str(), model_id, name, dim as i64],
                )?;
                Ok(())
            }
        }
    }

    pub(super) fn vec_table(&self, kind: VecKind, model_id: &str) -> Result<String> {
        self.conn()
            .query_row("SELECT table_name FROM vec_tables WHERE kind = ? AND model_id = ?", params![kind.as_str(), model_id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("vector table {} / {model_id}", kind.as_str())))
    }

    pub fn put_vector(&self, kind: VecKind, model_id: &str, h: &ContentHash, v: &[f32]) -> Result<()> {
        let table = self.vec_table(kind, model_id)?;
        let conn = self.conn();
        let rowid: i64 = conn.query_row("SELECT id FROM hashes WHERE content_hash = ?", [&h.0], |r| r.get(0))?;
        conn.execute(&format!("DELETE FROM {table} WHERE rowid = ?"), [rowid])?;
        conn.execute(&format!("INSERT INTO {table} (rowid, embedding) VALUES (?, ?)"), params![rowid, to_blob(v)])?;
        Ok(())
    }

    /// The stored vector for `h`, or `None` when it has none for this model.
    pub fn vector(&self, kind: VecKind, model_id: &str, h: &ContentHash) -> Result<Option<Vec<f32>>> {
        let table = match self.vec_table(kind, model_id) {
            Ok(t) => t,
            Err(Error::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let blob: Option<Vec<u8>> = self
            .conn()
            .query_row(
                &format!("SELECT v.embedding FROM {table} v JOIN hashes h ON h.id = v.rowid WHERE h.content_hash = ?"),
                [&h.0],
                |r| r.get(0),
            )
            .optional()?;
        Ok(blob.as_deref().map(from_blob))
    }

    /// Nearest neighbours as `(hash, cosine similarity)`, most similar first.
    pub fn knn(&self, kind: VecKind, model_id: &str, q: &[f32], k: usize) -> Result<Vec<(ContentHash, f32)>> {
        let table = self.vec_table(kind, model_id)?;
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT h.content_hash, v.distance FROM {table} v JOIN hashes h ON h.id = v.rowid
             WHERE v.embedding MATCH ? AND k = ? ORDER BY v.distance"
        ))?;
        let rows = stmt.query_map(params![to_blob(q), k as i64], |r| Ok((ContentHash(r.get(0)?), 1.0 - r.get::<_, f32>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
