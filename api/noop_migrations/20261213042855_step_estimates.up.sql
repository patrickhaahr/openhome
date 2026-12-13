CREATE TABLE step_estimate (
    source_id TEXT NOT NULL,
    day TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0,
    coefficient REAL,
    steps INTEGER,
    valid_until INTEGER,
    PRIMARY KEY (source_id, day)
) STRICT, WITHOUT ROWID;
