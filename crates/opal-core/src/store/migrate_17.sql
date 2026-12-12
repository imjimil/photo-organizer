-- Notes: one free-text note per content, searchable like the words in a photo.
CREATE TABLE notes (
    content_hash TEXT PRIMARY KEY,
    note TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE VIRTUAL TABLE fts_notes USING fts5(content_hash UNINDEXED, text, tokenize = 'trigram');

-- Content whose XMP sidecars are out of date (see `jobs::sidecars`). Triggers fill it for every change that a
-- sidecar carries, so no command has to remember to. They skip known rows rather than use OR IGNORE, which an
-- outer statement's own conflict clause would override.
CREATE TABLE xmp_dirty (content_hash TEXT PRIMARY KEY);
CREATE TRIGGER xmp_marks_ins AFTER INSERT ON marks BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_marks_upd AFTER UPDATE ON marks BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_fav_ins AFTER INSERT ON favorites BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_fav_del AFTER DELETE ON favorites BEGIN INSERT INTO xmp_dirty SELECT OLD.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = OLD.content_hash); END;
CREATE TRIGGER xmp_tags_ins AFTER INSERT ON tags BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_tags_del AFTER DELETE ON tags BEGIN INSERT INTO xmp_dirty SELECT OLD.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = OLD.content_hash); END;
CREATE TRIGGER xmp_notes_ins AFTER INSERT ON notes BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_notes_upd AFTER UPDATE ON notes BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_notes_del AFTER DELETE ON notes BEGIN INSERT INTO xmp_dirty SELECT OLD.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = OLD.content_hash); END;
CREATE TRIGGER xmp_faces_person AFTER UPDATE OF person ON faces BEGIN INSERT INTO xmp_dirty SELECT NEW.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = NEW.content_hash); END;
CREATE TRIGGER xmp_faces_del AFTER DELETE ON faces WHEN OLD.person IS NOT NULL BEGIN INSERT INTO xmp_dirty SELECT OLD.content_hash WHERE NOT EXISTS (SELECT 1 FROM xmp_dirty WHERE content_hash = OLD.content_hash); END;
CREATE TRIGGER xmp_people_upd AFTER UPDATE OF name, hidden ON people
BEGIN INSERT INTO xmp_dirty SELECT DISTINCT f.content_hash FROM faces f WHERE f.person = NEW.id AND NOT EXISTS (SELECT 1 FROM xmp_dirty d WHERE d.content_hash = f.content_hash); END;
