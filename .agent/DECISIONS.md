# Keputusan teknis

## 2026-12-23: Stack awal redesign (Rust + Axum dan React + TypeScript + Vite)
- Keputusan: Gunakan Rust + Axum di `backend/` dan React + TypeScript + Vite (SPA statis) di `frontend/`, berdampingan dengan kode Python lama sebagai referensi redesign.
- Alasan: Hasil build frontend statis bisa langsung dilayani backend Axum tanpa runtime Node.js tambahan di production; ekosistem React/TypeScript paling siap untuk form dinamis multi-anggota (`I01`) dan 13 tampilan tabel/laporan (`L01`–`L03`); kode lama tetap utuh untuk rujukan perilaku.
- Alternatif yang ditolak: Next.js/Nuxt mode SSR (menambah server Node.js tanpa kebutuhan SEO), Askama + HTMX + Alpine.js (pengelolaan state form 10 anggota lebih manual), Rust WASM/Leptos (ukuran muatan awal lebih besar untuk ponsel dan ekosistem komponen UI lebih terbatas).

## 2026-12-23: Arsitektur backend, autentikasi session, PostgreSQL, dan Redis
- Keputusan: Gunakan layered architecture satu arah (`handler -> service -> repository`) dengan struct konkret tanpa trait/abstraksi tambahan. PostgreSQL (`sqlx` runtime query tanpa `SELECT *` dan tanpa N+1) sebagai sumber kebenaran, Redis (`redis` 1.x `ConnectionManager`, timeout 200 ms, fail-open) untuk cache session, rate limit login, dan ringkasan 13 laporan via epoch version per RW (`rdk:ver:rw:{rw}`) dan global (`rdk:ver:all`).
- Autentikasi dan reset password: Hash password memakai Argon2id dengan dukungan verifikasi dan upgrade otomatis hash bcrypt lama saat login berhasil. Token session acak 32 byte hanya disimpan dalam bentuk hash SHA-256 di `user_sessions`; `remember_me=true` memakai `expires_at IS NULL` dengan cookie `Max-Age=34560000` yang diperpanjang otomatis saat dipakai (>= 1 jam), sedangkan `remember_me=false` berakhir 24 jam. Cookie memakai `HttpOnly`, `Secure` (env `COOKIE_SECURE`), `SameSite=Lax`, disertai proteksi `X-CSRF-Token` constant-time dan rate limit login (fallback in-memory bila Redis mati). Endpoint reset password mengembalikan `410 Gone` tanpa integrasi email/SMTP.
- Skema dan optimasi query: Pertahankan nama tabel lama (`"user"`, `family`, `person`) dengan `ON DELETE CASCADE`, constraint `CHECK` integritas, partial B-tree index pada `dob` (menggantikan `age(ref, dob)`), serta index GIN trigram `((kk::text) gin_trgm_ops)` dan `(name gin_trgm_ops)`. Ganti 12 query `COUNT(*)` per RW dan 8 query KB menjadi 1 query `GROUP BY`, gunakan `EXISTS` + `LEFT JOIN LATERAL` + batch `ANY($1)` untuk menghilangkan N+1.
- Alternatif yang ditolak: JWT stateless (sulit dicabut instan saat logout), `KEYS`/`SCAN` untuk invalidasi cache (diganti epoch counter `INCR` O(1)), `sqlx::query!` compile-time macro (memerlukan koneksi DB aktif saat build), trait repository generik (belum dibutuhkan).

## 2026-12-23: Optimasi query laporan dan pencarian pasca-load test
- Keputusan: Tambah partial covering index `idx_person_head_covering` pada `person(family_id, id) INCLUDE (name) WHERE status = 'Kepala Keluarga'`; ubah pagination laporan keluarga menjadi CTE `WITH page AS (...)` sebelum `LEFT JOIN LATERAL` kepala keluarga (kecuali `sort_by = head`); gabungkan `filtered_total` ke dalam 1 query `GROUP BY` (dan simpan bersama summary di cache Redis `rdk:report:summary2:*`) sehingga `COUNT(*)` terpisah dihapus; serta ubah pencarian `OR EXISTS` menjadi `f.kk IN (... UNION ...)`.
- Alasan: Menghilangkan SubPlan berkorelasi, menghindari pemindaian ganda antara `COUNT(*)` dan summary, dan membatasi lookup kepala keluarga hanya pada baris halaman aktif. Load test `--release` (12 user, 5.000 KK / 19.999 penduduk) naik dari 433.6 menjadi 581.2 req/s (PG+Redis) dan 253.3 menjadi 609.2 req/s (mixed R+W).

