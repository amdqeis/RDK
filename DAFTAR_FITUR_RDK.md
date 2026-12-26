# Daftar fitur Rumah Data Cipamokolan (RDK)

RDK dipakai untuk mendata keluarga dan anggotanya, memperbarui data per KK, serta melihat laporan kependudukan untuk RW 01–12. Ada **dua cara input** dan **13 tampilan Hasial Data**. Satu keluarga bisa muncul di beberapa laporan.

Gunakan bagian 1–4 sebagai daftar fungsi yang perlu dipertahankan. Bagian 5 memuat perbedaan perilaku yang perlu diselesaikan. Bagian 6–7 berisi usulan dan skenario uji untuk aplikasi baru.

Inventaris ini berdasarkan pemeriksaan kode dan templat Excel pada revisi `8c8167f`. Perilaku aplikasi dengan basis data aktif, pengiriman email, dan impor berkas belum diuji.

## 1. Pengguna dan akses

| Pengguna | Beranda dan hasil data | Input data |
| --- | --- | --- |
| Pengunjung | Melihat pengantar aplikasi, masuk, atau memulihkan kata sandi. | Menu input muncul setelah masuk. |
| Petugas RW (`01`–`12`) | Melihat daftar dan rekap untuk RW akun tersebut. | RW terisi otomatis dan terkunci pada formulir manual. Tautan unduhan mengikuti RW akun. |
| Admin dan superadmin | Melihat data lintas RW dan rincian jumlah per RW. Laporan KB merinci jumlah per metode. | Mengisi RW secara manual atau memakai templat admin. |

Di alur yang diperiksa, `admin` dan `superadmin` mendapat fungsi yang sama. Belum ditemukan layar pendaftaran, pengelolaan akun, atau pengaturan peran. Tabel ini menjelaskan menu dan penyaringan data. Batas akses pada proses simpan dan hapus dibahas di bagian 5.

## 2. Fitur dan alur utama

| ID | Fitur | Yang dapat dilakukan pengguna saat ini |
| --- | --- | --- |
| A01 | Masuk dan keluar | Masuk dengan nama pengguna dan kata sandi, tampilkan atau sembunyikan kata sandi, lihat pesan jika gagal, lalu keluar ke beranda. |
| A02 | Lupa kata sandi | Masukkan nama pengguna untuk meminta tautan lewat email terdaftar. Ada pesan untuk akun yang tidak ditemukan dan pengiriman yang gagal. |
| A03 | Atur ulang kata sandi | Buka tautan sekali pakai yang berlaku satu jam. Isi dan konfirmasi kata sandi baru. Formulir meminta minimal enam karakter. Setelah berhasil, pengguna langsung masuk. Tautan tidak valid atau kedaluwarsa mengarahkan ke permintaan ulang. |
| A04 | Beranda dan navigasi | Lihat nama pengguna, buka Input Data atau Hasil Data dari beranda dan menu utama, serta lihat pemberitahuan setelah tindakan. |
| I01 | Input manual | Isi satu KK beserta kepala keluarga, istri bila ada, dan hingga 10 anggota tambahan. Simpan sekaligus dan kembali ke formulir untuk pendataan berikutnya. |
| I02 | Unduh templat Excel | Pilih Excel Upload dari Input Data dan unduh formulir admin atau salah satu dari 12 formulir RW. Templat menyediakan pilihan isian dan validasi sel. |
| I03 | Impor Excel | Pilih berkas, unggah, lalu lihat jumlah orang yang tersimpan atau pesan kesalahan. Pembaca berkas memproses satu KK beserta anggotanya per unggahan. |
| K01 | Cari keluarga | Buka Hasil Data → Semua data. Cari berdasarkan nomor KK, nama anggota, RT, atau RW. Lihat nomor KK, kepala keluarga, RT, dan RW. |
| K02 | Lihat anggota | Buka atau tutup rincian sebuah baris keluarga untuk melihat nama, hubungan dengan kepala keluarga, dan tindakan per orang. |
| K03 | Ubah keluarga | Perbarui RT, alamat, metode KB, dan status kehamilan. Nomor KK dan RW hanya dapat dibaca di formulir. Setelah disimpan, pengguna kembali ke Semua data. |
| K04 | Ubah anggota | Buka data satu orang, perbarui biodata dan hubungan keluarga, lalu kembali ke Semua data. Ada kendala penyimpanan status menikah di bagian 5. |
| K05 | Hapus anggota | Konfirmasi penghapusan satu orang. Aplikasi mencoba menghitung ulang penanda keluarga dan memuat ulang tabel. |
| K06 | Hapus keluarga | Konfirmasi penghapusan satu KK beserta seluruh anggotanya. Tabel dimuat ulang setelah berhasil. |
| L01 | Pilih laporan | Pilih salah satu dari 13 tampilan, baca penjelasan kategori, lihat rekap dan tabel, lalu pindah ke laporan sebelumnya, berikutnya, atau kembali ke Hasil Data. |
| L02 | Telusuri tabel | Gunakan pencarian, pengurutan, pilihan jumlah baris, perpindahan halaman, dan gulir horizontal. Dukungan pencarian dan pengurutan berbeda antar kolom. |
| L03 | Hitung usia pada tanggal tertentu | Di delapan laporan berbasis usia, pilih tanggal acuan lalu tekan Tampilkan. Nilai awalnya hari ini. Tanggal ini dipakai untuk menghitung umur dari tanggal lahir, tanpa memulihkan riwayat data keluarga. |

