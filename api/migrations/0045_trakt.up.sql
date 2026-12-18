CREATE TABLE trakt_connections (
    owner_id TEXT PRIMARY KEY NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    account TEXT NOT NULL,
    generation TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL CHECK(state IN ('disconnected','syncing','connected','retrying','reauthorize','conflict')),
    last_success TEXT,
    error TEXT,
    next_at INTEGER NOT NULL DEFAULT 0,
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX trakt_one_owner ON trakt_connections(account) WHERE state <> 'disconnected';

CREATE TABLE trakt_limit (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    retry_at INTEGER NOT NULL
);

CREATE TABLE watchlist_episodes (
    entry_id TEXT NOT NULL REFERENCES watchlist_entries(id) ON DELETE CASCADE,
    season INTEGER NOT NULL CHECK(season BETWEEN 0 AND 65535),
    episode INTEGER NOT NULL CHECK(episode BETWEEN 1 AND 65535),
    watched_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(entry_id, season, episode)
);

CREATE TABLE trakt_points (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    account TEXT NOT NULL,
    entry_id TEXT NOT NULL REFERENCES watchlist_entries(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    episode_count INTEGER NOT NULL DEFAULT 0,
    remote TEXT NOT NULL,
    ignored TEXT NOT NULL,
    pending TEXT,
    conflict TEXT,
    conflict_id TEXT,
    resolution TEXT CHECK(resolution IN ('local','remote')),
    PRIMARY KEY(owner_id, account, entry_id)
);

CREATE TABLE trakt_removed (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    account TEXT NOT NULL,
    kind TEXT NOT NULL,
    tmdb INTEGER NOT NULL,
    unplan INTEGER NOT NULL,
    PRIMARY KEY(owner_id, account, kind, tmdb)
);

CREATE TRIGGER trakt_local_removal BEFORE DELETE ON watchlist_entries
WHEN OLD.tmdb_id IS NOT NULL
BEGIN
    INSERT OR IGNORE INTO trakt_removed (owner_id, account, kind, tmdb, unplan)
    SELECT owner_id, account, OLD.kind, OLD.tmdb_id, OLD.status = 'planned'
      FROM trakt_points WHERE entry_id = OLD.id;
END;

CREATE TRIGGER trakt_local_readd AFTER INSERT ON watchlist_entries
WHEN NEW.tmdb_id IS NOT NULL
BEGIN
    DELETE FROM trakt_removed WHERE owner_id = NEW.owner_id AND kind = NEW.kind AND tmdb = NEW.tmdb_id;
END;
