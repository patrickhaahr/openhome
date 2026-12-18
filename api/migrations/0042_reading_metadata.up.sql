ALTER TABLE reading_entries ADD COLUMN catalog_source TEXT;
ALTER TABLE reading_entries ADD COLUMN catalog_work_id TEXT;
ALTER TABLE reading_entries ADD COLUMN catalog_edition_id TEXT;
ALTER TABLE reading_entries ADD COLUMN catalog_applied INTEGER NOT NULL DEFAULT 0;
ALTER TABLE reading_entries ADD COLUMN goodreads_id TEXT;
ALTER TABLE reading_entries ADD COLUMN goodreads_metadata TEXT;
ALTER TABLE reading_entries ADD COLUMN metadata TEXT;
ALTER TABLE reading_entries ADD COLUMN overrides TEXT NOT NULL DEFAULT '{}';
ALTER TABLE reading_entries ADD COLUMN refresh_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE reading_entries ADD COLUMN display_metadata TEXT AS (
    CASE WHEN metadata IS NOT NULL OR goodreads_metadata IS NOT NULL OR overrides <> '{}'
    THEN json_patch(json_patch(coalesce(goodreads_metadata, json_object(
        'title', title, 'provider', 'manual', 'external_id', id, 'format', format, 'unit', unit
    )), coalesce(metadata, '{}')), overrides) END
);
UPDATE reading_entries SET goodreads_id = external_id WHERE source = 'goodreads';
UPDATE reading_entries SET catalog_source = source, catalog_work_id = substr(external_id, instr(external_id, ':') + 1)
WHERE source IN ('hardcover', 'anilist');
CREATE UNIQUE INDEX reading_goodreads ON reading_entries(owner_id, goodreads_id);
CREATE UNIQUE INDEX reading_applied ON reading_entries(owner_id, catalog_source, catalog_work_id) WHERE catalog_applied = 1;
CREATE INDEX reading_refresh ON reading_entries(refresh_at);
CREATE TABLE reading_applications (
    owner_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    entry_id TEXT NOT NULL,
    payload TEXT NOT NULL,
    PRIMARY KEY (owner_id, request_id),
    FOREIGN KEY (owner_id, entry_id) REFERENCES reading_entries(owner_id, id) ON DELETE CASCADE
);
ALTER TABLE reading_sync_points ADD COLUMN conflict_edition_id TEXT;
