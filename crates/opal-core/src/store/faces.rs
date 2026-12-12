//! Faces and people. Faces belong to content (like marks), so every copy of a photo shows the same people.
use rusqlite::{params, OptionalExtension};

use super::vectors::{from_blob, to_blob};
use super::{first, Store, VISIBLE, WHEN};
use crate::error::Result;
use crate::faces::{Grouping, Seen};
use crate::types::{ContentHash, ImageId};

/// A face to keep: where it is (fractions of the edited picture), how sure the finder was, and who it looks like.
pub struct NewFace<'a> {
    pub rect: [f32; 4],
    pub score: f32,
    pub vector: &'a [f32],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: i64,
    pub name: Option<String>,
    pub hidden: bool,
    /// Visible photos they are in.
    pub photos: usize,
    /// Their clearest face, to show them by.
    pub cover: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FaceRow {
    pub id: i64,
    pub rect: [f32; 4],
    pub person: Option<i64>,
    pub name: Option<String>,
    /// The person is hidden from People.
    pub hidden: bool,
}

/// `" 3 7 "` → `[3, 7]`.
fn ids(text: &str) -> Vec<i64> {
    text.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}

impl Store {
    /// Replaces the faces of `h` with `faces`; returns the new faces' ids and the ids of the faces it replaced.
    pub fn put_faces(&self, h: &ContentHash, faces: &[NewFace]) -> Result<(Vec<i64>, Vec<i64>)> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let old: Vec<i64> = {
            let mut stmt = tx.prepare("SELECT id FROM faces WHERE content_hash = ?")?;
            let rows = stmt.query_map([&h.0], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        tx.execute("DELETE FROM faces WHERE content_hash = ?", [&h.0])?;
        let mut new = Vec::with_capacity(faces.len());
        for f in faces {
            let [x, y, w, hh] = f.rect;
            tx.execute(
                "INSERT INTO faces (content_hash, x, y, w, h, score, vector) VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![h.0, x, y, w, hh, f.score, to_blob(f.vector)],
            )?;
            new.push(tx.last_insert_rowid());
        }
        // Unnamed people left with no faces are gone (a name is kept: it is the user's).
        tx.execute("DELETE FROM people WHERE name IS NULL AND NOT EXISTS (SELECT 1 FROM faces f WHERE f.person = people.id)", [])?;
        tx.commit()?;
        Ok((new, old))
    }

    /// Every face, surest first, as grouping sees it.
    pub fn faces_for_grouping(&self) -> Result<Vec<Seen>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id, person, not_people, vector FROM faces ORDER BY score DESC, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(Seen { id: r.get(0)?, person: r.get(1)?, not: ids(&r.get::<_, String>(2)?), vector: from_blob(&r.get::<_, Vec<u8>>(3)?) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Writes what grouping decided, in one go.
    pub fn apply_grouping(&self, g: &Grouping) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (face, person) in &g.joins {
            tx.execute("UPDATE faces SET person = ? WHERE id = ? AND person IS NULL", params![person, face])?;
        }
        for members in &g.new_people {
            tx.execute("INSERT INTO people (name) VALUES (NULL)", [])?;
            let p = tx.last_insert_rowid();
            for face in members {
                tx.execute("UPDATE faces SET person = ? WHERE id = ? AND person IS NULL", params![p, face])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Groups faces that have no person yet (see [`crate::faces::group`]).
    pub fn regroup_faces(&self) -> Result<()> {
        let g = crate::faces::group(&self.faces_for_grouping()?, crate::faces::JOIN, crate::faces::MIN_NEW);
        self.apply_grouping(&g)
    }

    /// People in visible photos, named first (by name), then by how many photos they are in.
    pub fn people(&self) -> Result<Vec<Person>> {
        let sql = format!(
            "SELECT p.id, p.name, p.hidden, COUNT(DISTINCT f.content_hash),
                    (SELECT c.id FROM faces c WHERE c.person = p.id ORDER BY c.score * c.w * c.h DESC LIMIT 1)
             FROM people p JOIN faces f ON f.person = p.id
             WHERE EXISTS (SELECT 1 FROM images i JOIN sources s ON s.id = i.source_id WHERE i.content_hash = f.content_hash AND {VISIBLE})
             GROUP BY p.id
             ORDER BY p.name IS NULL, lower(p.name), COUNT(DISTINCT f.content_hash) DESC, p.id"
        );
        let conn = self.conn();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| {
            Ok(Person { id: r.get(0)?, name: r.get(1)?, hidden: r.get::<_, i64>(2)? != 0, photos: r.get::<_, i64>(3)? as usize, cover: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The person named `name` (any case), if any.
    pub fn person_named(&self, name: &str) -> Result<Option<i64>> {
        Ok(self.conn().query_row("SELECT id FROM people WHERE lower(name) = lower(?) ORDER BY id LIMIT 1", [name.trim()], |r| r.get(0)).optional()?)
    }

    /// Names a person (`None` or blank forgets the name). A name another person already has merges this person
    /// into that one; returns the person who carries the name.
    pub fn name_person(&self, id: i64, name: Option<&str>) -> Result<i64> {
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        if let Some(other) = name.map(|n| self.person_named(n)).transpose()?.flatten().filter(|&o| o != id) {
            self.merge_people(id, other)?;
            return Ok(other);
        }
        self.conn().execute("UPDATE people SET name = ? WHERE id = ?", params![name, id])?;
        Ok(id)
    }

    /// Moves every face of `from` to `into`, then forgets `from`.
    pub fn merge_people(&self, from: i64, into: i64) -> Result<()> {
        if from == into {
            return Ok(());
        }
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("UPDATE faces SET person = ? WHERE person = ?", params![into, from])?;
        tx.execute("DELETE FROM people WHERE id = ?", [from])?;
        tx.commit()?;
        Ok(())
    }

    pub fn hide_person(&self, id: i64, hidden: bool) -> Result<()> {
        self.conn().execute("UPDATE people SET hidden = ? WHERE id = ?", params![hidden, id])?;
        Ok(())
    }

    /// The faces that belong to `person`.
    pub fn person_faces(&self, person: i64) -> Result<Vec<i64>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT id FROM faces WHERE person = ? ORDER BY id")?;
        let rows = stmt.query_map([person], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Undo for "This isn't them" and for a merge: these faces are `person`'s again, no longer marked as not
    /// them. A person the change removed comes back with this name and state; one still there is left as is.
    pub fn restore_person(&self, person: i64, name: Option<&str>, hidden: bool, faces: &[i64]) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute("INSERT OR IGNORE INTO people (id, name, hidden) VALUES (?, ?, ?)", params![person, name, hidden])?;
        for f in faces {
            tx.execute("UPDATE faces SET person = ?1, not_people = replace(not_people, ' ' || ?1 || ' ', '') WHERE id = ?2", params![person, f])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// "This isn't them": takes `person`'s faces in these photos away from them, for good. Returns the faces
    /// taken, for undo.
    pub fn remove_from_person(&self, person: i64, hashes: &[ContentHash]) -> Result<Vec<i64>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut taken = Vec::new();
        for h in hashes {
            let mut stmt = tx.prepare("SELECT id FROM faces WHERE person = ? AND content_hash = ?")?;
            taken.extend(stmt.query_map(params![person, h.0], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
            drop(stmt);
            tx.execute(
                "UPDATE faces SET person = NULL, not_people = not_people || ' ' || ?1 || ' ' WHERE person = ?1 AND content_hash = ?2",
                params![person, h.0],
            )?;
        }
        tx.execute("DELETE FROM people WHERE id = ? AND name IS NULL AND NOT EXISTS (SELECT 1 FROM faces f WHERE f.person = people.id)", [person])?;
        tx.commit()?;
        Ok(taken)
    }

    /// One visible file per photo `person` is in, newest first.
    pub fn person_images(&self, person: i64) -> Result<Vec<ImageId>> {
        let sql = format!(
            "SELECT i.id FROM images i JOIN sources s ON s.id = i.source_id
             WHERE {VISIBLE} AND {} AND EXISTS (SELECT 1 FROM faces f WHERE f.content_hash = i.content_hash AND f.person = ?)
             ORDER BY {WHEN} DESC, i.id DESC",
            first("")
        );
        let conn = self.conn();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([person], |r| Ok(ImageId(r.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The names of the people in one photo.
    pub fn people_in(&self, h: &ContentHash) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT DISTINCT p.name FROM faces f JOIN people p ON p.id = f.person WHERE f.content_hash = ? AND p.name IS NOT NULL")?;
        let rows = stmt.query_map([&h.0], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every name the user gave a person.
    pub fn person_names(&self) -> Result<Vec<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT name FROM people WHERE name IS NOT NULL AND hidden = 0 ORDER BY length(name) DESC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The faces in one photo, left to right.
    pub fn faces_in(&self, h: &ContentHash) -> Result<Vec<FaceRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT f.id, f.x, f.y, f.w, f.h, f.person, p.name, COALESCE(p.hidden, 0) FROM faces f LEFT JOIN people p ON p.id = f.person
             WHERE f.content_hash = ? ORDER BY f.x",
        )?;
        let rows = stmt.query_map([&h.0], |r| Ok(FaceRow { id: r.get(0)?, rect: [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?], person: r.get(5)?, name: r.get(6)?, hidden: r.get::<_, i64>(7)? != 0 }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Forgets every face and person, and that any photo was looked at for faces (People turned off).
    pub fn clear_faces(&self) -> Result<Vec<i64>> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let ids: Vec<i64> = {
            let mut stmt = tx.prepare("SELECT id FROM faces")?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        tx.execute_batch("DELETE FROM faces; DELETE FROM people; DELETE FROM stage_status WHERE stage = 'faces';")?;
        tx.commit()?;
        Ok(ids)
    }
}