## 2026-12-23: Export laporan ke `.xlsx` dengan `rust_xlsxwriter`
- Keputusan: Tambah endpoint `GET /api/export/{report}` (menerima 13 slug laporan dengan akhiran `.xlsx` opsional, filter `reference_date`, `search`, `sort_by`, `sort_dir`, dan `rw` opsional khusus admin) memakai `rust_xlsxwriter` (`features = ["chrono"]`) di dalam `spawn_blocking`, dengan batas aman 100.000 baris, format sel Text (`@`) untuk KK/NIK/RT/RW, dan format tanggal `yyyy-mm-dd`.
- Alasan: Pure-Rust tanpa dependensi C, berbagi `zip`/`flate2`/`chrono` yang sudah ada, mencegah Excel memotong angka `0` di depan KK/NIK, dan menjaga arsitektur `handler -> service -> repository`.

## 2026-12-23: Panduan desain FE (`DESIGN.md`), Tailwind CSS v4, dan isolasi mock data Landing Page
- Keputusan: Simpan panduan desain Golden Ratio ke `DESIGN.md`; pasang `tailwindcss` v4 (`@tailwindcss/vite`) dan `lucide-react` di `frontend/`; ekstrak gambar latar base64 dari prototipe landing page ke aset biner `frontend/src/assets/landing-piknik.jpg`; implementasikan modal memakai elemen native `<dialog>` (`showModal()`, `closedby="any"` + fallback koordinat pointer Safari, serta `overscroll-behavior: contain` tanpa `overflow: hidden` di `body`); dan jaga FE terisolasi dari BE memakai mock data penuh sampai user meminta integrasi.
- Alasan: Memisahkan JPEG 627 KB dari bundle JS menjaga ukuran JS tetap ringkas dan memungkinkan cache aset serta `fetchPriority="high"` untuk LCP; Tailwind v4 tanpa config file tambahan menjaga setup minimalis; `<dialog>` native menyediakan top-layer, `Esc`, dan focus return bawaan browser; mock data mempercepat iterasi antarmuka sebelum integrasi API.
- Alternatif yang ditolak: Menyimpan data URI base64 850 KB di dalam TSX (membengkakkan bundle JS), modal `<div>` kustom (harus membuat focus trap dan handler `Esc` manual), dan menghubungkan form landing page ke API backend sebelum diminta user.

## 2026-12-23: Rotary chart showcase scroll-trigger & footer arsitektural di Landing Page
- Keputusan: Ganti panel analitik penuh tulisan pada Halaman 3 dengan komponen rotary showcase minimal (`AnalyticsPreviewSection.tsx`) berisi 5 grafik SVG/CSS RDK (Sebaran Wilayah, Kelompok Usia, Metode KB, Profil Remaja, Prioritas Keluarga) yang awalnya kosong lalu terisi saat di-scroll, dengan 1 kali perpindahan posisi kiri ke kanan yang di-scrub halus langsung oleh scroll saat masuk ke item ke-4 (`Profil Remaja`, indeks 3) dan menetap di kanan hingga item terakhir (`Prioritas Keluarga`). Tambahkan `LandingFooter.tsx` di luar `<main>` dengan palet warm espresso (`#1F0F09`), grid 3 kolom ber-border, tautan aksi/scroll aktif, dan wordmark besar `RUMAHDATA`.
- Alasan: Menghindari kepadatan teks di landing page, menghilangkan scroll-hijacking hover-only dari prototipe `rotary_showcase.tsx` agar footer selalu bisa dicapai lewat scroll normal, dan membuat perubahan sisi kartu terasa tenang dan disengaja (bukan bolak-balik setiap item).
- Alternatif yang ditolak: Scroll-trap berbasis hover dari `rotary_showcase.tsx` (menghalangi navigasi ke footer dan kurang cocok dengan scroll-trigger grafik), bolak-balik kiri-kanan di tiap item (terasa gelisah), dan CSS transition di atas update JS 60fps saat scroll-scrubbing (menimbulkan double-easing).

