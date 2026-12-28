use std::collections::HashMap;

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

    /// The stored vectors of `hashes`; those without one for this model are left out.
    pub fn vectors_of(&self, kind: VecKind, model_id: &str, hashes: &[ContentHash]) -> Result<HashMap<ContentHash, Vec<f32>>> {
        let table = match self.vec_table(kind, model_id) {
            Ok(t) => t,
            Err(Error::NotFound(_)) => return Ok(HashMap::new()),
            Err(e) => return Err(e),
        };
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("SELECT embedding FROM {table} WHERE rowid = (SELECT id FROM hashes WHERE content_hash = ?)"))?;
        let mut out = HashMap::with_capacity(hashes.len());
        for h in hashes {
            if let Some(b) = stmt.query_row([&h.0], |r| r.get::<_, Vec<u8>>(0)).optional()? {
                out.insert(h.clone(), from_blob(&b));
            }
        }
        Ok(out)
    }

    /// Up to `n` of the library's vectors, evenly spread over it. Empty for a model that has indexed nothing.
    pub fn sample_vectors(&self, kind: VecKind, model_id: &str, n: usize) -> Result<Vec<Vec<f32>>> {
        let table = match self.vec_table(kind, model_id) {
            Ok(t) => t,
            Err(Error::NotFound(_)) => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let conn = self.conn();
        let ids: Vec<i64> = conn.prepare(&format!("SELECT rowid FROM {table}"))?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut stmt = conn.prepare(&format!("SELECT embedding FROM {table} WHERE rowid = ?"))?;
        let picks = ids.len().min(n);
        (0..picks).map(|i| Ok(from_blob(&stmt.query_row([ids[i * ids.len() / picks]], |r| r.get::<_, Vec<u8>>(0))?))).collect()
    }

    /// Replaces `h`'s frames (any model's) with `frames`: `(seconds, L2-normalized vector)`.
    pub fn put_frames(&self, model_id: &str, h: &ContentHash, frames: &[(f64, Vec<f32>)]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM frames WHERE content_hash = ?", [&h.0])?;
        for (t, v) in frames {
            tx.execute("INSERT OR REPLACE INTO frames (content_hash, model_id, t, vector) VALUES (?, ?, ?, ?)", params![h.0, model_id, t, to_blob(v)])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Videos by their best frame for `q` (L2-normalized): `(hash, seconds, cosine similarity)`, best first.
    // shortcut: scans every frame per search (fine to a few thousand videos), move to a vec0 table if libraries hold more.
    pub fn frame_matches(&self, model_id: &str, q: &[f32], k: usize) -> Result<Vec<(ContentHash, f64, f32)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT content_hash, t, vector FROM frames WHERE model_id = ?")?;
        let mut best: HashMap<String, (f64, f32)> = HashMap::new();
        for row in stmt.query_map([model_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, Vec<u8>>(2)?)))? {
            let (h, t, blob) = row?;
            let sim: f32 = from_blob(&blob).iter().zip(q).map(|(a, b)| a * b).sum();
            let e = best.entry(h).or_insert((t, f32::NEG_INFINITY));
            if sim > e.1 {
                *e = (t, sim);
            }
        }
        let mut out: Vec<_> = best.into_iter().map(|(h, (t, s))| (ContentHash(h), t, s)).collect();
        out.sort_by(|a, b| b.2.total_cmp(&a.2));
        out.truncate(k);
        Ok(out)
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
