CREATE TABLE integration_oauth_states (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (provider IN ('anilist', 'trakt')),
    proof BLOB NOT NULL,
    expires_at INTEGER NOT NULL,
    PRIMARY KEY (owner_id, provider)
);

CREATE TABLE integration_oauth_limits (
    provider TEXT PRIMARY KEY NOT NULL,
    retry_at INTEGER NOT NULL
);
