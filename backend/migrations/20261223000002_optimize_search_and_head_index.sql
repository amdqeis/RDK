CREATE INDEX IF NOT EXISTS idx_person_head_covering
    ON person (family_id, id)
    INCLUDE (name)
    WHERE status = 'Kepala Keluarga';
