<div align="center">
  <img src="frontend/src/assets/logo-rdk.png" alt="Logo Rumah DataKu Cipamokolan" width="136" />
  <h1>【 RDK — Data Keluarga Cipamokolan 】</h1>
  <p>Platform pengelolaan data keluarga dan analitik kependudukan RW 01–12 Kelurahan Cipamokolan.</p>
</div>

<div align="center">

[![Live](https://img.shields.io/badge/LIVE-rdk.cipamokolan.id-E85D24?style=for-the-badge&logo=googlechrome&logoColor=FFF4EA&labelColor=4A2516)](https://rdk.cipamokolan.id)
![Last Commit](https://img.shields.io/github/last-commit/amdqeis/RDK?style=for-the-badge&color=DA511C&logo=git&logoColor=FFF4EA&labelColor=4A2516)
[![CI Status](https://img.shields.io/github/actions/workflow/status/amdqeis/RDK/main_rdk.yml?branch=main&style=for-the-badge&color=C74217&logo=githubactions&logoColor=FFF4EA&label=CI&labelColor=4A2516)](https://github.com/amdqeis/RDK/actions/workflows/main_rdk.yml)
![Repo Size](https://img.shields.io/github/repo-size/amdqeis/RDK?style=for-the-badge&color=B53014&logo=files&logoColor=FFF4EA&label=SIZE&labelColor=4A2516)

</div>

<div align="center">
  <h2>• overview •</h2>
</div>

> [!NOTE]
> Aplikasi aktif berjalan di [rdk.cipamokolan.id](https://rdk.cipamokolan.id) dengan runtime **React 19 + TypeScript** di frontend dan **Rust + Axum** di backend, didukung **PostgreSQL 16** untuk data utama serta **Valkey 8** untuk rate limiting. Arsip implementasi Flask/Jinja lama tetap dapat dirujuk pada commit [614ccbaa](https://github.com/amdqeis/RDK/tree/614ccbaa399c30cb1ed95dcf54a511e23e6ee561).

<details>
  <summary>Features</summary>

  - **Dashboard Kependudukan**: 9 kartu KPI penduduk, filter tanggal acuan, serta visualisasi distribusi KK dan jiwa per RW (`01`–`12`).
  - **13 Laporan Analitik & Ekspor**: kategori `Utama`, `Keluarga`, `Individu`, dan `KB` (8 metode KB dan `Tidak Menggunakan KB`) dengan rekapitulasi tersinkronisasi serta ekspor `CSV` dan `XLSX`.
  - **Manajemen Keluarga & Anggota (CRUD)**: filter server-side (`RW`, `RT`, metode KB, tanggal acuan), pencarian trigram (`pg_trgm`) pada nomor KK/nama/wilayah, panel rincian anggota, dan form ubah/hapus inline.
  - **Input Manual & Impor Excel**: formulir input manual 1 KK dengan bagian istri opsional dan hingga 10 anggota tambahan, unduh 13 templat Excel (`RW 01`–`12` dan admin), serta impor `.xlsx` dengan pratinjau `dry_run`.
  - **Autentikasi & RBAC**: login berbasis cookie `HttpOnly`, proteksi CSRF, pembatasan percobaan login, serta cakupan akses sesuai peran (`superadmin`, `admin`, dan petugas RW `01`–`12`).
  - **Kompatibilitas Rute Lama**: pengalihan otomatis bookmark lama (`/hasil-data`, `/input-data`, `/page/0`–`/page/12`) menuju rute SPA baru.

</details>

<details>
  <summary>Tech stack</summary>

  | Layer | Technology | Purpose |
  | --- | --- | --- |
  | Frontend | React 19, TypeScript, Vite 8, Tailwind CSS 4, Lucide React | SPA landing, autentikasi, dashboard, formulir input, dan tabel laporan |
  | Backend | Rust (Edition 2024), Axum 0.8, Tokio, SQLx 0.8 | REST API, penyajian berkas statis `frontend/dist`, validasi, dan migrasi SQL |
  | Security & Auth | Argon2id, Bcrypt (auto-rehash), `HttpOnly` cookie, CSRF token | Hashing kata sandi, sesi persisten di PostgreSQL, dan proteksi mutasi |
  | Data & Cache | PostgreSQL 16 (`pg_trgm`), Valkey 8 / Redis | Penyimpanan data keluarga/penduduk, indeks trigram, dan rate limiting login |
  | Excel Processing | `calamine`, `rust_xlsxwriter` | Parsing impor `.xlsx` berbasis posisi sel dan pembuatan ekspor laporan XLSX |
  | Container & Proxy | Docker, Docker Compose, Caddy | Packaging single-container, kompresi `gzip`/`zstd`, TLS, dan header keamanan |
  | CI/CD & Hosting | GitHub Actions, GHCR (`ghcr.io/amdqeis/rdk`), Hostinger VPS | Verifikasi otomatis build/test, publikasi image container, dan deployment produksi |

</details>

<details>
  <summary>Quick start (prerequisites & installation)</summary>

  Prasyarat:
  - Node.js 22 dan pnpm 10
  - Rust toolchain (`stable`, Edition 2024)
  - PostgreSQL 16
  - Valkey 8 atau Redis (opsional; jika `REDIS_URL` dikosongkan, backend berjalan dalam mode PostgreSQL-only dengan rate limiting in-memory terbatas)

  Langkah menjalankan secara lokal:

  ```bash
  git clone https://github.com/amdqeis/RDK.git
  cd RDK

  cp .env.example .env
  ```

  Atur variabel di `.env`, minimal `DATABASE_URL` (dan `REDIS_URL` jika memakai Valkey/Redis). Untuk pengembangan lewat `http://localhost`, set `COOKIE_SECURE=false` agar cookie sesi dapat dikirim tanpa HTTPS; kosongkan `REDIS_URL=` bila tidak menjalankan Valkey/Redis.

  Jalankan backend (migrasi SQLx berjalan otomatis saat server start):

  ```bash
  cargo run --manifest-path backend/Cargo.toml
  ```

  Pada terminal terpisah, pasang dependensi dan jalankan frontend:

  ```bash
  pnpm --dir frontend install --frozen-lockfile
  pnpm --dir frontend dev
  ```

  Build produksi frontend (hasilnya disajikan backend dari `STATIC_DIR`):

  ```bash
  pnpm --dir frontend build
  ```

</details>

<details>
  <summary>Repository structure & architecture overview</summary>

  ```text
  .
  ├── backend/
  │   ├── Cargo.toml
  │   ├── migrations/              # Skema PostgreSQL, indeks pg_trgm, dan covering index
  │   ├── src/
  │   │   ├── bin/migrate_legacy.rs # CLI migrasi data dari skema Flask lama
  │   │   ├── config.rs            # Pembacaan konfigurasi environment
  │   │   ├── domain/              # Enum kanonik, tipe auth, family, dan report
  │   │   ├── handler/             # Handler HTTP & middleware auth/CSRF/origin
  │   │   ├── repository/          # Query PostgreSQL & adapter Valkey/Redis
  │   │   ├── routes/              # Definisi rute /api/*
  │   │   └── service/             # Logika bisnis, impor/ekspor Excel, dan templat
  │   └── tests/                   # Suite auth, family, report, migration, benchmark, load
  ├── frontend/
  │   ├── package.json
  │   └── src/
  │       ├── components/          # Navbar, tabel laporan, input manual/Excel, toast
  │       ├── data/                # Client API & definisi 13 laporan
  │       └── pages/               # LandingPage, LoginPage, DashboardPage
  ├── file/                        # 13 templat Excel (RW01-RW12 dan admin)
  ├── docs/                        # Video dan GIF demo fitur untuk README
  ├── .github/workflows/main_rdk.yml # Pipeline CI/CD verifikasi dan publish GHCR
  ├── Caddyfile                    # Konfigurasi reverse proxy produksi
  ├── Dockerfile                   # Build multi-stage frontend + backend Rust
  ├── docker-compose.yml           # Orkestrasi layanan web dan Valkey
  ├── DEPLOYMENT.md                # Panduan deployment produksi dan migrasi data lama
  ├── DAFTAR_FITUR_RDK.md          # Dokumentasi inventaris fitur RDK
  └── DESIGN.md                    # Acuan sistem desain antarmuka
  ```

  Alur arsitektur sistem:

  ```text
  [Browser: React 19 SPA]
             |
             v  HTTPS (gzip/zstd, max body 25 MB)
  [Caddy Reverse Proxy]
             |
             v  HTTP :8000
  [Rust + Axum Server (rdk-backend)]
     |-- Serves static frontend/dist (SPA fallback)
     |-- Auth & CSRF middleware (rdk_session + rdk_csrf / x-csrf-token)
     |-- REST API (/api/*) + Excel import/export + template download
             |                         |
             v                         v
      [PostgreSQL 16]             [Valkey 8]
   (data, sessions, pg_trgm)  (login rate limiting;
                               opsional / fallback in-memory)
  ```

</details>

<div align="center">
  <h2>• demo &amp; preview •</h2>
</div>

Live: [rdk.cipamokolan.id](https://rdk.cipamokolan.id) | Runtime: React 19 + Rust Axum | Scope: RW 01–12

| Dashboard Kependudukan & 13 Laporan (18s) | Pengelolaan Data, Input Manual & Impor Excel (19s) |
| :---: | :---: |
| <img src="docs/demo-dashboard-laporan.gif" alt="Demo Dashboard dan Laporan RDK" /> | <img src="docs/demo-data-input.gif" alt="Demo Pengelolaan Data dan Input RDK" /> |
| [Tonton video penuh (MP4)](docs/demo-dashboard-laporan.mp4) | [Tonton video penuh (MP4)](docs/demo-data-input.mp4) |

<details>
  <summary>Demo breakdown</summary>

  Kedua rekaman dijalankan menggunakan database PostgreSQL lokal terisi **195 keluarga** dan **771 jiwa** lintas RW 01–12, dimulai langsung dari fitur utama tanpa adegan login.

  **1. Dashboard Kependudukan dan Laporan Analitik (18s)**
  - 9 kartu KPI penduduk, filter tanggal acuan, dan grafik batang KK serta jiwa per RW (`01`–`12`).
  - Navigasi 13 laporan kependudukan (`Utama`, `Keluarga`, `Individu`, `KB`) dengan tombol ekspor `CSV` dan `XLSX`.
  - Rekapitulasi tersinkronisasi untuk `1. Keluarga PUS`, `10. Kelompok KB` (8 metode KB dan `Tidak Menggunakan KB`), serta tabel individu `9. Kelompok Lansia`.

  **2. Pengelolaan Data Keluarga, Input Manual, dan Impor Excel (19s)**
  - Filter server-side (`RW 01`, `RT`, metode KB, pencarian) pada `Hasil Data Keluarga`.
  - Panel `Rincian` keluarga dengan daftar anggota, aksi `Ubah`/`Hapus`, `Tambah anggota`, dan form inline `Ubah keluarga`.
  - Formulir `Input Manual (1 KK)` dengan toggle `Tambahkan Data Istri` yang memperbarui ringkasan jiwa secara langsung.
  - Tab `Impor Excel` dengan panduan struktur sel, pilihan templat RW/admin, `Unduh templat`, dan area unggah `.xlsx`.

</details>

<div align="center">
  <h2>• api, authentication &amp; configuration •</h2>
</div>

<details>
  <summary>Authentication, CSRF &amp; role-based access</summary>

  - **Sesi persisten di PostgreSQL**: login menerbitkan cookie `rdk_session` (`HttpOnly`, `SameSite=Lax`, `Secure` mengikuti `COOKIE_SECURE`). Masa berlaku standar adalah 24 jam (`86400` detik), atau `34560000` detik (~400 hari) ketika `remember_me` aktif.
  - **Proteksi CSRF & Origin**: selain `rdk_session`, server mengirim cookie `rdk_csrf`. Setiap permintaan mutasi (`POST`, `PUT`, `PATCH`, `DELETE`) pada endpoint terproteksi wajib menyertakan header `x-csrf-token` yang cocok (constant-time check) dan lolos pemeriksaan header `Origin` terhadap `CORS_ORIGIN` atau `Host`.
  - **Password hashing**: kata sandi baru memakai `Argon2id`. Hash `bcrypt` warisan aplikasi lama tetap diterima saat login lalu otomatis di-rehash ke `Argon2id`.
  - **Rate limiting login**: dibatasi per username (`LOGIN_RATE_LIMIT_MAX`, default `10`) dan per IP (`LOGIN_RATE_LIMIT_IP_MAX`, default `30`) dalam jendela `LOGIN_RATE_LIMIT_WINDOW_SECS` (default `900` detik) menggunakan Valkey/Redis, dengan fallback in-memory terbatas bila Valkey tidak tersedia.
  - **Pembatasan peran (RBAC)**: `superadmin` dan `admin` mengakses seluruh RW (`01`–`12`), sedangkan akun petugas RW hanya dapat membaca dan memodifikasi wilayah RW miliknya.
  - **Reset kata sandi**: endpoint `/api/auth/forgot-password` dan `/api/auth/reset-password` sementara dinonaktifkan (mengembalikan HTTP `410 Gone`).

</details>

<details>
  <summary>API endpoints &amp; request/response examples</summary>

  | Method | Endpoint | Auth | Description |
  | --- | --- | --- | --- |
  | `GET` | `/api/health` | Public | Status layanan, PostgreSQL (`database`), dan Valkey/Redis (`redis`) |
  | `POST` | `/api/auth/login` | Public | Login dan set cookie `rdk_session` serta `rdk_csrf` |
  | `GET` | `/api/auth/me` | Session | Profil sesi aktif beserta `csrf_token` |
  | `POST` | `/api/auth/logout` | Session + CSRF | Cabut sesi aktif dan hapus cookie |
  | `GET` | `/api/dashboard/summary` | Session | Ringkasan KPI dan sebaran KK/jiwa per RW (opsional `?reference_date=YYYY-MM-DD`) |
  | `POST` | `/api/families` | Session + CSRF | Tambah 1 KK beserta kepala keluarga, istri opsional, dan anggota tambahan |
  | `GET/PUT/DELETE` | `/api/families/{id}` | Session (+CSRF mutasi) | Detail, pembaruan, dan penghapusan keluarga |
  | `POST` | `/api/families/{id}/persons` | Session + CSRF | Tambah anggota baru ke KK yang ada |
  | `GET/PUT/DELETE` | `/api/persons/{id}` | Session (+CSRF mutasi) | Detail, pembaruan, dan penghapusan individu |
  | `POST` | `/api/import/excel?dry_run=true\|false` | Session + CSRF | Pratinjau atau simpan impor berkas `.xlsx` sesuai templat RDK |
  | `GET` | `/api/templates/{filename}` | Session | Unduh templat Excel RW atau admin dari `TEMPLATE_DIR` |
  | `GET` | `/api/{report}` | Session | 13 laporan paginasi server-side (`all-data`, `pus`, `ibu-hamil`, `balita`, `remaja`, `lansia`, `kelompok-balita`, `kelompok-remaja`, `kelompok-usia-subur`, `kelompok-usia-lansia`, `kelompok-kb`, `keluarga-disabilitas`, `keluarga-putus-sekolah`) |
  | `GET` | `/api/export/{report}` | Session | Ekspor laporan ke `csv` atau `xlsx` sesuai filter aktif |

  Contoh `GET /api/health` (`200 OK`):

  ```json
  {
    "status": "ok",
    "service": "rdk-backend",
    "database": "up",
    "redis": "up"
  }
  ```

  Contoh `POST /api/auth/login`:

  ```json
  {
    "username": "admin",
    "password": "your-password",
    "remember_me": false
  }
  ```

  Response (`200 OK`, disertai header `Set-Cookie` untuk `rdk_session` dan `rdk_csrf`):

  ```json
  {
    "uid": 1,
    "username": "admin",
    "role": "superadmin",
    "csrf_token": "<64-char-hex-token>",
    "remember_me": false,
    "expires_at": "2026-12-27T22:58:43Z"
  }
  ```

  Contoh `GET /api/all-data?page=1&page_size=10&rw=01` (`200 OK`, dipotong sebagian):

  ```json
  {
    "report": "all-data",
    "scope": "all",
    "page": 1,
    "page_size": 10,
    "filtered_total": 18,
    "summary": {
      "unit": "jiwa",
      "total": 69,
      "per_rw": { "01": 18 }
    },
    "cache_hit": false,
    "data": [
      {
        "id": 1,
        "kk": "3273230101579342",
        "head": "Jatmiko Jailani",
        "rt": "01",
        "rw": "01",
        "kb": "Tidak Menggunakan",
        "status_hamil": false
      }
    ]
  }
  ```

  Contoh `POST /api/families` (wajib cookie `rdk_session` dan header `x-csrf-token`):

  ```json
  {
    "kk": "3273230101000001",
    "rw": "01",
    "rt": "02",
    "address": "Jl. Cipamokolan Raya No. 10",
    "kb": "Suntik",
    "status_hamil": false,
    "kepala": {
      "name": "Budi Santoso",
      "nik": "3273230101000011",
      "dob": "1988-05-14",
      "gender": "Laki-laki",
      "disability": "Tidak",
      "pendidikan": "SMA",
      "status": "Kepala Keluarga",
      "menikah": "Menikah",
      "pekerjaan": "Wiraswasta"
    },
    "members": []
  }
  ```

</details>

<details>
  <summary>Environment variables</summary>

  Seluruh variabel berikut berasal dari [.env.example](.env.example) dan `backend/src/config.rs`.

  | Variable | Default | Description |
  | --- | --- | --- |
  | `HOST` | `127.0.0.1` | Alamat bind HTTP server Rust |
  | `PORT` | `3000` | Port HTTP server Rust (di container produksi diset ke `8000`) |
  | `DATABASE_URL` | `postgresql://postgres@127.0.0.1:5432/rdk_dev` | DSN koneksi PostgreSQL |
  | `DB_MAX_CONNECTIONS` | `20` | Batas maksimum koneksi pool SQLx |
  | `REDIS_URL` | `redis://127.0.0.1:6379` | URL Valkey/Redis; kosongkan untuk mode PostgreSQL-only |
  | `STATIC_DIR` | `frontend/dist` | Lokasi build statis SPA React |
  | `TEMPLATE_DIR` | `file` | Direktori penyimpanan 13 templat Excel RW/admin |
  | `CORS_ORIGIN` | `http://localhost:5173` | Origin frontend yang diizinkan untuk CORS dan pemeriksaan CSRF |
  | `COOKIE_SECURE` | `true` | Atribut `Secure` pada cookie (set `false` untuk HTTP lokal) |
  | `COOKIE_SAME_SITE` | `Lax` | Kebijakan `SameSite` cookie (`Lax`, `Strict`, atau `None`) |
  | `UPLOAD_MAX_BYTES` | `16777216` | Batas ukuran unggah Excel dalam byte (16 MB) |
  | `LOGIN_RATE_LIMIT_MAX` | `10` | Maksimum percobaan login per username dalam satu jendela waktu |
  | `LOGIN_RATE_LIMIT_IP_MAX` | `30` | Maksimum percobaan login per IP dalam satu jendela waktu |
  | `LOGIN_RATE_LIMIT_WINDOW_SECS` | `900` | Durasi jendela rate limiting login dalam detik (15 menit) |

</details>

<div align="center">
  <h2>• testing, ci &amp; deployment •</h2>
</div>

<details>
  <summary>Testing &amp; continuous integration (CI)</summary>

  Pengujian lokal:

  ```bash
  # Pemeriksaan tipe & build frontend
  pnpm --dir frontend typecheck
  pnpm --dir frontend build

  # Pengujian integrasi & unit backend Rust (memerlukan PostgreSQL & Valkey)
  TEST_DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/rdk_test \
  TEST_REDIS_URL=redis://127.0.0.1:6379 \
  cargo test --manifest-path backend/Cargo.toml --locked
  ```

  Suite pengujian di `backend/tests/` mencakup `auth_test.rs`, `family_test.rs`, `report_test.rs`, `migration_test.rs`, `benchmark_test.rs`, dan `load_test.rs`.

  Alur CI/CD di [.github/workflows/main_rdk.yml](.github/workflows/main_rdk.yml) berjalan otomatis pada setiap `push` ke branch `main` (atau pemicu manual `workflow_dispatch`):

  1. **`verify`**: menyalakan service `postgres:16` (`rdk_test`) dan `valkey/valkey:8-alpine`, lalu menjalankan `pnpm --dir frontend install --frozen-lockfile`, `pnpm --dir frontend build`, dan `cargo test --manifest-path backend/Cargo.toml --locked`.
  2. **`publish`** (setelah `verify` lulus): membangun image multi-stage dari `Dockerfile` dan mendorongnya ke `ghcr.io/amdqeis/rdk` dengan tag SHA commit penuh dan `latest`.

</details>

<details>
  <summary>Deployment &amp; legacy migration</summary>

  - **Docker Compose**: `docker-compose.yml` menjalankan `valkey/valkey:8-alpine` (`rdk-redis`) dan `web` (`rdk-app`) yang membaca `.env`, memakai jaringan internal dan jaringan eksternal `caddy_net`, serta memiliki healthcheck ke `http://127.0.0.1:8000/api/health`.
  - **Caddy Reverse Proxy**: `Caddyfile` meneruskan `{$DOMAIN}` ke `web:8000` dengan kompresi `gzip`/`zstd`, batas body request `25MB`, dan header keamanan (`X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`, menghapus `Server`).
  - **Container Image**: dipublikasikan otomatis ke `ghcr.io/amdqeis/rdk` untuk deployment di VPS produksi.
  - **Migrasi data lama**: gunakan CLI Rust `migrate_legacy` (`backend/src/bin/migrate_legacy.rs`) untuk audit dan migrasi skema lama. Lihat panduan langkah demi langkah di [DEPLOYMENT.md](DEPLOYMENT.md).

</details>

<div align="center">
  <h2>• versioning, contributing &amp; license •</h2>
</div>

<details>
  <summary>Versioning &amp; changelog</summary>

  Proyek ini mengacu pada pola **Semantic Versioning** (`MAJOR.MINOR.PATCH`), meskipun rilis saat ini masih dilacak melalui commit branch `main` dan tag image SHA pada GHCR (belum memiliki berkas `CHANGELOG.md` terpisah).

  | Milestone | Summary |
  | --- | --- |
  | `v2.x` (aktif, `main`) | Redesign penuh ke Rust + Axum dan React 19 + TypeScript, dukungan Valkey, pipeline CI/CD GHCR, cutover produksi ke `rdk.cipamokolan.id`, pembersihan aset Flask lama, serta video demo per fitur di README |
  | `v1.x` (arsip `614ccbaa`) | Implementasi awal berbasis Flask, Jinja2, SQLAlchemy, dan PostgreSQL dengan Docker Compose |

</details>

<details>
  <summary>Contributing &amp; code of conduct</summary>

  Alur kontribusi:

  1. **Fork** repositori `amdqeis/RDK` dan buat **feature branch** dari `main` (misalnya `feat/filter-rw-summary`).
  2. Salin `.env.example` menjadi `.env` dan sesuaikan koneksi PostgreSQL serta Valkey/Redis lokal (lihat bagian Quick start).
  3. Lakukan perubahan seperlunya mengikuti pola yang sudah ada, lalu jalankan validasi:
     ```bash
     pnpm --dir frontend typecheck && pnpm --dir frontend build
     cargo test --manifest-path backend/Cargo.toml --locked
     ```
  4. Tulis pesan commit bergaya **Conventional Commits**: `feat:`, `fix:`, `docs:`, `refactor:`, atau `chore:`.
  5. Perbarui pengujian dan dokumentasi yang terdampak.
  6. Buka **Pull Request** dengan menyertakan ringkasan perubahan, nomor isu terkait (jika ada), hasil pengujian, serta tangkapan layar atau video singkat apabila mengubah antarmuka.

  **Code of Conduct**: jaga komunikasi tetap profesional, berbasis data, dan saling menghargai dalam isu, ulasan kode, maupun diskusi teknis. Jangan mengunggah data penduduk asli, kredensial, `.env`, atau token ke repositori publik.

</details>

<details>
  <summary>License</summary>

  Repositori ini belum menyertakan berkas `LICENSE` secara eksplisit. Seluruh hak cipta atas kode sumber dan aset tetap berada pada pemilik repositori hingga lisensi resmi ditambahkan.

</details>

<div align="center">
  <h2>• documentation •</h2>
</div>

- [DEPLOYMENT.md](DEPLOYMENT.md) — panduan deployment produksi, cutover, dan migrasi data lama
- [DAFTAR_FITUR_RDK.md](DAFTAR_FITUR_RDK.md) — inventaris fitur dan kebutuhan fungsional RDK
- [DESIGN.md](DESIGN.md) — panduan sistem desain antarmuka RDK
- [Arsip Flask/Jinja (614ccbaa)](https://github.com/amdqeis/RDK/tree/614ccbaa399c30cb1ed95dcf54a511e23e6ee561) — snapshot implementasi sebelumnya
