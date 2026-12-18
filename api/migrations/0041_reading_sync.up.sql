CREATE TABLE reading_connections (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (provider IN ('anilist', 'hardcover')),
    generation TEXT NOT NULL UNIQUE,
    account TEXT,
    state TEXT NOT NULL DEFAULT 'connected' CHECK (state IN ('connected', 'retrying', 'reauthorize')),
    failures INTEGER NOT NULL DEFAULT 0,
    next_at INTEGER NOT NULL DEFAULT 0,
    last_synced_at TEXT,
    PRIMARY KEY (owner_id, provider),
    UNIQUE (provider, account)
);

CREATE TABLE reading_provider_limits (
    provider TEXT PRIMARY KEY NOT NULL,
    retry_at INTEGER NOT NULL
);

CREATE TABLE reading_sync_points (
    entry_id TEXT PRIMARY KEY NOT NULL REFERENCES reading_entries(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    progress INTEGER NOT NULL,
    sending_status TEXT,
    sending_progress INTEGER,
    conflict_id TEXT UNIQUE,
    conflict_revision INTEGER,
    conflict_status TEXT,
    conflict_progress INTEGER,
    conflict_total INTEGER
);

CREATE VIEW reading_conflicts AS
SELECT c.owner_id, c.provider, p.entry_id, p.conflict_id,
       p.conflict_status AS status, p.conflict_progress AS progress, p.conflict_total AS total
FROM reading_connections c
JOIN reading_entries e ON e.owner_id = c.owner_id AND e.source = c.provider
    AND substr(e.external_id, 1, instr(e.external_id, ':') - 1) = c.account
JOIN reading_sync_points p ON p.entry_id = e.id AND p.conflict_revision = e.revision
WHERE p.conflict_id IS NOT NULL;
