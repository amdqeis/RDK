# RDK — Data Keluarga Cipamokolan

Aplikasi pengelolaan data keluarga dan statistik kependudukan RW 01–12. Runtime aktif menggunakan React + TypeScript di frontend dan Rust + Axum di backend, dengan PostgreSQL untuk data dan Valkey untuk rate limiting.

Live: [rdk.cipamokolan.id](https://rdk.cipamokolan.id)

## Demo

### 1. Dashboard kependudukan dan laporan analitik

![Demo Dashboard dan Laporan RDK](docs/demo-dashboard-laporan.gif)

[Tonton video penuh (MP4)](docs/demo-dashboard-laporan.mp4)

Durasi 18 detik; database demo berisi 195 keluarga dan 771 jiwa lintas RW 01–12.

- 9 kartu KPI penduduk, filter tanggal acuan, dan grafik KK serta jiwa per RW
- Navigasi 13 laporan kependudukan dengan ekspor CSV dan XLSX
- Rekapitulasi keluarga dan tabel individu

### 2. Pengelolaan data keluarga, input manual, dan impor Excel

![Demo Pengelolaan Data dan Input RDK](docs/demo-data-input.gif)

[Tonton video penuh (MP4)](docs/demo-data-input.mp4)

Durasi 19 detik.

- Filter server-side RW, RT, metode KB, dan pencarian
- Rincian keluarga, daftar anggota, dan aksi ubah/hapus
- Input manual keluarga dan impor Excel
- Pilihan template RW/admin dan unggah `.xlsx`

## Fitur utama

- Login dan akses berbasis peran
- Kelola keluarga dan anggota
- Unduh template Excel RW dan admin, lalu unggah data secara massal
- Laporan demografi dan dashboard berbasis data PostgreSQL
- Kompatibilitas rute lama untuk bookmark aplikasi

## Tech stack dan struktur

- Frontend React + TypeScript + Vite: `frontend/`
- Backend Rust + Axum, SQLx migrations, dan CLI `migrate_legacy`: `backend/`
- 13 template Excel yang disajikan backend: `file/`
- Build container: `Dockerfile`, `docker-compose.yml`, `DEPLOYMENT.md`
- Validasi dan publish image GHCR: `.github/workflows/main_rdk.yml`

## Development lokal

Prasyarat: Node.js 22, pnpm 10, Rust stable, PostgreSQL, dan Valkey/Redis.

1. Salin `.env.example` menjadi `.env`, lalu atur `DATABASE_URL` dan `REDIS_URL`.
2. Jalankan backend dengan `cargo run --manifest-path backend/Cargo.toml`.
3. Jalankan frontend dengan `pnpm --dir frontend install --frozen-lockfile`, lalu `pnpm --dir frontend dev`.

Build frontend:

```sh
pnpm --dir frontend build
```

Tes Rust memerlukan PostgreSQL dan Valkey tersedia pada endpoint tes:

```sh
cargo test --manifest-path backend/Cargo.toml --locked
```

Migrasi data lama memakai CLI Rust `migrate_legacy`; lihat prosedur audit, migrasi, dan verifikasi di [DEPLOYMENT.md](DEPLOYMENT.md). Implementasi Flask/Jinja lama bisa dirujuk pada commit [614ccbaa](https://github.com/amdqeis/RDK/tree/614ccbaa399c30cb1ed95dcf54a511e23e6ee561).
