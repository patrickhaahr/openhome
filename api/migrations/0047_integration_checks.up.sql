CREATE TABLE integration_checks (
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    last_success TEXT,
    failed_at TEXT,
    PRIMARY KEY (owner_id, provider)
);
