# RDK — Data Keluarga Cipamokolan

Aplikasi pengelolaan data keluarga dan statistik kependudukan RW 01–12. Runtime aktif menggunakan React + TypeScript di frontend dan Rust + Axum di backend, dengan PostgreSQL untuk data dan Valkey untuk rate limiting.

## Fitur utama

- Login dan akses berbasis peran
- Kelola keluarga dan anggota
- Unduh template Excel RW dan admin, lalu unggah data secara massal
- Laporan demografi dan dashboard berbasis data PostgreSQL
- Kompatibilitas rute lama untuk bookmark aplikasi

## Struktur

- `frontend/`: aplikasi React dan build Vite
- `backend/`: backend Axum, migrasi skema SQLx, dan CLI `migrate_legacy`
- `file/`: 13 template Excel yang disajikan melalui endpoint backend
- `Dockerfile`, `docker-compose.yml`, `DEPLOYMENT.md`: build dan deployment runtime Rust
- `.github/workflows/main_rdk.yml`: validasi dan publish image GHCR

## Development lokal

Prasyarat: Node.js 22, pnpm 10, Rust stable, PostgreSQL, dan Valkey/Redis.

1. Salin `.env.example` menjadi `.env` lalu atur `DATABASE_URL` dan `REDIS_URL`.
2. Jalankan backend dengan `cargo run --manifest-path backend/Cargo.toml`.
3. Jalankan frontend dengan `pnpm --dir frontend install --frozen-lockfile` lalu `pnpm --dir frontend dev`.

Build frontend:

```sh
pnpm --dir frontend build
```

Tes Rust memerlukan PostgreSQL dan Valkey yang tersedia pada endpoint tes:

```sh
cargo test --manifest-path backend/Cargo.toml --locked
```

Migrasi data lama dijalankan dengan CLI Rust `migrate_legacy`; lihat prosedur audit, migrasi, dan verifikasi di [DEPLOYMENT.md](DEPLOYMENT.md). Referensi UI legacy tersimpan di riwayat Git sebelum commit `614ccbaa399c30cb1ed95dcf54a511e23e6ee561`.