## 2026-12-23: Hapus seluruh popup modal dan adopsi floating dock mobile
- Keputusan: Hapus `<dialog>` modal, menu hamburger, dan seluruh section tambahan (`Data Remaja`, `Catat Data Remaja`, `Program Komunitas Remaja`, `Tentang`) sehingga landing page hanya berisi Hero, Alur (`#halaman-kedua`), Rotary Chart (`#pratinjau-analitik`), dan Footer. Untuk mobile (`< md`), gunakan unified blurred bottom pill (`MobileNavbar.tsx`) adaptasi `blurred_bottom_nav.tsx` bertema espresso hangat (`#24110A`/90 + `backdrop-blur-xl`) berisi tombol `Beranda` bulat (`#E85D24` saat aktif), `Alur`, dan drop-up `Grafik` (5 slot chart langsung dengan sliding pill `#3E2014` dan backdrop blur halaman).
- Alasan: Sesuai permintaan user agar alur landing page terasa menyatu tanpa popup, menjaga navigasi ibu jari nyaman di ponsel, dan menjaga kontras dock tinggi di atas kanvas `#FFF4EA` maupun section Sunset Orange `#E85D24`.
- Alternatif yang ditolak: Mempertahankan `<dialog>` untuk form input/direktori atau hamburger drawer mobile; dock warna cream (kontras rendah di atas `#FFF4EA`).

## 2026-12-23: Tambah halaman Dashboard (`/dashboard`) tanpa header atas dan tanpa dependensi baru
- Keputusan: Pasang adaptasi `rdk_dashboard.tsx` sebagai `frontend/src/pages/DashboardPage.tsx` di rute `/dashboard` memakai pengecekan `window.location.pathname` + listener `popstate` di `App.tsx`, tanpa mengubah Landing Page. Hapus seluruh blok `<header>` atas sesuai gambar `[Image #1]` (judul, badge peran, subtitle, dropdown peran, tombol `Ekspor`, dan tombol `+ Tambah Data`). Ganti chart `recharts` menjadi bar chart CSS/HTML dan donut chart pure SVG interaktif tanpa menambah paket `recharts` ataupun `react-router-dom`.
- Alasan: Mematuhi aturan `AGENTS.md` agar tidak menambah dependensi baru tanpa persetujuan serta tidak menambah tombol/tautan di Landing Page tanpa diminta; menjaga seluruh tema frontend seragam dengan palet Golden Ratio `DESIGN.md` (`#FFF4EA`, `#FFFBF7`, `#E85D24`, `#B53014`, `#4A2516`, `#2B7A62`, `#7B4272`).
- Alternatif yang ditolak: Memasang `recharts` dan `react-router-dom` tanpa persetujuan user; mempertahankan tema gelap monokrom terpisah di `/dashboard`.





## 2026-12-24: Gunakan report server sebagai sumber tunggal dashboard
- Keputusan: Hapus dataset keluarga contoh dan kalkulasi dashboard lokal dari flow aktif; sajikan report 13 kategori dari API, filter RW/RT/KB diterapkan di query, summary, dan ekspor, serta tampilkan agregat dashboard sebagai unavailable sampai ada endpoint agregat yang tervalidasi.
- Alasan: Laporan kategori bisa tumpang tindih sehingga penjumlahannya bukan total unik; data contoh atau KPI dari halaman terbatas dapat memberi angka operasional yang salah. Mutasi hanya mereferensikan ID server, dan CSV secara eksplisit hanya halaman aktif.
- Alternatif yang ditolak: Mempertahankan mock di balik report nyata, menjumlahkan kategori overlap untuk KPI, atau membuat CSV lokal tampak seperti ekspor semua hasil.

## 2026-12-24: Ikat preview dan hasil report pada input query yang tepat
- Keputusan: Preview impor menyimpan identitas objek File dan hanya bisa commit berkas yang sama; report menyimpan query key dan membuang hasil/error lama ketika filter berubah. Aksi create, CRUD, import, CSV, XLSX dan template memakai pending guard.
- Alasan: Mencegah respons asinkron lama mengubah berkas atau baris yang dapat dikonfirmasi/diunduh, dan mencegah submit ganda.
- Alternatif yang ditolak: Menganggap nama/ukuran file cukup sebagai identitas, atau membiarkan data report terakhir tersedia saat query baru gagal.

