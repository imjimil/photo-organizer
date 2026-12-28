//! A model's vectors held in memory, so a search measures every photo at once instead of reading them all from the
//! database. Two bytes a value instead of four: about 2.3 KB a photo. One byte
//! was no faster and cost the quote set 0.008 nDCG@10.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use rayon::prelude::*;
use rusqlite::{params, OptionalExtension};

use super::vectors::from_blob;
use super::Store;
use crate::error::{Error, Result};
use crate::search::score::word_gate;
use crate::types::{ContentHash, VecKind};

/// Steps from 0 to a vector's largest value: fine enough to rank like floats, and no sum of products overflows an
/// `i32`, whatever the size of the model.
const STEPS: f32 = 1023.0;

/// The matrices read so far, by what they hold and the model that made them.
pub(super) type Loaded = HashMap<(VecKind, String), Arc<RwLock<Matrix>>>;

/// Vectors by photo, keyed by the row id of its content (`hashes.id`).
#[derive(Default)]
pub struct Matrix {
    dim: usize,
    ids: Vec<i64>,
    rows: HashMap<i64, usize>,
    data: Vec<i16>,
    /// What one step of a row is worth.
    steps: Vec<f32>,
    /// For words: how much each photo's text counts (`word_gate`).
    gates: Vec<f32>,
}

impl Matrix {
    pub fn ids(&self) -> &[i64] {
        &self.ids
    }

    pub fn row(&self, id: i64) -> Option<usize> {
        self.rows.get(&id).copied()
    }

    pub fn gate(&self, row: usize) -> f32 {
        self.gates[row]
    }

    /// The cosine of `q` (a unit vector) with every row, in row order.
    pub fn cosines(&self, q: &[f32]) -> Vec<f32> {
        if self.ids.is_empty() || q.len() != self.dim {
            return vec![0.0; self.ids.len()];
        }
        let step = q.iter().fold(0f32, |m, x| m.max(x.abs())).max(f32::MIN_POSITIVE) / STEPS;
        let q: Vec<i16> = q.iter().map(|x| (x / step).round() as i16).collect();
        let dot = |row: &[i16]| row.iter().zip(&q).map(|(a, b)| i32::from(*a) * i32::from(*b)).sum::<i32>() as f32;
        self.data.par_chunks_exact(self.dim).with_min_len(512).zip(&self.steps).map(|(row, s)| dot(row) * s * step).collect()
    }

    fn put(&mut self, id: i64, v: &[f32], gate: f32) {
        let step = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(f32::MIN_POSITIVE) / STEPS;
        let values = v.iter().map(|x| (x / step).round() as i16);
        if let Some(&r) = self.rows.get(&id) {
            self.data[r * self.dim..(r + 1) * self.dim].iter_mut().zip(values).for_each(|(d, b)| *d = b);
            (self.steps[r], self.gates[r]) = (step, gate);
        } else {
            self.rows.insert(id, self.ids.len());
            self.ids.push(id);
            self.data.extend(values);
            self.steps.push(step);
            self.gates.push(gate);
        }
    }

    /// The last row takes the removed one's place.
    pub(super) fn remove(&mut self, id: i64) {
        let Some(r) = self.rows.remove(&id) else { return };
        let last = self.ids.len() - 1;
        if r != last {
            self.data.copy_within(last * self.dim.., r * self.dim);
            self.rows.insert(self.ids[last], r);
        }
        self.data.truncate(last * self.dim);
        self.ids.swap_remove(r);
        self.steps.swap_remove(r);
        self.gates.swap_remove(r);
    }
}

