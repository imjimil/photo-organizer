//! Favorites and albums, keyed by content so they survive renames, moves and copies.
use rusqlite::{params, OptionalExtension};

use super::{now, Album, Flag, SmartAlbum, Store};
use crate::error::Result;
use crate::types::ContentHash;

impl Store {
    /// The note on this content, trimmed; an empty note removes it.
    pub fn set_note(&self, h: &ContentHash, note: &str) -> Result<()> {
        let note = note.trim();
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM fts_notes WHERE content_hash = ?", [&h.0])?;
        if note.is_empty() {
            tx.execute("DELETE FROM notes WHERE content_hash = ?", [&h.0])?;
        } else {
            tx.execute(
                "INSERT INTO notes (content_hash, note, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (content_hash) DO UPDATE SET note = ?2, updated_at = ?3 WHERE note <> ?2",
                params![h.0, note, now()],
            )?;
            tx.execute("INSERT INTO fts_notes (content_hash, text) VALUES (?, ?)", params![h.0, super::fts::squash(note)])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn note(&self, h: &ContentHash) -> Result<Option<String>> {
        Ok(self.conn().query_row("SELECT note FROM notes WHERE content_hash = ?", [&h.0], |r| r.get(0)).optional()?)
    }

    /// How many contents have sidecars out of date.
    pub fn xmp_dirty_count(&self) -> Result<usize> {
        Ok(self.conn().query_row("SELECT COUNT(*) FROM xmp_dirty", [], |r| r.get::<_, i64>(0))? as usize)
    }

    /// Up to `limit` contents whose sidecars need writing. They stay queued until `finish_xmp`.
    pub fn pending_xmp(&self, limit: usize) -> Result<Vec<ContentHash>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT content_hash FROM xmp_dirty LIMIT ?")?;
        let rows = stmt.query_map([limit as i64], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<String>>>()?.into_iter().map(ContentHash).collect())
    }

    /// Takes `h` off the queue after its sidecars were written with `written`, unless something changed while
    /// they were. Deleting first and comparing after means a change at any moment either queues `h` itself (the
    /// row is gone) or shows in the comparison.
    pub fn finish_xmp(&self, h: &ContentHash, written: &crate::library::xmp::Props) -> Result<()> {
        self.conn().execute("DELETE FROM xmp_dirty WHERE content_hash = ?", [&h.0])?;
        if self.xmp_props(h)? != *written {
            self.mark_xmp_dirty(std::slice::from_ref(h))?;
        }
        Ok(())
    }

    /// Queues these contents' sidecars to be written again (a retry after a failure).
    pub fn mark_xmp_dirty(&self, hashes: &[ContentHash]) -> Result<()> {
        let conn = self.conn();
        for h in hashes {
            conn.execute("INSERT OR IGNORE INTO xmp_dirty (content_hash) VALUES (?)", [&h.0])?;
        }
        Ok(())
    }

    /// Every visible content, queued to have its sidecars written ("write for all photos").
    pub fn mark_all_xmp_dirty(&self) -> Result<usize> {
        let sql = format!(
            "INSERT INTO xmp_dirty SELECT DISTINCT i.content_hash FROM images i JOIN sources s ON s.id = i.source_id
             WHERE {} AND NOT EXISTS (SELECT 1 FROM xmp_dirty d WHERE d.content_hash = i.content_hash)",
            super::VISIBLE
        );
        self.conn().execute(&sql, [])?;
        self.xmp_dirty_count()
    }

    /// What this content's sidecars should say (see `library::xmp`).
    pub fn xmp_props(&self, h: &ContentHash) -> Result<crate::library::xmp::Props> {
        use crate::library::xmp::{region_in_file, OpalProps, Props, Region};
        let (rating, flag, turns, crop, adjust): (i64, i64, i64, Option<String>, Option<String>) = self
            .conn()
            .query_row("SELECT rating, flag, turns, crop, adjust FROM marks WHERE content_hash = ?", [&h.0], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .optional()?
            .unwrap_or_default();
        let edit = super::Edit::from_columns(turns, crop, adjust);
        let orientation = self.facts(h)?.map_or(1, |f| f.orientation);
        let regions: Vec<Region> = self
            .faces_in(h)?
            .into_iter()
            .filter(|f| !f.hidden)
            .filter_map(|f| Some(Region { name: f.name?, rect: region_in_file(f.rect, edit.turns, edit.crop, orientation) }))
            .collect();
        // Regions are measured on the stored pixels; the store keeps the upright size.
        let size = self.images_for_hash(h)?.into_iter().find_map(|r| Some((r.file.width?, r.file.height?))).map(|(w, h)| if orientation >= 5 { (h, w) } else { (w, h) });
        let reject = flag == Flag::Reject.to_i64();
        Ok(Props {
            rating: if reject { Some(-1) } else { (rating > 0).then_some(rating.min(5) as i8) },
            tags: self.tags_for(h)?,
            note: self.note(h)?,
            size: size.filter(|_| !regions.is_empty()),
            regions,
            opal: OpalProps {
                favorite: self.is_favorite(h)?,
                flag: flag.clamp(-1, 1) as i8,
                stars: if reject { rating.clamp(0, 5) as u8 } else { 0 },
                turns: edit.turns,
                crop: edit.crop,
                adjust: (edit.adjust != [0.0; 4]).then_some(edit.adjust),
            },
        })
    }

    /// Photos library items already imported: Photos' id → content.
    pub fn photos_imported(&self) -> Result<std::collections::HashMap<String, ContentHash>> {
        let conn = self.conn();
        let mut q = conn.prepare("SELECT local_id, content_hash FROM photos_imported")?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, ContentHash(r.get(1)?))))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn remember_photos_imported(&self, items: &[(String, ContentHash)]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (id, h) in items {
            tx.execute("INSERT OR REPLACE INTO photos_imported (local_id, content_hash) VALUES (?, ?)", params![id, h.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_favorite(&self, hashes: &[ContentHash], on: bool) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            if on {
                tx.execute("INSERT OR IGNORE INTO favorites (content_hash, added_at) VALUES (?, ?)", params![h.0, now()])?;
            } else {
                tx.execute("DELETE FROM favorites WHERE content_hash = ?", [&h.0])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Hides contents from everything but the Hidden album, or shows them again.
    pub fn set_hidden(&self, hashes: &[ContentHash], on: bool) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            if on {
                tx.execute("INSERT OR IGNORE INTO hidden (content_hash, hidden_at) VALUES (?, ?)", params![h.0, now()])?;
            } else {
                tx.execute("DELETE FROM hidden WHERE content_hash = ?", [&h.0])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// How many hidden contents some visible-but-for-hiding file still holds.
    pub fn hidden_count(&self) -> Result<usize> {
        let sql = format!("SELECT COUNT(DISTINCT i.content_hash) FROM images i JOIN sources s ON s.id = i.source_id JOIN hidden h ON h.content_hash = i.content_hash WHERE {}", super::SHOWN);
        Ok(self.conn().query_row(&sql, [], |r| r.get::<_, i64>(0))? as usize)
    }

    /// Stars for every copy of these contents; above 5 counts as 5.
    pub fn set_rating(&self, hashes: &[ContentHash], stars: u8) -> Result<()> {
        self.set_mark(hashes, "rating", i64::from(stars.min(5)))
    }

    /// A Pick in a burst becomes its cover.
    pub fn set_flag(&self, hashes: &[ContentHash], flag: Flag) -> Result<()> {
        self.set_mark(hashes, "flag", flag.to_i64())?;
        if flag == Flag::Pick {
            let conn = self.conn();
            for h in hashes {
                conn.execute("UPDATE bursts SET cover = (content_hash = ?1) WHERE burst = (SELECT burst FROM bursts WHERE content_hash = ?1)", [&h.0])?;
            }
        }
        Ok(())
    }

    /// Turns each photo by `quarters` (clockwise; negative is counter-clockwise) and queues what reads its
    /// pixels (text, its meaning, its look) to run again on the turned picture. Returns the new turns.
    pub fn turn(&self, hashes: &[ContentHash], quarters: i8) -> Result<Vec<u8>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut out = Vec::with_capacity(hashes.len());
        for h in hashes {
            let (turns, crop): (i64, Option<String>) = tx.query_row(
                "INSERT INTO marks (content_hash, turns, updated_at) VALUES (?1, (4 + ?2 % 4) % 4, ?3)
                 ON CONFLICT (content_hash) DO UPDATE SET turns = (turns + 4 + ?2 % 4) % 4, updated_at = ?3
                 RETURNING turns, crop",
                params![h.0, i64::from(quarters), now()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            // The crop turns with the picture: a quarter clockwise maps (x, y) to (1 - y - h, x).
            if let Some(mut c) = super::Edit::from_columns(0, crop, None).crop {
                for _ in 0..i64::from(quarters).rem_euclid(4) {
                    let [x, y, w, h] = c;
                    c = [1.0 - y - h, x, h, w];
                }
                tx.execute("UPDATE marks SET crop = ? WHERE content_hash = ?", params![super::Edit::crop_column(Some(c)), h.0])?;
            }
            tx.execute("DELETE FROM stage_status WHERE content_hash = ? AND stage IN ('ocr', 'text_embed', 'image_embed', 'image_next', 'faces')", [&h.0])?;
            out.push(turns as u8);
        }
        tx.commit()?;
        Ok(out)
    }

    /// Crops each photo to `crop` (`[x, y, w, h]`, fractions of the turned picture; `None` shows it whole) and
    /// queues what reads its pixels to run again.
    pub fn set_crop(&self, hashes: &[ContentHash], crop: Option<[f32; 4]>) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute(
                "INSERT INTO marks (content_hash, crop, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (content_hash) DO UPDATE SET crop = ?2, updated_at = ?3",
                params![h.0, super::Edit::crop_column(crop), now()],
            )?;
            tx.execute("DELETE FROM stage_status WHERE content_hash = ? AND stage IN ('ocr', 'text_embed', 'image_embed', 'image_next', 'faces')", [&h.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Sets light and color (`[light, contrast, color, warmth]`, each −1 to 1); all 0 is as taken. What the
    /// models read is left as is: the words and things in a photo do not change with its light.
    pub fn set_adjust(&self, hashes: &[ContentHash], adjust: [f32; 4]) -> Result<()> {
        let text = (adjust != [0.0; 4]).then(|| adjust.map(|v| v.clamp(-1.0, 1.0).to_string()).join(" "));
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute(
                "INSERT INTO marks (content_hash, adjust, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (content_hash) DO UPDATE SET adjust = ?2, updated_at = ?3",
                params![h.0, text, now()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn set_mark(&self, hashes: &[ContentHash], column: &str, value: i64) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let sql = format!(
            "INSERT INTO marks (content_hash, {column}, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (content_hash) DO UPDATE SET {column} = ?2, updated_at = ?3"
        );
        for h in hashes {
            tx.execute(&sql, params![h.0, value, now()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn create_album(&self, name: &str) -> Result<i64> {
        let conn = self.conn();
        conn.execute("INSERT INTO albums (name, created_at) VALUES (?, ?)", params![name.trim(), now()])?;
        Ok(conn.last_insert_rowid())
    }

    /// Tags these contents; a tag already used keeps its first spelling ("Beach", not "beach").
    /// Tags these contents. Returns, per tag as spelled in the library, the contents that didn't have it yet:
    /// what an undo takes back.
    pub fn add_tags(&self, hashes: &[ContentHash], tags: &[&str]) -> Result<Vec<(String, Vec<ContentHash>)>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut added = Vec::new();
        for t in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            let spelled: String = tx.query_row("SELECT tag FROM tags WHERE tag = ? LIMIT 1", [t], |r| r.get(0)).optional()?.unwrap_or_else(|| t.to_string());
            let mut new = Vec::new();
            for h in hashes {
                if tx.execute("INSERT OR IGNORE INTO tags (content_hash, tag, added_at) VALUES (?, ?, ?)", params![h.0, spelled, now()])? > 0 {
                    new.push(h.clone());
                }
            }
            if !new.is_empty() {
                added.push((spelled, new));
            }
        }
        tx.commit()?;
        Ok(added)
    }

    pub fn remove_tag(&self, hashes: &[ContentHash], tag: &str) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute("DELETE FROM tags WHERE content_hash = ? AND tag = ?", params![h.0, tag.trim()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn tags_for(&self, h: &ContentHash) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT tag FROM tags WHERE content_hash = ? ORDER BY tag")?;
        let rows = stmt.query_map([&h.0], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every tag with how many contents carry it, by name.
    pub fn all_tags(&self) -> Result<Vec<(String, usize)>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT MIN(tag), COUNT(*) FROM tags GROUP BY tag ORDER BY tag")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_smart_album(&self, name: &str, query: &str) -> Result<i64> {
        let conn = self.conn();
        conn.execute("INSERT INTO smart_albums (name, query, created_at) VALUES (?, ?, ?)", params![name.trim(), query.trim(), now()])?;
        Ok(conn.last_insert_rowid())
    }

    /// By name, case-insensitively, like the sidebar's albums.
    pub fn smart_albums(&self) -> Result<Vec<SmartAlbum>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id, name, query FROM smart_albums ORDER BY name COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| Ok(SmartAlbum { id: r.get(0)?, name: r.get(1)?, query: r.get(2)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename_smart_album(&self, id: i64, name: &str) -> Result<()> {
        self.conn().execute("UPDATE smart_albums SET name = ? WHERE id = ?", params![name.trim(), id])?;
        Ok(())
    }

    pub fn delete_smart_album(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM smart_albums WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn rename_album(&self, id: i64, name: &str) -> Result<()> {
        self.conn().execute("UPDATE albums SET name = ? WHERE id = ?", params![name.trim(), id])?;
        Ok(())
    }

    pub fn delete_album(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM albums WHERE id = ?", [id])?;
        Ok(())
    }

    /// Albums by name, with the number of visible items and the most recently added item as cover.
    pub fn albums(&self) -> Result<Vec<Album>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.name,
                    (SELECT COUNT(*) FROM album_items x WHERE x.album_id = a.id
                       AND EXISTS (SELECT 1 FROM images i JOIN sources s ON s.id = i.source_id
                                   WHERE i.content_hash = x.content_hash AND i.deleted_at IS NULL AND s.enabled = 1 AND s.online = 1)),
                    (SELECT content_hash FROM album_items x WHERE x.album_id = a.id ORDER BY added_at DESC LIMIT 1)
             FROM albums a ORDER BY a.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Album { id: r.get(0)?, name: r.get(1)?, count: r.get::<_, i64>(2)? as usize, cover: r.get::<_, Option<String>>(3)?.map(ContentHash) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds contents to an album. Returns those that weren't in it yet: what an undo takes back.
    pub fn add_to_album(&self, id: i64, hashes: &[ContentHash]) -> Result<Vec<ContentHash>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut new = Vec::new();
        for h in hashes {
            if tx.execute("INSERT OR IGNORE INTO album_items (album_id, content_hash, added_at) VALUES (?, ?, ?)", params![id, h.0, now()])? > 0 {
                new.push(h.clone());
            }
        }
        tx.commit()?;
        Ok(new)
    }

    pub fn remove_from_album(&self, id: i64, hashes: &[ContentHash]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for h in hashes {
            tx.execute("DELETE FROM album_items WHERE album_id = ? AND content_hash = ?", params![id, h.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn albums_for(&self, h: &ContentHash) -> Result<Vec<i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT album_id FROM album_items WHERE content_hash = ? ORDER BY album_id")?;
        let rows = stmt.query_map([&h.0], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn is_favorite(&self, h: &ContentHash) -> Result<bool> {
        Ok(self.conn().query_row("SELECT 1 FROM favorites WHERE content_hash = ?", [&h.0], |_| Ok(())).optional()?.is_some())
    }
}
