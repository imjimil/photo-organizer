//! File ▸ Import's history: each import, the library folder it copied into, and the content it brought in.
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};

use super::{now, Store};
use crate::error::Result;
use crate::types::{ContentHash, ImageId, SourceId};

/// One import, as the sidebar lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRow {
    pub id: i64,
    /// "phone", "photos" or "folder".
    pub kind: String,
    pub name: String,
    /// When it started, Unix seconds.
    pub at: i64,
    /// The library folder it copied into.
    pub source_id: SourceId,
    /// Photos and videos from it still in the library.
    pub count: usize,
    /// The folder it copied into; None for imports from before this history (nothing of theirs can be removed).
    pub folder: Option<PathBuf>,
}

/// Content of an import still in the library: some file holds it, or it isn't scanned yet (just copied). Gone
/// files don't count; an unplugged drive's still do.
const LIVE: &str = "(EXISTS (SELECT 1 FROM images i WHERE i.content_hash = x.content_hash AND i.deleted_at IS NULL)
                     OR NOT EXISTS (SELECT 1 FROM images i WHERE i.content_hash = x.content_hash))";

impl Store {
    /// Starts an import of `kind` named `name`, copying into `folder` inside library folder `source`.
    pub fn begin_import(&self, kind: &str, name: &str, source: &SourceId, folder: &Path) -> Result<i64> {
        let conn = self.conn();
        conn.execute("INSERT INTO imports (kind, name, at, source_id, folder) VALUES (?, ?, ?, ?, ?)", params![kind, name.trim(), now(), source.0, folder.to_string_lossy()])?;
        Ok(conn.last_insert_rowid())
    }

    /// What an import copied in. Content another import brought first stays that import's.
    pub fn add_import_items(&self, id: i64, hashes: &[ContentHash]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute("INSERT OR IGNORE INTO import_items (content_hash, import_id) VALUES (?, ?)", params![h.0, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Ends an import: one that brought nothing in is not kept. True when it stays.
    pub fn finish_import(&self, id: i64) -> Result<bool> {
        let conn = self.conn();
        let has: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM import_items WHERE import_id = ?)", [id], |r| r.get(0))?;
        if !has {
            conn.execute("DELETE FROM imports WHERE id = ?", [id])?;
        }
        Ok(has)
    }

    /// Imports that still have photos in the library, newest first.
    pub fn imports(&self) -> Result<Vec<ImportRow>> {
        let conn = self.conn();
        let mut q = conn.prepare(&format!(
            "SELECT m.id, m.kind, m.name, m.at, m.source_id, (SELECT COUNT(*) FROM import_items x WHERE x.import_id = m.id AND {LIVE}) AS n, m.folder
             FROM imports m WHERE n > 0 ORDER BY m.at DESC, m.id DESC"
        ))?;
        let rows = q.query_map([], |r| {
            Ok(ImportRow { id: r.get(0)?, kind: r.get(1)?, name: r.get(2)?, at: r.get(3)?, source_id: SourceId(r.get(4)?), count: r.get::<_, i64>(5)? as usize, folder: r.get::<_, Option<String>>(6)?.map(PathBuf::from) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename_import(&self, id: i64, name: &str) -> Result<()> {
        self.conn().execute("UPDATE imports SET name = ? WHERE id = ?", params![name.trim(), id])?;
        Ok(())
    }

    /// The copies an import made that are still there: its content, inside the folder it copied into (a copy
    /// moved elsewhere, or the same photo elsewhere, is not the import's to remove). Empty for imports from before
    /// this history.
    pub fn import_files(&self, id: i64) -> Result<Vec<(ImageId, PathBuf)>> {
        let conn = self.conn();
        let folder: Option<String> = conn.query_row("SELECT folder FROM imports WHERE id = ?", [id], |r| r.get(0)).optional()?.flatten();
        let Some(folder) = folder.map(PathBuf::from) else { return Ok(Vec::new()) };
        let mut q = conn.prepare(
            "SELECT i.id, s.path, i.rel_path, i.content_hash FROM import_items x JOIN imports m ON m.id = x.import_id
             JOIN images i ON i.content_hash = x.content_hash AND i.source_id = m.source_id AND i.deleted_at IS NULL
             JOIN sources s ON s.id = i.source_id WHERE x.import_id = ? ORDER BY i.id",
        )?;
        let rows = q.query_map([id], |r| Ok((ImageId(r.get(0)?), PathBuf::from(r.get::<_, String>(1)?).join(r.get::<_, String>(2)?), r.get::<_, String>(3)?)))?;
        let rows: Vec<(ImageId, PathBuf, String)> = rows.collect::<rusqlite::Result<_>>()?;
        // The import's copy is the first one scanned in the folder; later copies of the same photo there are the user's.
        let mut seen = std::collections::HashSet::new();
        Ok(rows.into_iter().filter(|(_, p, _)| p.starts_with(&folder)).filter(|(_, _, h)| seen.insert(h.clone())).map(|(i, p, _)| (i, p)).collect())
    }

    /// Forgets a removed import: its history, what Photos and phone imports remembered of its photos (so importing
    /// again brings them back), and the albums it came with that no longer hold anything.
    pub fn forget_import(&self, id: i64) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM photos_imported WHERE content_hash IN (SELECT content_hash FROM import_items WHERE import_id = ?)", [id])?;
        tx.execute(
            "DELETE FROM albums WHERE import_id = ? AND NOT EXISTS (SELECT 1 FROM album_items x WHERE x.album_id = albums.id AND EXISTS
               (SELECT 1 FROM images i WHERE i.content_hash = x.content_hash AND i.deleted_at IS NULL))",
            [id],
        )?;
        tx.execute("DELETE FROM import_items WHERE import_id = ?", [id])?;
        tx.execute("DELETE FROM imports WHERE id = ?", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// The import that brought this content in: its name, when, and its kind.
    pub fn import_of(&self, h: &ContentHash) -> Result<Option<(String, i64, String)>> {
        let conn = self.conn();
        Ok(conn.query_row("SELECT m.name, m.at, m.kind FROM import_items x JOIN imports m ON m.id = x.import_id WHERE x.content_hash = ?", [&h.0], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?)
    }

    /// Marks an album as having come with an import (an album that already has an import keeps it).
    pub fn tag_album_import(&self, album: i64, import: i64) -> Result<()> {
        self.conn().execute("UPDATE albums SET import_id = ? WHERE id = ? AND import_id IS NULL", params![import, album])?;
        Ok(())
    }
}
