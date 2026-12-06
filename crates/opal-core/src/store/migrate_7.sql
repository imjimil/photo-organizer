-- Star ratings (0-5) and pick/reject flags, keyed by content like favorites.
CREATE TABLE marks (
    content_hash TEXT PRIMARY KEY,
    rating INTEGER NOT NULL DEFAULT 0,
    flag INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);
