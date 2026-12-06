-- Live Photos: a still (HEIC/JPEG) and a .MOV with the same name in the same folder are one item.
-- `stem` is the lowercased path up to and including its last dot ("trip/img_0001.").
ALTER TABLE images ADD COLUMN stem TEXT GENERATED ALWAYS AS (lower(rtrim(rel_path, replace(rel_path, '.', '')))) VIRTUAL;
CREATE INDEX idx_images_stem ON images(source_id, stem);
