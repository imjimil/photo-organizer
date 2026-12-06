-- Quarter turns clockwise (0-3) applied to Opal's own copies of a photo; the file itself is never changed.
ALTER TABLE marks ADD COLUMN turns INTEGER NOT NULL DEFAULT 0;
