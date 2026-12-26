# Status redesign RDK

Paritas aplikasi React/TypeScript + Rust/Axum terhadap RDK HTML/Python sudah aktif di runtime lokal (`127.0.0.1:3000` backend + `localhost:5173` frontend), terhubung ke PostgreSQL `rdk_dev` dan Valkey/Redis `127.0.0.1:6379` (`database: up`, `redis: up`).
Database `rdk_dev` telah diisi melalui alur migrasi nyata `migrate_legacy` (`audit` -> `migrate` -> `verify`) dari skema lama `model.py` (14 akun bcrypt termasuk `admin`, 24 KK, 78 jiwa lintas RW 01-12) dengan hasil 9/9 pemeriksaan dan 13/13 laporan cocok; CLI juga mendukung `upgrade-in-place` dengan backup `_legacy_backup_*` serta verifikasi toleran upgrade bcrypt ke Argon2id.
Rute lama (`/hasil-data`, `/input-data`, `/manual-input`, `/excel-upload`, `/page/0`-`/page/12`, `/download/{filename}`, `/logout`), sinkronisasi `popstate` + `?report=`, textarea alamat, dan urutan `RW 01`-`RW 12` (fix urutan array-index JS) telah diverifikasi lewat browser Orca tanpa console error/warning.
File deployment (`Dockerfile`, `.dockerignore`, `docker-compose.yml`, `.env.example`, `DEPLOYMENT.md`) telah diperbarui ke stack multi-stage Node 22 + Rust + Valkey non-root.
Tes lulus: `pnpm --dir frontend build`, `cargo clippy --all-targets -- -D warnings`, `auth_test` 5/5, `family_test` 5/5, `migration_test` 2/2, dan `report_test` 3/3. Cutover database lama produksi menunggu URL PostgreSQL riil dari user.