## 2026-12-24: Pertahankan satu kepala untuk KK beranggota
- Keputusan: Keluarga baru selalu punya satu kepala; blok anggota tambahan tidak boleh memakai status Kepala Keluarga/Istri; perubahan relasi serial di bawah lock KK dan menolak kepala/istri ganda serta demote/hapus satu-satunya kepala selama anggota lain masih ada.
- Alasan: Semua jalur create/import/add/update/delete perlu menjaga relasi yang dipakai report dan akses keluarga.
- Alternatif yang ditolak: Menangani invariant hanya di UI, atau mengizinkan relasi invalid dan membiarkan report menampilkan kepala tidak ditemukan.

## 2026-12-24: Agregat dashboard dan CSV penuh dengan batas eksplisit
- Keputusan: Ringkasan dashboard memakai satu query agregat per keluarga dengan predicate usia dari helper report, scope RW di SQL, dan per-RW hanya untuk admin/superadmin. CSV penuh memakai query report yang sama, proyeksi kolom tabel tetap tanpa NIK/alamat, hard cap 100.000 baris dan 32 MiB, serta dua slot ekspor bersamaan.
- Alasan: KPI harus menghitung keluarga sekali dan orang sebagai unit terpisah; ekspor penuh perlu menghindari partial download, data tambahan pribadi, serta pertumbuhan memori tanpa batas. FE menyarankan XLSX atau impor CSV sebagai teks untuk menjaga nol awal/presisi.
- Alternatif yang ditolak: Menjumlahkan kategori overlap, membuka agregat RW ke akun RW, mengekspor semua field backend, atau mempertahankan CSV halaman aktif setelah batas statis tersedia.

## 2026-12-24: Batasi parameter report dan sanitasi kesalahan import
- Keputusan: Report menolak pencarian lebih dari 200 karakter, kolom/arah sort yang tidak dikenal, tanggal acuan di bawah 1901, dan field query asing; offset dihitung terikat dan ditolak jika melewati batas. Kesalahan file Excel, multipart, tanggal, dan NIK ganda tidak mengulang nilai input atau detail parser.
- Alasan: Parameter ekstrem tidak boleh panic saat menghitung usia atau overflow OFFSET, sementara respons validasi tidak perlu membocorkan data pribadi maupun detail parser internal.
- Alternatif yang ditolak: Mengandalkan batas database untuk offset dan menampilkan input/error parser lengkap dalam respons Bad Request.

## 2026-12-24: Gunakan PostgreSQL untuk autentikasi sesi dan peer IP untuk limiter
- Keputusan: Setiap autentikasi membaca sesi aktif beserta role dari PostgreSQL, tanpa memakai cache sesi; login rate-limit mempertahankan counter Redis per key dan memakai fallback memori maksimal 20.000 key yang menolak key baru saat penuh, dengan nama pengguna maksimal 80 karakter. IP login berasal dari socket peer karena belum ada batas proxy tepercaya yang dikonfigurasi. Impor menolak KK/NIK numerik, menolak blok anggota setelah kapasitas, dan report menolak offset di atas 10.000.000.
- Alasan: Revocation dan downgrade role berlaku pada autentikasi berikutnya tanpa stale cache atau refill race; limiter tidak melupakan counter karena cache Redis gagal dan tidak menerima IP palsu dari header. Pembacaan sesi DB menambah beban dan membuat autentikasi gagal tertutup saat DB tidak tersedia; saat fallback limiter penuh, login baru tertahan sampai key kedaluwarsa.
- Alternatif yang ditolak: Cache sesi TTL satu jam, mempercayai forwarded header tanpa allowlist proxy, membiarkan fallback memori tumbuh tanpa batas, dan menerima identifier spreadsheet yang mungkin sudah dibulatkan Excel.

## 2026-12-24: Reservasi login dan ekspor memakai batas konsisten
- Keputusan: Login mereservasi counter username dan IP bersama-sama lewat Redis Lua atau satu critical section fallback sebelum verifikasi; sukses melepas satu reservasi tanpa menghapus hitungan kegagalan lain. Lookup ID di luar RW memakai respons not-found, konflik unique constraint generik, dan logout tidak mengirim cookie refresh. Query summary/data/member XLSX memakai transaksi repeatable-read read-only, sementara CSV/XLSX berbagi satu slot ekspor dan writer XLSX berhenti saat mencapai 32 MiB. XLSX di-preflight untuk maksimal 256 entry dan 32 MiB expanded size sebelum calamine memuat workbook; import hanya berjalan satu per proses.
- Alasan: Pencegahan bypass konkurensi, enumerasi lintas-RW dan cookie sesi yang hidup kembali; ekspor harus menunjukkan data dari satu snapshot serta membatasi paralelisme dan buffer hasil.
- Alternatif yang ditolak: Check lalu increment terpisah, detail konflik yang menyatakan identifier sudah terpakai, query ekspor lintas snapshot, dan writer XLSX tanpa cap.

