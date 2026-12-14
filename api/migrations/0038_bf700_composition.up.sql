ALTER TABLE body_weight ADD COLUMN bf700_composition TEXT
    CHECK (bf700_composition IS NULL OR (bf700_sample IS NOT NULL AND json_valid(bf700_composition)));
