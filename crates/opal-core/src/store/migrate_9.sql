-- Tags (keywords), per content. One spelling per tag: the first one used wins (COLLATE NOCASE).
CREATE TABLE tags (
    content_hash TEXT NOT NULL,
    tag TEXT NOT NULL COLLATE NOCASE,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (content_hash, tag)
);
CREATE INDEX idx_tags_tag ON tags(tag);
