-- Bursts (`jobs::bursts`): shots from one camera, a moment apart, that look alike. `burst` is its first shot's
-- content; the cover shows and the rest wait behind it.
CREATE TABLE bursts (
    content_hash TEXT PRIMARY KEY,
    burst TEXT NOT NULL,
    cover INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_bursts_burst ON bursts(burst);
