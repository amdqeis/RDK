# Deployment RDK

Project ini diasumsikan ditempatkan di server pada path:

`/var/www/app/rdk`

## Struktur aplikasi

- `app.py`: inisialisasi Flask, SQLAlchemy, Login, Mail, dan proxy awareness.
- `routes.py`: route halaman web, login, upload Excel, download template, reset password.
- `api.py`: endpoint JSON untuk tabel/data statistik.
- `model.py`: definisi model database saja. Tidak ada lagi `create_all()` atau seed otomatis saat startup.
- `wsgi.py`: entrypoint Gunicorn.
- `templates/`, `static/`, `file/`: aset tampilan dan template file Excel.

## Persiapan `.env`

Buat file `/var/www/app/rdk/.env` berdasarkan `.env.example`.

Contoh:

```env
SECRET_KEY=ganti-dengan-secret-random
DATABASE_URI=postgresql://db_user:db_password@db_host:5432/db_name
MAIL_USERNAME=mail@example.com
MAIL_PASSWORD=app-password-email
MAIL_DEFAULT_SENDER=mail@example.com
DOMAIN=app.example.com
PREFERRED_URL_SCHEME=https
SESSION_COOKIE_SECURE=true
REMEMBER_COOKIE_SECURE=true
SESSION_COOKIE_SAMESITE=Lax
```

Catatan:

- Database sudah existing, jadi cukup arahkan `DATABASE_URI` ke database yang ada.
- Jika password database mengandung karakter khusus seperti `/`, `@`, `:`, `?`, `&`, atau `+`, password harus di-URL-encode.

## Jalankan container

```bash
cd /var/www/app/rdk
docker compose up -d --build
```

## Operasional

- Flask berjalan di container `rdk-web` pada port internal `8000`.
- Caddy menangani HTTPS publik pada port `80/443` dan meneruskan request ke `rdk-web:8000`.
- Sertifikat TLS dikelola otomatis oleh Caddy berdasarkan nilai `DOMAIN`.
