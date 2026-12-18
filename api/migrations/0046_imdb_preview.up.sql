CREATE TABLE imdb_previews (
    owner_id TEXT PRIMARY KEY NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    digest BLOB NOT NULL,
    expires_at INTEGER NOT NULL,
    selection TEXT NOT NULL
);
