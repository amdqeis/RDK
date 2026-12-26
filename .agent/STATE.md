# Status redesign RDK

RDK Rust/Axum + React aktif di Hostinger VM `1074455`; Caddy melayani `https://rdk.cipamokolan.id` dengan TLS valid, dan `/api/health` HTTP 200 melaporkan status `ok`, database `up`, Redis `up`. Image aktif adalah `ghcr.io/amdqeis/rdk:sha-123553174c09b3fb9b21c7cf1e246661240a2cac`.
Database aplikasi `rdk_rust_stage_20261226` terhubung melalui TLS dan berisi 14 akun, 1.467 KK, 4.866 jiwa, Diploma III=4, Pelaut=1, nol person yatim. Migrasi sebelumnya lulus 9/9 pemeriksaan dan 13/13 laporan; source `RDK`, `rdk_dev`, raw snapshot, serta database lain dipertahankan.
Workflow main mengganti Azure Python dengan verifikasi frontend/Rust dan publish image GHCR. Workflow `52020192023` lulus pada commit `614ccbaa399c30cb1ed95dcf54a511e23e6ee561`; image SHA dapat ditarik anonim.
Legacy Flask/Jinja dan logo RDK duplikat sedang dihapus dari tree aktif setelah audit referensi. Endpoint `/templates/{filename}` Rust menyajikan workbook dari `file/`, jadi 13 file Excel tetap dipertahankan; `static/file/logo telkom.png` juga tetap ada.
GitHub-token-shaped value di `vps-setup.txt` sudah dilaporkan direvoke oleh pengguna; nilai tetap ada di riwayat Git karena riwayat tidak ditulis ulang. `pw.py` lama membuat akun admin dengan password literal; status penggantian password akun aktif masih dikonfirmasi.
Image `rdk-web` lama tetap sebagai rollback karena Hostinger MCP tidak memiliki penghapusan image tunggal yang aman. Tidak ada DB atau layanan aktif yang dihapus untuk cleanup ini.