## 2026-12-24: Ikat release limiter pada token dan batasi format impor yang aman
- Keputusan: Redis dan fallback memori menyimpan token reservasi unik per percobaan, sehingga release hanya menghapus token itu. Import hanya menerima XLSX ZIP dengan entry tanpa kompresi, ukuran paket maksimal 32 MiB, 256 entry, serta worksheet maksimal 1.024 baris x 16 kolom; XLS dan XLSX dengan kompresi ditolak karena dependency langsung untuk bounded inflate tidak tersedia.
- Alasan: Release lama tidak boleh mengurangi reservasi baru setelah counter expired; mode STORE membuat ukuran expanded sama dengan bytes yang sudah dibatasi sebelum parser mematerialisasi range.
- Alternatif yang ditolak: Decrement counter berdasarkan key saja, mempercayai ukuran expanded yang dinyatakan pada ZIP terkompresi, dan menerima `.xls` tanpa preflight dimensi.

## 2026-12-24: Preflight XLSX dengan ZIP inflater yang dibatasi
- Keputusan: Tambahkan `zip` 9.10.1 sebagai dependensi langsung dengan default features mati dan hanya fitur DEFLATE. Sebelum Calamine membuka workbook, stream semua entry dan hitung hasil expanded aktual dengan batas 8 MiB per entry, 32 MiB total, 256 entry, serta batasi XML worksheet hingga 1.024 baris x 16 kolom; impor hanya menerima `.xlsx`, sementara `.xls` tetap ditolak dan tidak lagi ditawarkan UI.
- Alasan: XLSX resmi memakai DEFLATE, sehingga menolak kompresi mematahkan semua templat. Batas pada output inflater memberi perlindungan terhadap ZIP bomb yang tidak disediakan oleh ukuran terkompresi maupun declared size, tanpa menambah parser CFB untuk format XLS.
- Alternatif yang ditolak: Mengandalkan ukuran ZIP yang dideklarasikan, memakai deteksi format otomatis tanpa ikatan ekstensi, atau menambah dependensi CFB tanpa kebutuhan dan persetujuan terpisah.

## 2026-12-24: Validasi directory ZIP sebelum metadata XLSX
- Keputusan: Periksa EOCD dan central directory sebelum membangun ZipArchive; batasi 256 record, tolak nama duplikat setelah normalisasi path yang dipakai Calamine, ZIP64/multi-disk, offset invalid, enkripsi, dan metode selain STORE/DEFLATE. Resolve sheet pertama melalui relasi workbook dan validasi part yang sama sebelum membuka Xlsx, termasuk koordinat serta maksimal 16.384 cell.
- Alasan: Membatasi alokasi metadata sebelum parser ZIP, menghindari alias nama yang dibaca Calamine sebagai entry sama, dan mencegah dimensi part lain dipakai sebagai bukti untuk sheet terpilih.
- Alternatif yang ditolak: Mengandalkan ZipArchive.len() setelah konstruksi atau mengasumsikan worksheet berada di path xl/worksheets/.

## 2026-12-24: Batasi cell lewat reader XLSX sebelum Range padat
- Keputusan: Setelah memilih nama sheet pertama, gunakan `Xlsx::worksheet_cells_reader()` untuk memeriksa `dimensions()` dan setiap posisi dari `next_cell()` sebelum memanggil `worksheet_range()`; pertahankan pemeriksaan Range sesudahnya.
- Alasan: Pemeriksaan XML manual tidak menjamin interpretasi yang sama dengan Calamine untuk relationship, atribut, dan posisi implisit cell; reader streaming mengikat pemeriksaan pada sheet yang benar tanpa membangun Range padat terlebih dahulu.
- Alternatif yang ditolak: Menganggap XML worksheet yang ditemukan dengan nama path atau dimensi deklaratif sudah pasti sama dengan data yang akan dibaca Calamine.

