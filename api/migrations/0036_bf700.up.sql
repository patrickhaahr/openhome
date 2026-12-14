ALTER TABLE body_weight ADD COLUMN bf700_measured_at INTEGER;
ALTER TABLE body_weight ADD COLUMN bf700_sample BLOB
    CHECK ((bf700_sample IS NULL AND bf700_measured_at IS NULL)
        OR (bf700_measured_at IS NOT NULL AND bf700_sample IS NOT NULL AND length(bf700_sample) = 22));