impl Store {
    /// The vectors of `(kind, model_id)`, read into memory on first use and kept in step with the database until
    /// [`Store::forget_matrices`]. Empty for a model that has indexed nothing.
    pub fn matrix(&self, kind: VecKind, model_id: &str) -> Result<Arc<RwLock<Matrix>>> {
        // Held while reading, so a vector stored meanwhile is either read here or put in after.
        let mut all = self.matrices.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(m) = all.get(&(kind, model_id.to_string())) {
            return Ok(m.clone());
        }
        let table = match self.vec_table(kind, model_id) {
            Ok(t) => t,
            Err(Error::NotFound(_)) => return Ok(Arc::default()),
            Err(e) => return Err(e),
        };
        let m = Arc::new(RwLock::new(self.read_matrix(kind, model_id, &table)?));
        all.insert((kind, model_id.to_string()), m.clone());
        Ok(m)
    }

    /// Frees the memory; the next search reads them again.
    pub fn forget_matrices(&self) {
        self.matrices.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }

    /// Reads sqlite-vec's own chunk tables: one row at a time through the virtual table takes 0.2 ms a photo.
    fn read_matrix(&self, kind: VecKind, model_id: &str, table: &str) -> Result<Matrix> {
        let conn = self.conn();
        let dim = conn.query_row("SELECT dim FROM vec_tables WHERE kind = ? AND model_id = ?", params![kind.as_str(), model_id], |r| r.get::<_, i64>(0))? as usize;
        let mut chunks: HashMap<i64, Vec<(i64, usize)>> = HashMap::new();
        let mut stmt = conn.prepare(&format!("SELECT rowid, chunk_id, chunk_offset FROM {table}_rowids"))?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
            let (id, chunk, at) = row?;
            chunks.entry(chunk).or_default().push((id, at as usize));
        }
        let mut gates: HashMap<i64, f32> = HashMap::new();
        if kind == VecKind::TextQuote {
            let mut stmt = conn.prepare("SELECT h.id, o.text FROM ocr o JOIN hashes h ON h.content_hash = o.content_hash WHERE o.text <> ''")?;
            for row in stmt.query_map([], |r| Ok((r.get(0)?, word_gate(&r.get::<_, String>(1)?))))? {
                let (id, gate) = row?;
                gates.insert(id, gate);
            }
        }
        let mut m = Matrix { dim, ..Default::default() };
        let mut stmt = conn.prepare(&format!("SELECT rowid, vectors FROM {table}_vector_chunks00"))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let blob = row.get_ref(1)?.as_blob().map_err(|e| Error::Db(e.to_string()))?;
            for (id, at) in chunks.remove(&row.get(0)?).unwrap_or_default() {
                let bytes = blob.get(at * dim * 4..(at + 1) * dim * 4).ok_or_else(|| Error::Db(format!("{table}: a chunk is too short")))?;
                m.put(id, &from_blob(bytes), gates.get(&id).copied().unwrap_or(0.0));
            }
        }
        Ok(m)
    }

    /// Keeps a loaded matrix in step with a vector just stored. Call without holding the connection.
    pub(super) fn matrix_put(&self, kind: VecKind, model_id: &str, id: i64, v: &[f32]) -> Result<()> {
        let all = self.matrices.lock().unwrap_or_else(|p| p.into_inner());
        let Some(m) = all.get(&(kind, model_id.to_string())) else { return Ok(()) };
        let text: Option<String> = if kind == VecKind::TextQuote {
            self.conn().query_row("SELECT o.text FROM ocr o JOIN hashes h ON h.content_hash = o.content_hash WHERE h.id = ?", [id], |r| r.get(0)).optional()?
        } else {
            None
        };
        m.write().unwrap_or_else(|p| p.into_inner()).put(id, v, text.map_or(0.0, |t| word_gate(&t)));
        Ok(())
    }

    /// A photo's words changed: what they meant no longer counts.
    pub(super) fn matrix_forget_words(&self, h: &ContentHash) -> Result<()> {
        let all = self.matrices.lock().unwrap_or_else(|p| p.into_inner());
        let words: Vec<_> = all.iter().filter(|(k, _)| k.0 == VecKind::TextQuote).map(|(_, m)| m).collect();
        if let (false, Some(id)) = (words.is_empty(), self.ids_of(std::slice::from_ref(h))?.get(h)) {
            words.iter().for_each(|m| m.write().unwrap_or_else(|p| p.into_inner()).remove(*id));
        }
        Ok(())
    }

    /// The row ids that key vectors and matrices.
    pub fn ids_of(&self, hashes: &[ContentHash]) -> Result<HashMap<ContentHash, i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id FROM hashes WHERE content_hash = ?")?;
        let mut out = HashMap::with_capacity(hashes.len());
        for h in hashes {
            if let Some(id) = stmt.query_row([&h.0], |r| r.get(0)).optional()? {
                out.insert(h.clone(), id);
            }
        }
        Ok(out)
    }

    pub fn hash_of(&self, id: i64) -> Result<Option<ContentHash>> {
        Ok(self.conn().query_row("SELECT content_hash FROM hashes WHERE id = ?", [id], |r| Ok(ContentHash(r.get(0)?))).optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ImageFile;
    use crate::types::ContentHash;

    /// Unit vectors that differ for every `i`.
    fn vector(i: usize) -> Vec<f32> {
        let v: Vec<f32> = (0..24).map(|d| ((i * 31 + d * 17) % 101) as f32 / 50.0 - 1.0).collect();
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        v.into_iter().map(|x| x / n).collect()
    }

    /// `n` photos with looks, more than fit in one of sqlite-vec's chunks when `n` is over 1024.
    fn library(n: usize) -> (Store, Vec<ContentHash>) {
        let store = Store::open_in_memory().unwrap();
        let src = store.add_source("lib", std::path::Path::new("/lib")).unwrap();
        store.ensure_vec_table(VecKind::Image, "img", 24).unwrap();
        let hashes = (0..n)
            .map(|i| {
                let h = ContentHash::from_bytes(&i.to_le_bytes());
                store.upsert_image(&ImageFile { source_id: src.clone(), rel_path: format!("{i}"), content_hash: h.clone(), size: 1, mtime: 1, width: None, height: None }).unwrap();
                store.put_vector(VecKind::Image, "img", &h, &vector(i)).unwrap();
                h
            })
            .collect();
        (store, hashes)
    }

    #[test]
    fn holds_every_stored_vector_closely() {
        let (store, hashes) = library(1100);
        let ids = store.ids_of(&hashes).unwrap();
        let m = store.matrix(VecKind::Image, "img").unwrap();
        let m = m.read().unwrap();
        assert_eq!(m.ids().len(), 1100);
        let q = vector(7);
        let got = m.cosines(&q);
        for (i, h) in hashes.iter().enumerate() {
            let want: f32 = vector(i).iter().zip(&q).map(|(a, b)| a * b).sum();
            assert!((got[m.row(ids[h]).unwrap()] - want).abs() < 0.001, "photo {i}");
        }
    }

    #[test]
    fn follows_the_store() {
        let (store, hashes) = library(3);
        let m = store.matrix(VecKind::Image, "img").unwrap();
        let ids = store.ids_of(&hashes).unwrap();
        store.put_vector(VecKind::Image, "img", &hashes[0], &vector(50)).unwrap();
        let at = |h: &ContentHash| {
            let m = m.read().unwrap();
            m.cosines(&vector(50))[m.row(ids[h]).unwrap()]
        };
        assert!((at(&hashes[0]) - 1.0).abs() < 0.01);
        assert_eq!(m.read().unwrap().ids().len(), 3, "replaced, not added");
        m.write().unwrap().remove(ids[&hashes[0]]);
        assert_eq!(m.read().unwrap().row(ids[&hashes[0]]), None);
        let want: f32 = vector(2).iter().zip(&vector(50)).map(|(a, b)| a * b).sum();
        assert!((at(&hashes[2]) - want).abs() < 0.01, "the last row moved into the gap");
    }

    #[test]
    fn a_model_that_read_nothing_is_empty() {
        let (store, _) = library(1);
        let m = store.matrix(VecKind::Image, "another").unwrap();
        assert!(m.read().unwrap().cosines(&vector(1)).is_empty());
    }
}
