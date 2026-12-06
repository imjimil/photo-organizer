CREATE TABLE sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    enabled INTEGER NOT NULL DEFAULT 1,
    online INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    last_scan_at INTEGER
);
CREATE TABLE hashes (
    id INTEGER PRIMARY KEY,
    content_hash TEXT NOT NULL UNIQUE
);
CREATE TABLE images (
    id INTEGER PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    rel_path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    deleted_at INTEGER,
    UNIQUE (source_id, rel_path)
);
CREATE INDEX idx_images_hash ON images(content_hash);
CREATE TABLE stage_status (
    content_hash TEXT NOT NULL,
    stage TEXT NOT NULL,
    model_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('done', 'failed')),
    error TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (content_hash, stage)
);
CREATE TABLE ocr (
    content_hash TEXT PRIMARY KEY,
    engine TEXT NOT NULL,
    text TEXT NOT NULL
);
CREATE VIRTUAL TABLE fts_text USING fts5(content_hash UNINDEXED, text, tokenize = 'trigram');
CREATE TABLE vec_tables (
    kind TEXT NOT NULL,
    model_id TEXT NOT NULL,
    table_name TEXT NOT NULL UNIQUE,
    dim INTEGER NOT NULL,
    PRIMARY KEY (kind, model_id)
);
