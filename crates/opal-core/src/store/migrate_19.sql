-- Pets (`crate::pets`): content that shows a dog or a cat, as the image model last read it. Replaced whole each
-- time themes are found again.
CREATE TABLE pets (
    content_hash TEXT PRIMARY KEY,
    kind TEXT NOT NULL
);
