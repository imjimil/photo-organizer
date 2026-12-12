-- New photos in a folder that are only in the cloud (`library::scan`), as of its last scan: shown in Settings.
ALTER TABLE sources ADD COLUMN cloud_only INTEGER NOT NULL DEFAULT 0;
