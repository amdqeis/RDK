CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE IF NOT EXISTS "user" (
    uid SERIAL PRIMARY KEY,
    email VARCHAR(120),
    username VARCHAR(80) NOT NULL UNIQUE,
    password TEXT NOT NULL,
    role VARCHAR(10) NOT NULL DEFAULT '00',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE "user"
    ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

CREATE TABLE IF NOT EXISTS family (
    id SERIAL PRIMARY KEY,
    kk CHAR(16) NOT NULL UNIQUE,
    address VARCHAR(200) NOT NULL DEFAULT '',
    rt VARCHAR(5) NOT NULL,
    rw VARCHAR(5) NOT NULL,
    kb VARCHAR(30) NOT NULL DEFAULT 'Tidak Menggunakan',
    status_hamil BOOLEAN NOT NULL DEFAULT FALSE,
    disability BOOLEAN NOT NULL DEFAULT FALSE,
    putus_sekolah BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE family
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW();

DO $$
BEGIN
    ALTER TABLE family
        ADD CONSTRAINT chk_family_kk_digits CHECK (kk ~ '^[0-9]{16}$');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$
BEGIN
    ALTER TABLE family
        ADD CONSTRAINT chk_family_rw_range CHECK (rw ~ '^(0[1-9]|1[0-2])$');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$
BEGIN
    ALTER TABLE family
        ADD CONSTRAINT chk_family_rt_digits CHECK (rt ~ '^[0-9]{1,5}$');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS person (
    id SERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    nik CHAR(16) NOT NULL UNIQUE,
    dob DATE NOT NULL,
    gender VARCHAR(15) NOT NULL,
    disability VARCHAR(30) NOT NULL DEFAULT 'Tidak',
    pendidikan VARCHAR(50) NOT NULL,
    family_id CHAR(16) NOT NULL REFERENCES family(kk) ON DELETE CASCADE,
    status VARCHAR(20) NOT NULL DEFAULT 'Anak',
    menikah VARCHAR(20) NOT NULL DEFAULT 'Belum Menikah',
    pekerjaan VARCHAR(50) NOT NULL DEFAULT 'Belum Bekerja'
);

DO $$
BEGIN
    ALTER TABLE person
        ADD CONSTRAINT chk_person_nik_digits CHECK (nik ~ '^[0-9]{16}$');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$
BEGIN
    ALTER TABLE person
        ADD CONSTRAINT chk_person_gender CHECK (gender IN ('Laki-laki', 'Perempuan'));
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$
BEGIN
    ALTER TABLE person
        ADD CONSTRAINT chk_person_menikah CHECK (menikah IN ('Belum Menikah', 'Menikah', 'Cerai'));
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS user_sessions (
    id BIGSERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES "user"(uid) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    csrf_token CHAR(64) NOT NULL,
    remember_me BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    user_agent TEXT,
    ip_address TEXT,
    CONSTRAINT chk_session_expiry CHECK (
        (remember_me = TRUE AND expires_at IS NULL) OR
        (remember_me = FALSE AND expires_at IS NOT NULL)
    )
);

CREATE INDEX IF NOT EXISTS idx_user_sessions_token_hash_active
    ON user_sessions (token_hash)
    WHERE revoked_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_user_sessions_user_id
    ON user_sessions (user_id)
    WHERE revoked_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_user_sessions_expires_at
    ON user_sessions (expires_at)
    WHERE expires_at IS NOT NULL AND revoked_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_family_rw_kk
    ON family (rw, kk);

CREATE INDEX IF NOT EXISTS idx_family_rw_kb
    ON family (rw, kb);

CREATE INDEX IF NOT EXISTS idx_family_status_hamil_rw
    ON family (rw, kk)
    WHERE status_hamil = TRUE;

CREATE INDEX IF NOT EXISTS idx_family_disability_rw
    ON family (rw, kk)
    WHERE disability = TRUE;

CREATE INDEX IF NOT EXISTS idx_family_putus_sekolah_rw
    ON family (rw, kk)
    WHERE putus_sekolah = TRUE;

CREATE INDEX IF NOT EXISTS idx_person_family_id_status
    ON person (family_id, status);

CREATE INDEX IF NOT EXISTS idx_person_dob
    ON person (dob, family_id);

CREATE INDEX IF NOT EXISTS idx_person_menikah_dob
    ON person (dob, family_id)
    WHERE menikah = 'Belum Menikah';

CREATE INDEX IF NOT EXISTS idx_person_perempuan_dob
    ON person (dob, family_id)
    WHERE gender = 'Perempuan';

CREATE INDEX IF NOT EXISTS idx_person_istri_dob
    ON person (dob, family_id)
    WHERE status = 'Istri';

CREATE INDEX IF NOT EXISTS idx_person_name_trgm
    ON person USING gin (name gin_trgm_ops);

CREATE INDEX IF NOT EXISTS idx_family_kk_trgm
    ON family USING gin ((kk::text) gin_trgm_ops);
