CREATE TABLE bf700_transfers (
    payload BLOB PRIMARY KEY CHECK (length(payload) BETWEEN 22 AND 660 AND length(payload) % 22 = 0),
    received_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT, WITHOUT ROWID;
