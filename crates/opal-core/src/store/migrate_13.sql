-- People: faces found in photos, grouped into people the user can name. All of it stays on this computer.
CREATE TABLE people (
    id INTEGER PRIMARY KEY,
    name TEXT,                          -- NULL until the user names them
    hidden INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE faces (
    id INTEGER PRIMARY KEY,
    content_hash TEXT NOT NULL,
    x REAL NOT NULL, y REAL NOT NULL, w REAL NOT NULL, h REAL NOT NULL,  -- fractions of the edited picture
    score REAL NOT NULL,
    vector BLOB NOT NULL,               -- unit-length f32s, little-endian
    person INTEGER REFERENCES people(id) ON DELETE SET NULL,
    not_people TEXT NOT NULL DEFAULT '' -- " 3 7 ": people the user took this face from
);
CREATE INDEX faces_hash ON faces(content_hash);
CREATE INDEX faces_person ON faces(person);
