# RDK — Cipamokolan Data Keluarga

Web application for managing household and family records (`Data Keluarga` RW 01 - RW 12) and demographic statistics in Kelurahan Cipamokolan, supporting manual entry, Excel template download/upload, and role-based dashboards.

Live: [rdk.cipamokolan.id](https://rdk.cipamokolan.id)

## Demo

### 1. Dashboard Kependudukan dan Laporan Analitik

![Demo Dashboard dan Laporan RDK](docs/demo-dashboard-laporan.gif)

[Tonton video penuh (MP4)](docs/demo-dashboard-laporan.mp4)

Durasi: 18 detik (database PostgreSQL lokal berisi 195 keluarga dan 771 jiwa lintas RW 01 - RW 12).

- 9 kartu KPI penduduk, filter tanggal acuan, dan grafik batang KK serta jiwa per RW
- Navigasi 13 laporan kependudukan (`Utama`, `Keluarga`, `Individu`, `KB`) dengan tombol ekspor CSV dan XLSX
- Rekapitulasi tersinkronisasi untuk `1. Keluarga PUS`, `10. Kelompok KB` (8 metode KB dan `Tidak Menggunakan KB`), serta tabel individu `9. Kelompok Lansia`

### 2. Pengelolaan Data Keluarga, Input Manual, dan Impor Excel

![Demo Pengelolaan Data dan Input RDK](docs/demo-data-input.gif)

[Tonton video penuh (MP4)](docs/demo-data-input.mp4)

Durasi: 19 detik.

- Filter server-side (`RW 01`, RT, metode KB, pencarian) pada `Hasil Data Keluarga`
- Panel `Rincian` keluarga dengan daftar anggota, aksi `Ubah`/`Hapus`, dan form inline `Ubah keluarga`
- Formulir `Input Manual (1 KK)` dengan toggle `Tambahkan Data Istri` yang memperbarui ringkasan jiwa otomatis
- Tab `Impor Excel` dengan panduan struktur sel, pilihan templat RW/admin, `Unduh templat`, dan area unggah `.xlsx`

## Features

- Authentication, role-based access control, and email password reset (`Flask-Login`, `Flask-Bcrypt`, `Flask-Mail`)
- Manual input and bulk Excel upload/download using RW templates (`file/Form_Data_Keluarga_RW01.xlsx` - `RW12.xlsx`, `Form_Data_Keluarga_admin.xlsx`)
- Family and individual record management (`update-family`, `delete-family`, `update-person`, `delete-person`)
- Demographic JSON analytics endpoints:
  - `/api/all-data`
  - `/api/pus`, `/api/ibu-hamil`, `/api/balita`, `/api/remaja`, `/api/lansia`
  - `/api/kelompok-balita`, `/api/kelompok-remaja`, `/api/kelompok-usia-subur`, `/api/kelompok-usia-lansia`, `/api/kelompok-kb`
  - `/api/keluarga-disabilitas`, `/api/keluarga-putus-sekolah`

## Tech Stack

- **Backend**: Python, Flask, Flask-SQLAlchemy, Flask-Login, Flask-Bcrypt, Flask-Mail
- **Data Processing**: Pandas, OpenPyXL
- **Database**: PostgreSQL
- **Deployment**: Gunicorn, Docker Compose, Caddy (with external `caddy_net` network)

## Project Structure

```text
app.py              # Flask application and extensions initialization
config.py           # Environment-based configuration
model.py            # SQLAlchemy models
routes.py           # Web routes, auth, CRUD, Excel upload/download
api.py              # Demographic analytics JSON endpoints
wsgi.py             # Gunicorn entrypoint
templates/          # Jinja2 HTML templates
static/             # Static assets
file/               # RW Excel templates
DEPLOYMENT.md       # Production deployment notes
```

## Setup and Run

### Local Development

```bash
python -m venv venv
source venv/bin/activate
pip install -r requirements.txt
cp .env.example .env
```

Edit `.env` and configure `SECRET_KEY`, `DATABASE_URI`, `MAIL_USERNAME`, `MAIL_PASSWORD`, `MAIL_DEFAULT_SENDER`, and `DOMAIN`, then start the server:

```bash
gunicorn --bind 0.0.0.0:8000 wsgi:app
```

### Docker Compose

Ensure the external Docker network `caddy_net` exists, then run:

```bash
docker compose up -d --build
```

See [DEPLOYMENT.md](DEPLOYMENT.md) for full deployment instructions.
