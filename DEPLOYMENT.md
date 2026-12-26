# Deployment RDK (Rust + React)

Project ini menggunakan backend Rust/Axum (`rdk-backend`), CLI migrasi (`migrate_legacy`), frontend statis React/TypeScript (`frontend/dist`), PostgreSQL, dan Redis/Valkey.

## Struktur runtime

- `backend/`: API server Rust (`rdk-backend`), CLI migrasi (`migrate_legacy`), dan SQL migration (`backend/migrations/`).
- `frontend/`: SPA React + TypeScript + Vite yang di-build ke `frontend/dist` dan langsung dilayani oleh `rdk-backend`.
- `file/`: 13 templat Excel resmi (`Form_Data_Keluarga_admin.xlsx` dan `RW01`-`RW12`).
- `Dockerfile` dan `docker-compose.yml`: build multi-stage (Node 22 -> Rust 1 -> Debian slim non-root) bersama Valkey/Redis dan jaringan eksternal `caddy_net`.

## Persiapan `.env`

Salin `.env.example` menjadi `.env`, lalu sesuaikan nilai berikut untuk produksi (di belakang Caddy pada port `8000`):

```env
HOST=0.0.0.0
PORT=8000
DATABASE_URL=postgresql://db_user:db_password@db_host:5432/rdk_prod
DB_MAX_CONNECTIONS=20
REDIS_URL=redis://redis:6379
STATIC_DIR=/app/frontend/dist
TEMPLATE_DIR=/app/file
CORS_ORIGIN=https://app.example.com
COOKIE_SECURE=true
COOKIE_SAME_SITE=Lax
UPLOAD_MAX_BYTES=16777216
LOGIN_RATE_LIMIT_MAX=10
LOGIN_RATE_LIMIT_IP_MAX=30
LOGIN_RATE_LIMIT_WINDOW_SECS=900
```

Catatan:
- Untuk development lokal di atas HTTP, set `HOST=127.0.0.1`, `PORT=3000`, `STATIC_DIR=frontend/dist`, `TEMPLATE_DIR=file`, `REDIS_URL=redis://127.0.0.1:6379`, dan `COOKIE_SECURE=false`.
- Jika password database memuat karakter khusus (`/`, `@`, `:`, `?`, `&`, `+`), lakukan URL-encode.

## Migrasi database lama ke Rust

Backup database lama selalu direkomendasikan sebelum cutover (`pg_dump`). Ada dua mode yang didukung oleh `migrate_legacy`:

### Opsi A: Salin ke database target baru yang kosong (paling aman)

```bash
# 1. Audit read-only (exit code 0 berarti ready_to_migrate: true)
migrate_legacy audit --source-url "$LEGACY_DATABASE_URL"

# 2. Migrasi non-destruktif + otomatis jalankan verify 9 pemeriksaan & 13 laporan
migrate_legacy migrate \
  --source-url "$LEGACY_DATABASE_URL" \
  --target-url "$NEW_DATABASE_URL" \
  --reference-date "YYYY-MM-DD"

# 3. Verifikasi ulang kapan saja (tetap lulus setelah hash bcrypt upgrade ke Argon2id)
migrate_legacy verify \
  --source-url "$LEGACY_DATABASE_URL" \
  --target-url "$NEW_DATABASE_URL" \
  --reference-date "YYYY-MM-DD"
```

### Opsi B: Restore `pg_dump` ke database klon lalu upgrade in-place

```bash
# 1. Audit dulu
migrate_legacy audit --source-url "$CLONED_DATABASE_URL"

# 2. Upgrade in-place (menyimpan snapshot mentah di _legacy_backup_* dan membuat FK ON DELETE CASCADE)
migrate_legacy upgrade-in-place \
  --database-url "$CLONED_DATABASE_URL" \
  --reference-date "YYYY-MM-DD"
```

## Jalankan container produksi

```bash
docker compose up -d --build
```

- Container `rdk-app` mengekspos port internal `8000` dengan healthcheck `GET /api/health`.
- Caddy meneruskan request HTTPS ke `web:8000` pada jaringan `caddy_net`.
- Migrasi skema SQL (`backend/migrations/`) dijalankan otomatis saat `rdk-backend` start dan bersifat idempotent.