## 2026-12-26: Tool migrasi non-destruktif (`migrate_legacy`) dan verifikasi rekonsiliasi penuh
- Keputusan: Tambahkan modul `backend/src/migration.rs` dan CLI `backend/src/bin/migrate_legacy.rs` dengan subcommand `audit`, `migrate`, dan `verify` yang membaca database lama dalam transaksi `REPEATABLE READ, READ ONLY`, menormalisasi nilai kotor (`gender`, `menikah`, `kb`, `disability`, `pendidikan`, `pekerjaan`, `rt`/`rw`), menghitung ulang flag `family.disability` dan `family.putus_sekolah`, menolak kesalahan pemblokir atau target non-kosong, menyalin data secara transaksional sambil mempertahankan PK, menyinkronkan sequence `SERIAL`, dan memverifikasi paritas baris, kunci, enum kanonik, `ON DELETE CASCADE`, sequence, 13 laporan, serta `dashboard_summary`.
- Alasan: Database SQLAlchemy lama memiliki kolom nullable, panjang kolom sempit, FK tanpa `ON DELETE CASCADE`, variasi enum tidak konsisten, dan flag keluarga korup akibat bug logika Python. Pendekatan non-destruktif menjaga database lama tetap utuh untuk rollback dan tidak mengubah file migrasi SQL yang sudah diterapkan.
- Alternatif yang ditolak: Mengubah database lama secara in-place, mengedit migrasi `20261223000001_initial_schema.sql`, atau mengandalkan salinan mentah `pg_dump` tanpa normalisasi dan rekonsiliasi laporan.

## 2026-12-26: Routing SPA HTTP 200 eksplisit dan paritas antarmuka laporan/CRUD
- Keputusan: Daftarkan `ServeFile` pada rute SPA dikenal (`/login`, `/login/{*rest}`, `/dashboard`, `/dashboard/{*rest}`) sebelum `ServeDir` fallback di `backend/src/lib.rs`. Perluas `preflight_sheet_xml` agar mendukung atribut koordinat `r` implisit pada OOXML, perluas pencarian laporan individu (`push_person_where`) ke `family_id`, `rt`, dan `rw`, serta selaraskan UI (`DashboardPage`, `BackendReportTable`, `DashboardInputView`, `LoginPage`) dengan `DAFTAR_FITUR_RDK.md` (checkbox `remember_me`, reset form manual pasca-simpan, pilihan templat admin + 12 RW, kartu pratinjau impor `.xlsx`, direktori 13 laporan berkelompok, rekapitulasi RW/KB, pengurutan kolom `<th aria-sort>`, ukuran halaman, form anggota dengan dropdown kanonik, dan konfirmasi hapus `<dialog>` native).
- Alasan: `ServeDir::not_found_service` mengembalikan status HTTP `404` pada rute SPA `/login` dan `/dashboard`; pemisahan `Hasil Data` dan `Laporan` serta rekapitulasi sinkron menutup selisih fungsi terhadap aplikasi Python/HTML lama tanpa menambah dependensi baru.
- Alternatif yang ditolak: Membiarkan status 404 pada rute SPA, memakai `window.confirm()`, atau menyimpan daftar opsi non-kanonik yang berbeda dari validasi backend.

## 2026-12-26: Mode `upgrade-in-place`, kompatibilitas URL lama, urutan RW, dan Docker Rust+React
- Keputusan: Tambahkan subcommand `migrate_legacy upgrade-in-place` (membuat snapshot `_legacy_backup_*`, melepas FK lama, menyelaraskan tipe kolom/NOT NULL/default, mengganti FK menjadi `ON DELETE CASCADE`, menyinkronkan sequence, dan memakai `.persistent(false)` pada query audit agar terhindar dari error `cached plan must not change result type`), serta buat `verify` toleran terhadap upgrade hash bcrypt `$2a$/$2b$/$2y$` menjadi `$argon2id$`. Tambahkan redirect/alias URL lama (`/hasil-data`, `/input-data`, `/manual-input`, `/excel-upload`, `/page/0`-`/page/12`, `/download/{filename}`, `/logout`), resolusi path default `frontend/dist` dan `file` dari root maupun `backend/`, sinkronisasi `popstate` + `?report=`, textarea alamat, sorting eksplisit `Object.entries(per_rw)`, serta perbarui `Dockerfile`, `.dockerignore`, `docker-compose.yml`, `.env.example`, dan `DEPLOYMENT.md` ke build multi-stage Rust + React + Valkey.
- Alasan: Mendukung alur restore `pg_dump` produksi, mencegah false failure `verify` setelah login pertama, menjaga bookmark URL lama tetap hidup, memperbaiki urutan key numerik JS (`RW 10-12` sebelum `RW 01-09` yang ditemukan saat UAT browser Orca), dan menyelaraskan konfigurasi deployment dengan stack baru.
- Alternatif yang ditolak: Mempertahankan `Dockerfile` Python/Gunicorn, mengandalkan urutan objek JS untuk key numerik, atau menjalankan upgrade in-place tanpa tabel backup.

