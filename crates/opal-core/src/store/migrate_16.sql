-- Themes (see `crate::themes`): the vocabulary's phrases as each model reads them, the themes last found and
-- their photos, and the user's corrections, which outlive every recompute.
CREATE TABLE theme_phrases (
    model_id TEXT NOT NULL,
    prompt TEXT NOT NULL,
    vector BLOB NOT NULL,
    PRIMARY KEY (model_id, prompt)
);
CREATE TABLE themes (
    title TEXT PRIMARY KEY,
    -- The models the themes were found with; another basis lists none until the next recompute.
    model_id TEXT NOT NULL,
    score REAL NOT NULL,
    rank INTEGER NOT NULL
);
CREATE TABLE theme_items (
    title TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    z REAL NOT NULL,
    PRIMARY KEY (title, content_hash)
);
CREATE INDEX theme_items_hash ON theme_items (content_hash);
CREATE TABLE theme_hidden (title TEXT PRIMARY KEY);
CREATE TABLE theme_removed (
    title TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    PRIMARY KEY (title, content_hash)
);
