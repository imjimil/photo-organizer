-- Capture time per file (file names differ between copies), facts per content.
ALTER TABLE images ADD COLUMN taken_at INTEGER;
ALTER TABLE images ADD COLUMN taken_from TEXT;
-- Metadata version a row was probed with; older rows are probed again on the next scan.
ALTER TABLE images ADD COLUMN meta_v INTEGER NOT NULL DEFAULT 0;
CREATE INDEX idx_images_when ON images(COALESCE(taken_at, mtime));
CREATE TABLE media (
    content_hash TEXT PRIMARY KEY,
    make TEXT,
    model TEXT,
    lens TEXT,
    f_number REAL,
    exposure TEXT,
    iso INTEGER,
    focal_mm REAL,
    lat REAL,
    lon REAL,
    orientation INTEGER NOT NULL DEFAULT 1
);
