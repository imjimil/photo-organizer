-- When a purge sweep first found no file with this content; NULL while some file has it (see `Store::purge_orphans`).
ALTER TABLE hashes ADD COLUMN orphaned_at INTEGER;
