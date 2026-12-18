CREATE TABLE integration_credentials (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    ciphertext BLOB NOT NULL,
    PRIMARY KEY (owner_id, provider)
);

CREATE TABLE integration_sessions (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    digest BLOB NOT NULL PRIMARY KEY,
    expires_at INTEGER NOT NULL
);

CREATE TABLE integration_attempts (
    owner_id TEXT NOT NULL PRIMARY KEY REFERENCES household_users(id) ON DELETE CASCADE,
    failures INTEGER NOT NULL,
    reset_at INTEGER NOT NULL
);