## 3. Data yang harus terwakili di desain

| Objek | Isian dan pilihan di aplikasi lama |
| --- | --- |
| Keluarga | Nomor KK, RT, RW, alamat, metode keluarga berencana (KB), dan status hamil. Penanda disabilitas dan putus sekolah diturunkan dari data anggota. |
| Anggota | Nama, NIK, tanggal lahir, jenis kelamin, hubungan dengan kepala keluarga, status menikah, pendidikan, disabilitas, dan pekerjaan. |
| Hubungan | Kepala keluarga, istri, anak, ayah, ibu, kakek, nenek, keponakan, cucu, lainnya. |
| Status menikah | Belum menikah, menikah, cerai. |
| Pendidikan | Belum sekolah, putus sekolah, SD, SMP, SMA, S1, S2, S3. |
| Disabilitas | Tidak, netra, rungu, wicara, daksa, intelektual, psikososial, ganda. |
| Pekerjaan | Belum bekerja, buruh harian lepas, pedagang, wiraswasta, pegawai swasta/honorer, PNS/BUMN, TNI/Polri, pensiunan, mengurus rumah tangga. |
| KB | Tidak menggunakan, tradisional, kondom, pil, suntik, implan, IUD, MOW, MOP. |

**Aturan pengisian yang terlihat di kode**

- Nomor KK dan NIK memiliki batas unik masing-masing di basis data. Formulir manual meminta 16 digit. Anggota terhubung ke keluarga melalui nomor KK. RT dan RW satu digit diberi awalan nol.
- Formulir manual mewajibkan KK, RW, data kepala keluarga, dan pilihan KB. Bagian istri dan anggota tambahan boleh kosong. Jika mulai diisi, aplikasi memeriksa kelengkapan sejumlah kolom dan memberi tahu bagian yang bermasalah.
- Impor membaca kolom D pada lembar pertama. D2–D7 berisi RW, RT, alamat, KK, KB, dan kehamilan. D8–D15 untuk kepala keluarga, D16–D23 untuk istri, dan D24–D113 untuk sepuluh anggota tambahan.
- Impor memeriksa RW, KK, KB, dan kehamilan. Blok orang yang kosong dilewati, termasuk blok kepala keluarga. Blok yang terisi sebagian memicu pesan gagal. Ini berbeda dari kewajiban kepala keluarga pada formulir manual.

## 4. Peta 13 tampilan Hasil Data

Nomor mengikuti alamat `/page/0` sampai `/page/12`. Kriteria di bawah mengikuti [logika laporan legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/api.py). Rentang dengan tanda pisah mencakup kedua batas. Kolom **Tanggal** menandai laporan yang menyediakan pilihan tanggal acuan.

