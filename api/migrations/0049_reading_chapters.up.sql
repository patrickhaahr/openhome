ALTER TABLE reading_entries ADD COLUMN chapters TEXT NOT NULL DEFAULT '[]'
    CHECK (json_type(chapters) = 'array');
ALTER TABLE reading_entries ADD COLUMN chapter_revision INTEGER NOT NULL DEFAULT 0
    CHECK (chapter_revision >= 0);
