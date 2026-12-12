-- Moments in a video (`jobs::tier1`): up to 8 frames, each with its time and image vector, so a video is found by
-- its best moment. Few enough to scan, so not in a vector table.
CREATE TABLE frames (
    content_hash TEXT NOT NULL,
    model_id TEXT NOT NULL,
    t REAL NOT NULL,
    vector BLOB NOT NULL,
    PRIMARY KEY (content_hash, model_id, t)
);
