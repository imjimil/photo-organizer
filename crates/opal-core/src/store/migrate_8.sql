-- Smart albums: a saved search, run whenever the album is opened.
CREATE TABLE smart_albums (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    query TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
