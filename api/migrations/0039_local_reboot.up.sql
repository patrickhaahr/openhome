CREATE TABLE local_reboot (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    operation_id TEXT NOT NULL,
    boot_id TEXT NOT NULL,
    requested_at INTEGER NOT NULL
) STRICT;
