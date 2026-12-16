-- Dates and places a person set for a photo. They win over what its files say, also after a rescan. `place` is
-- 1 when the place was set (lat and lon NULL then mean "no location"); a NULL taken_at leaves the date as read.
CREATE TABLE fixes (
    content_hash TEXT PRIMARY KEY,
    taken_at INTEGER,
    place INTEGER NOT NULL DEFAULT 0,
    lat REAL,
    lon REAL
);
-- Hidden photos: left out of every view, search, memory, place, person and theme; only the Hidden album shows them.
CREATE TABLE hidden (
    content_hash TEXT PRIMARY KEY,
    hidden_at INTEGER NOT NULL
);
