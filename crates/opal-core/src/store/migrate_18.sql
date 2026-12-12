-- What File ▸ Import from Photos Library… already brought in: Photos' id for each item and its content, so a
-- re-run downloads only what's new.
CREATE TABLE photos_imported (
    local_id TEXT PRIMARY KEY,
    content_hash TEXT NOT NULL
);
