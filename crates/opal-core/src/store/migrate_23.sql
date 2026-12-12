-- File ▸ Import's history: each import (an iPhone, the Photos library, a card or folder), the library folder it
-- copied into, and the content it brought in. A photo belongs to the import that first copied it.
CREATE TABLE imports (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    at INTEGER NOT NULL,
    source_id TEXT NOT NULL,
    -- The folder it copied into: Remove Import touches nothing outside it. NULL for imports from before this
    -- history, whose copies can't be told from what was already there.
    folder TEXT
);
CREATE TABLE import_items (
    content_hash TEXT PRIMARY KEY,
    import_id INTEGER NOT NULL REFERENCES imports(id) ON DELETE CASCADE
);
CREATE INDEX idx_import_items ON import_items(import_id);
-- The import an album came with (Photos' albums), so removing the import takes the album along once it's empty.
ALTER TABLE albums ADD COLUMN import_id INTEGER;

-- backfill: Photos and phone imports made before this history, from what they remembered, to browse (never to
-- remove: photos_imported also lists what was already in the library). Only what sits in day folders counts.
CREATE TEMP TABLE old_imports AS
SELECT CASE WHEN p.local_id LIKE 'phone:%' THEN 'phone' ELSE 'photos' END AS kind, p.content_hash, i.source_id, i.added_at
FROM photos_imported p JOIN images i ON i.content_hash = p.content_hash AND i.deleted_at IS NULL
WHERE i.rel_path GLOB '[0-9][0-9][0-9][0-9]/[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]/*';
INSERT INTO imports (kind, name, at, source_id)
SELECT o.kind, CASE o.kind WHEN 'phone' THEN 'iPhone' ELSE 'Photos Library' END, MIN(o.added_at),
       (SELECT source_id FROM old_imports x WHERE x.kind = o.kind GROUP BY source_id ORDER BY COUNT(*) DESC LIMIT 1)
FROM old_imports o GROUP BY o.kind;
INSERT OR IGNORE INTO import_items (content_hash, import_id)
SELECT DISTINCT o.content_hash, m.id FROM old_imports o JOIN imports m ON m.kind = o.kind AND m.source_id = o.source_id;
UPDATE albums SET import_id = (SELECT id FROM imports WHERE kind = 'photos')
WHERE import_id IS NULL AND EXISTS (SELECT 1 FROM album_items a WHERE a.album_id = albums.id)
  AND NOT EXISTS (SELECT 1 FROM album_items a WHERE a.album_id = albums.id
                  AND a.content_hash NOT IN (SELECT content_hash FROM import_items WHERE import_id = (SELECT id FROM imports WHERE kind = 'photos')));
DROP TABLE old_imports;