| No. | Tampilan | Satuan baris dan kriteria | Tanggal | Sumber data |
| --- | --- | --- | --- | --- |
| 0 | Semua data | Satu KK yang memiliki anggota. Rekap menghitung orang, tabel mengelompokkan per KK. | Tidak | `/api/all-data` |
| 1 | Keluarga pasangan usia subur (PUS) | Satu KK dengan anggota berstatus istri berusia 15–49 tahun. Usia suami tidak diperiksa. | Ya | `/api/pus` |
| 2 | Keluarga dengan ibu hamil | Satu KK dengan status hamil aktif. | Tidak | `/api/ibu-hamil` |
| 3 | Keluarga dengan balita | Satu KK dengan setidaknya satu anggota berusia di bawah 5 tahun. | Ya | `/api/balita` |
| 4 | Keluarga dengan remaja | Satu KK dengan anggota berusia 10–24 tahun yang belum menikah. | Ya | `/api/remaja` |
| 5 | Keluarga dengan lansia | Satu KK dengan anggota berusia 60 tahun atau lebih. | Ya | `/api/lansia` |
| 6 | Kelompok balita | Satu orang berusia di bawah 5 tahun. | Ya | `/api/kelompok-balita` |
| 7 | Kelompok remaja | Satu orang berusia 10–24 tahun yang belum menikah. | Ya | `/api/kelompok-remaja` |
| 8 | Kelompok wanita usia subur | Satu perempuan berusia 15–49 tahun tanpa syarat status menikah. | Ya | `/api/kelompok-usia-subur` |
| 9 | Kelompok lansia | Satu orang berusia 60 tahun atau lebih. | Ya | `/api/kelompok-usia-lansia` |
| 10 | Kelompok KB | Satu KK dalam wilayah akses. Rekap menghitung delapan metode KB. Tabel mencakup juga keluarga yang tidak menggunakan KB. | Tidak | `/api/kelompok-kb` |
| 11 | Keluarga dengan disabilitas | Satu KK dengan penanda disabilitas aktif. | Tidak | `/api/keluarga-disabilitas` |
| 12 | Keluarga dengan status putus sekolah | Satu KK dengan penanda putus sekolah aktif. | Tidak | `/api/keluarga-putus-sekolah` |

Tabel keluarga menampilkan nomor KK, kepala keluarga, RT, dan RW. Tabel individu menampilkan nama, tanggal lahir, jenis kelamin, disabilitas, dan pendidikan terakhir.

**Contoh pembeda satuan** — Satu KK berisi dua balita dan seorang kepala keluarga. Jika hanya KK ini yang terdaftar, Semua data menampilkan satu baris dan rekap tiga orang. Keluarga dengan balita menampilkan satu KK. Kelompok balita menampilkan dua orang.

## 5. Perbedaan yang perlu diselesaikan sebelum membangun ulang

| Area | Temuan di aplikasi lama | Usulan untuk desain baru |
| --- | --- | --- |
| Akses wilayah | Formulir mengunci RW, tetapi proses simpan, ubah, dan hapus belum konsisten memeriksa wilayah akun. Rute unggah, unduh, dan API laporan tidak memakai pemeriksaan login eksplisit seperti halaman utama. | Periksa sesi dan izin wilayah di server untuk setiap tindakan. Sepakati siapa yang boleh menghapus satu KK. |
| Biodata | Input manual menyimpan semua anggota tambahan sebagai anak dan mengabaikan pekerjaan istri. Formulir edit menampilkan status menikah, tetapi proses simpan melewatkannya. | Simpan pilihan pengguna dan uji dengan membuka kembali data. Perubahan status menikah harus memengaruhi laporan remaja. |
| Disabilitas dan sekolah | Saat input, teks “Tidak” pun dapat mengaktifkan penanda disabilitas. Jalur manual memakai “Putus Sekolah”, sedangkan impor dan hitung ulang mencari “Tidak Sekolah”. | Sepakati definisi putus sekolah. Gunakan satu aturan untuk input, impor, ubah, dan hapus. Periksa penanda lama sebelum memakai kembali data. |
| Jenis kelamin dan KB | Input manual dapat menyimpan `perempuan`, sedangkan laporan mencari `Perempuan`. Ada perbedaan ejaan IUD di templat dan kode. Opsi tidak memakai KB hilang saat edit dan tidak masuk rekap delapan metode. | Samakan pilihan dan nilai tersimpan di setiap jalur. Tampilkan metode di tabel KB serta jumlah keluarga tanpa KB secara terpisah. |
| Batas usia | Sebagian teks menyebut balita 0–5 tahun, remaja 10–19 tahun, dan lansia di atas 60 tahun. Aturan kueri ada di bagian 4. | Konfirmasi batas usia dan syarat PUS dengan pengelola. Pakai definisi yang sama di penjelasan, tabel, dan rekap. |
| Rekap dan filter | Rekap dimuat terpisah. Mengubah tanggal atau pencarian memuat ulang tabel tanpa memperbarui rekap. Sejumlah kolom pencarian dan pengurutan tidak sesuai dengan data yang dipakai kueri. | Tampilkan satuan KK atau orang, tanggal, dan wilayah aktif. Sinkronkan rekap dengan filter dan uji setiap kolom yang bisa diurutkan. |
| Excel | Petunjuk menyebut kolom kontak dan impor massal. Pembaca memakai posisi sel tetap untuk satu KK. Antarmuka menawarkan `.xlsx` dan `.xls` serta menyebut 16 MB. Dukungan aktual `.xls` dan penerapan batas tersebut belum terverifikasi. | Tampilkan contoh sesuai templat. Pastikan format dan ukuran yang diumumkan sesuai pengujian. Tunjukkan lokasi sel bermasalah dan jumlah orang sebelum simpan. |

