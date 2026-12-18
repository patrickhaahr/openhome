CREATE TABLE reading_entries (
    id TEXT PRIMARY KEY NOT NULL,
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    format TEXT NOT NULL CHECK (format IN ('comic', 'book', 'novel', 'light_novel', 'manga')),
    unit TEXT NOT NULL CHECK (unit IN ('page', 'chapter', 'volume', 'issue')),
    year INTEGER,
    issue TEXT,
    status TEXT NOT NULL DEFAULT 'planning' CHECK (status IN ('planning', 'reading', 'complete')),
    progress INTEGER NOT NULL DEFAULT 0 CHECK (progress >= 0),
    total INTEGER CHECK (total > 0),
    source TEXT,
    external_id TEXT,
    revision INTEGER NOT NULL DEFAULT 1,
    request_id TEXT UNIQUE,
    request_details TEXT,
    UNIQUE (owner_id, id),
    UNIQUE (owner_id, source, external_id)
);

CREATE UNIQUE INDEX reading_comic_identity
    ON reading_entries(owner_id, title COLLATE NOCASE, year, issue COLLATE NOCASE)
    WHERE format = 'comic';

CREATE TABLE reading_lists (
    id TEXT PRIMARY KEY NOT NULL,
    owner_id TEXT NOT NULL REFERENCES household_users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    request_id TEXT NOT NULL UNIQUE,
    UNIQUE (owner_id, id)
);

CREATE TABLE reading_list_entries (
    owner_id TEXT NOT NULL,
    list_id TEXT NOT NULL,
    entry_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (list_id, position),
    UNIQUE (list_id, entry_id),
    FOREIGN KEY (owner_id, list_id) REFERENCES reading_lists(owner_id, id) ON DELETE CASCADE,
    FOREIGN KEY (owner_id, entry_id) REFERENCES reading_entries(owner_id, id) ON DELETE CASCADE
);
