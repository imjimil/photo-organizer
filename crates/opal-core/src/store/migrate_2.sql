CREATE TABLE thumbs (
    content_hash TEXT PRIMARY KEY,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL
);
CREATE TABLE favorites (
    content_hash TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL
);
CREATE TABLE albums (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE album_items (
    album_id INTEGER NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
    content_hash TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (album_id, content_hash)
);
ALTER TABLE images ADD COLUMN added_at INTEGER;
UPDATE images SET added_at = mtime;
CREATE INDEX idx_images_added ON images(added_at);
