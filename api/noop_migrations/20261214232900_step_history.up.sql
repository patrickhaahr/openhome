CREATE TABLE step_history (
    receiver_state_id TEXT NOT NULL,
    source_id TEXT NOT NULL,
    previous_source_id TEXT NOT NULL CHECK (previous_source_id <> source_id),
    PRIMARY KEY (receiver_state_id, source_id)
) STRICT, WITHOUT ROWID;