## 6. Usulan prioritas redesign

1. **Pertahankan fungsi inti.** Sediakan akses akun, kedua cara input, pengelolaan keluarga dan anggota, serta seluruh hasil di bagian 4. Selesaikan perbedaan di bagian 5 agar input yang sama menghasilkan laporan yang sama.
2. **Permudah pekerjaan harian.** Gunakan tiga menu utama, yaitu Data Keluarga, Tambah Data, dan Laporan. Jadikan Semua data sebagai daftar kerja. Kelompokkan 12 laporan lain berdasarkan keluarga, individu, dan KB. Pertahankan pencarian dan posisi halaman setelah pengguna mengedit data.
3. **Persingkat input di ponsel.** Tampilkan data keluarga dan kepala keluarga lebih dulu. Buka bagian istri serta anggota sesuai kebutuhan. Pertahankan isian saat validasi gagal. Setelah berhasil, tawarkan Lihat keluarga atau Input KK berikutnya.
4. **Pertimbangkan fitur tambahan.** Tambah anggota ke KK yang sudah ada, pratinjau impor, riwayat perubahan, pemulihan data terhapus, dan ekspor rekap sesuai wilayah. Fitur ini belum ditemukan dalam alur aplikasi lama.

## 7. Checklist penerimaan aplikasi baru

Gunakan data uji fiktif. Kotak di bawah menandai pengujian yang perlu dilakukan saat aplikasi baru tersedia.

- [ ] Masuk, keluar, dan pulihkan akun. Coba juga tautan kedaluwarsa, tautan bekas, dan konfirmasi kata sandi yang berbeda.
- [ ] Bandingkan akses petugas dari dua RW, admin, dan superadmin untuk membaca, mengimpor, mengubah, serta menghapus data. Periksa juga kondisi tanpa sesi.
- [ ] Input KK dengan kepala keluarga saja dan KK dengan istri serta 10 anggota tambahan. Buka kembali dan cocokkan setiap isian.
- [ ] Bandingkan hasil input manual dan Excel untuk keluarga yang setara. Uji nomor 16 digit berawalan nol, KK atau NIK ganda, serta blok anggota yang belum lengkap.
- [ ] Cari berdasarkan KK, nama anggota, RT, dan RW. Uji urutan kolom, perpindahan halaman, hasil kosong, dan kegagalan memuat data.
- [ ] Ubah hubungan keluarga, pendidikan, disabilitas, pekerjaan, dan status menikah. Periksa ulang biodata dan kategori laporan yang terpengaruh.
- [ ] Batalkan lalu konfirmasikan penghapusan satu anggota dan satu keluarga secara terpisah. Pastikan dampak dan rekap sesuai pilihan.
- [ ] Periksa semua 13 tampilan dengan contoh dua balita dalam satu KK. Cocokkan jumlah orang, jumlah KK, dan wilayah untuk setiap peran.
- [ ] Uji tanggal tepat sebelum dan pada ulang tahun ke-5, 10, 15, 25, 50, dan 60. Bandingkan PUS dengan wanita usia subur serta remaja menikah dengan yang belum menikah.
- [ ] Uji delapan metode KB dan keluarga tanpa KB. Pastikan pengguna dapat memahami perbedaan jumlah di tabel dan rekap.
- [ ] Ulangi alur input, pencarian, edit, dan baca laporan di ponsel serta desktop.

## Rujukan implementasi

- [Alur halaman legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/routes.py), [model data legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/model.py), dan [penyaringan serta penghitungan laporan legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/api.py).
- [Formulir manual legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/manual_input.html), [unggah Excel legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/excel_upload.html), dan [templat unduhan](https://github.com/amdqeis/RDK/tree/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/file/).
- [Menu Hasil Data legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/hasil_data.html), [daftar keluarga legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/page0.html), [edit keluarga legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/update_family.html), dan [edit anggota legacy](https://github.com/amdqeis/RDK/blob/614ccbaa399c30cb1ed95dcf54a511e23e6ee561/templates/update_person.html).