## 2026-12-26: Pisahkan snapshot sumber dari integrasi skema Rust
- Keputusan: Pertahankan salinan sumber penuh di `rdk_remote_stage_20261226` dan arahkan migrasi aplikasi ke database lokal staging baru, sementara `rdk_dev` tetap utuh. Simpan dua `password_reset_token` sumber hanya di snapshot mentah dan jangan mengaktifkannya di aplikasi.
- Alasan: `rdk_dev` berisi data yang berbeda, dengan benturan username dan NIK yang tidak identik; snapshot empat tabel sumber telah terverifikasi dan menjaga token yang tidak memiliki model target.
- Alternatif yang ditolak: Migrasi langsung ke `rdk_dev` yang sudah terisi atau mengabaikan dua token reset saat menyatakan salinan sumber lengkap.

## 2026-12-27: Rollback deployment Rust setelah konfigurasi port invalid
- Keputusan: Pulihkan compose dan environment project Hostinger `rdk` sebelumnya setelah container Rust restart dengan `Configuration(InvalidPort)`, walau Compose readback menampilkan port 8000; pertahankan semua database.
- Alasan: Health aplikasi baru tidak dapat dibuktikan dan action create mengganti service aktif; rollback in-memory memulihkan container `rdk-app` image `rdk-web` yang running.
- Alternatif yang ditolak: Membiarkan project baru restart berulang atau mengubah database sebelum aplikasi health.

## 2026-12-27: Deploy image Rust memakai URI PostgreSQL canonical
- Keputusan: Gunakan URL DB target yang dibangun dengan decode dan percent-encode kredensial URI, host/port eksplisit, path `rdk_rust_stage_20261226`, dan `sslmode=require`; ganti project Hostinger `rdk` dengan image GHCR SHA yang sudah diuji lokal.
- Alasan: URI sumber berisi karakter reserved dan encoding langsung berujung parse/auth failure; canonical URI lulus health lokal, kemudian container aktif dan API publik menunjukkan database serta Redis up.
- Alternatif yang ditolak: Meneruskan `DATABASE_URI` mentah atau melanjutkan deploy tanpa health lokal.

## 2026-12-27: Hapus runtime Flask/Jinja dari tree aktif
- Keputusan: Hapus modul Flask, Jinja templates, requirements Python, skrip setup/seed lama, dan logo RDK duplikat dari tree aktif. Pertahankan workbook Excel di `file/`, logo Telkom unik, backend/frontend Rust, database, snapshot, dan riwayat Git; tautan legacy pada katalog fitur menunjuk ke commit historis.
- Alasan: Docker dan CI menjalankan React/Rust, sedangkan route `/templates/{filename}` mengambil workbook dari `file/` dan tidak memakai folder Jinja. Ini mengecilkan source tree tanpa memutus fitur unduhan Excel atau bukti migrasi.
- Alternatif yang ditolak: Menghapus workbook, rewrite Git history untuk menghilangkan file lama, atau menghapus image `rdk-web` rollback melalui operasi project-level yang akan menyentuh layanan aktif.

## 2026-12-27: Build image GHCR dan cutover Rust di Hostinger
- Keputusan: Ganti workflow Azure Python dengan CI frontend/Rust dan publish image multi-stage ke GHCR memakai `GITHUB_TOKEN`, tag SHA, serta source label. Deploy image SHA melalui Hostinger MCP ke project `rdk` dan arahkan aplikasi ke database migrasi `rdk_rust_stage_20261226`.
- Alasan: Hostinger MCP hanya menerima image siap pakai dan penggantian project memerlukan image reproducible; tag SHA memberi artefak yang dapat dilacak, sementara database stage mempertahankan source RDK untuk rollback.
- Alternatif yang ditolak: Menjalankan kembali deploy Python Azure, membangun image di operasi MCP yang tidak mendukung Dockerfile, atau menggunakan database `rdk_dev` yang berisi data berbeda.
