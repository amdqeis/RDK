# DESIGN.md — Panduan Desain Frontend Rumah Data Keluarga (RumahData)

Dokumen ini menjadi acuan desain resmi untuk pengembangan antarmuka Rumah Data Keluarga (RumahData)—aplikasi pencatatan dan pemantauan tumbuh kembang remaja berbasis keluarga. Semua keputusan warna, tipografi, tata letak, komponen, dan motion di bawah ini diturunkan langsung dari landing page yang telah disetujui agar seluruh halaman lanjutan (Dashboard, Direktori Remaja, Form Pendataan, Statistik) tetap konsisten.

Catatan pengembangan: selama tahap desain antarmuka, frontend menggunakan data mockup terlebih dahulu dan belum dihubungkan ke backend sampai diminta untuk integrasi.

## 1. Prinsip Desain Utama

- **Hangat, Tenang, dan Manusiawi**: Suasana visual memadukan cahaya senja taman yang akrab bagi remaja dengan keteraturan editorial yang mudah dipindai oleh kader maupun keluarga.
- **Anti-Clutter & Ruang Negatif Terjaga**: Hindari tumpukan kartu berlebih, badge dekoratif yang tidak perlu, atau teks penjelas panjang di halaman utama. Biarkan ilustrasi dan tipografi bernapas.
- **Ikon-Sentris & Ringkas**: Gunakan label singkat dan ikon garis bersih (`lucide-react`) untuk menggantikan paragraf instruksi yang panjang.
- **Motion Bertujuan (Purposeful Motion)**: Setiap animasi harus memberi umpan balik fisik atau hierarki ruang (paralaks berbobot, underline hover terarah, tekan tombol taktil)—bukan efek dekoratif berlebihan.

## 2. Sistem Warna — Golden Ratio (phi = 1.618)

Palet warna diturunkan secara matematis dari warna utama Sunset Orange (`H0 = 17 deg`) menggunakan sudut emas (golden angle ~`137.508 deg`) serta proporsi dominansi golden ratio (`61.8%` kanvas netral, `23.6%` primary, `9.0%` secondary, `5.6%` accent).

| Peran | Nama Token | Hex | Turunan Sudut / Proporsi | Penggunaan Utama |
| --- | --- | --- | --- | --- |
| Dominant Canvas | Apricot Cream | `#FFF4EA` | 61.8% · Netral Hangat | Latar halaman, ruang negatif, gradasi pelindung teks |
| Elevated Surface | Warm Ivory | `#FFFBF7` | Permukaan Kartu/Modal | Background modal, drawer, panel form, dropdown mobile |
| Pure Surface | Pure White | `#FFFFFF` | Kontras Input & Pill | Field input, baris tabel/daftar, teks tombol primary |
| Primary | Sunset Orange | `#E85D24` | 23.6% · H0 = 17 deg | Tombol CTA utama, aksen kata judul, hover underline, fokus input |
| Primary Hover | Burnt Orange | `#D24B16` | Shade Primary (-8% L) | State hover tombol utama dan interaksi aktif |
| Primary Ink | Deep Vermilion | `#B53014` | Shade Primary (L 39%) | Judul utama (`h1`, `h2`), nama brand, link navigasi aktif |
| Body Ink | Espresso Brown | `#4A2516` | Teks Primer (WCAG AAA) | Teks isi utama, nilai data, label penting di permukaan terang |
| Muted Ink | Warm Cocoa | `#633C2C` | Teks Sekunder | Label form, metadata baris, link nav inaktif (`#6A3D2B`) |
| Secondary | Park Sage Teal | `#2B7A62` | 9.0% · H1 = 155 deg (+137.5 deg) | Status terverifikasi, indikator sukses, bar grafik kategori tengah |
| Accent | Dusk Plum | `#7B4272` | 5.6% · H2 = 292 deg (+275 deg) | Tag kategori keluarga, sorotan statistik minor, kategori usia akhir |

### Variabel CSS Siap Pakai

```css
:root {
  --rdk-canvas: #FFF4EA;
  --rdk-surface: #FFFBF7;
  --rdk-white: #FFFFFF;

  --rdk-primary: #E85D24;
  --rdk-primary-hover: #D24B16;
  --rdk-primary-ink: #B53014;
  --rdk-primary-gradient: linear-gradient(95deg, #F06D2F 0%, #E85D24 55%, #D14716 100%);

  --rdk-secondary: #2B7A62;
  --rdk-accent: #7B4272;

  --rdk-text: #4A2516;
  --rdk-text-muted: #633C2C;
  --rdk-nav-muted: #6A3D2B;

  --rdk-border-subtle: rgba(232, 93, 36, 0.15);
  --rdk-border-input: rgba(232, 93, 36, 0.25);
  --rdk-shadow-primary: 0 10px 28px rgba(232, 93, 36, 0.28);
  --rdk-shadow-modal: 0 28px 70px rgba(74, 37, 22, 0.22);
}
```

## 3. Tipografi & Skala Ukuran

Menggunakan pasangan **Playfair Display** (serif editorial untuk judul berdampak) dan **Inter** (sans-serif geometris untuk keterbacaan antarmuka dan data). Ukuran, bobot, dan jarak huruf berikut bersifat mengikat agar hierarki visual tetap identik di seluruh halaman.

```css
@import url('https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600&family=Playfair+Display:wght@500;600&display=swap');
```

| Elemen | Font Family | Ukuran (Mobile -> Desktop) | Weight | Line Height | Tracking |
| --- | --- | --- | --- | --- | --- |
| Hero Headline (`h1`) | Playfair Display | 42px -> 52px (`sm`) -> 58px (`md`) -> 64px (`lg`) | 500 | 1.07 | -0.015em |
| Modal / Section Title (`h2`) | Playfair Display | 23px | 500 | 1.2 | -0.01em |
| Brand Name (Navbar) | Inter | 15.5px | 500 | 1.2 | -0.01em |
| Navigasi Utama | Inter | 13px | 400 (inaktif) / 500 (aktif) | 1.4 | 0.005em |
| Tombol CTA Utama | Inter | 12.5px -> 13px (`sm`) | 500 | 1.2 | 0 |
| Teks Isi / Input | Inter | 13px - 13.5px | 400 - 500 | 1.5 - 1.6 | 0 |
| Label Form & Metadata | Inter | 11.5px | 500 - 600 | 1.4 | 0 |
| Badge / Chip Mikro | Inter | 10.5px | 500 - 600 | 1.2 | 0 |

Aturan Angka Data: Selalu gunakan `tabular-nums` pada angka statistik, usia remaja, persentase, dan tabel agar kolom numerik sejajar rapi.

## 4. Layout, Spacing & Struktur Halaman

- **Max Container Width**: `max-w-[1440px] mx-auto`
- **Horizontal Page Padding**: `px-6 sm:px-10 md:px-12 lg:px-16`
- **Top Navbar Padding**: `pt-5 md:pt-7`
- **Hero Content Offset**: `max-w-[440px] md:ml-[5%] lg:ml-[6.5%]` dengan jarak vertikal antara headline dan baris CTA sebesar `mt-7 sm:mt-8`.
- **Aturan Hero Bersih**: Tidak menggunakan eyebrow badge di atas `h1`, tidak menambahkan paragraf subjudul di bawah `h1`, dan tidak menaruh widget/bar status di bagian bawah landing page.
- **Border Radius**:
  - Tombol CTA & badge status: `rounded-full` (`9999px`)
  - Modal / Dialog utama: `rounded-[24px]`
  - Kartu item data & dropdown: `rounded-2xl` (`16px`)
  - Field input & select: `rounded-xl` (`12px`)

## 5. Spesifikasi Komponen UI

### 5.1 Navigation Bar

- **Struktur 3 Zona**: Brand di kiri menggunakan logo resmi RDK (`frontend/src/assets/logo-rdk.png`, tinggi `h-9 sm:h-11 w-auto`, rasio asli `760x497`), 5 menu sejajar di tengah (`Beranda`, `Data Remaja`, `Statistik`, `Program`, `Tentang` dengan `gap-7 lg:gap-10`), dan 1 tombol pill utama (`Mulai Catat`) di kanan.
- **Responsif Mobile**: Menu tengah dan tombol CTA desktop diringkas menjadi tombol hamburger bulat (`w-9 h-9 rounded-full`) yang membuka panel dropdown `bg-[#FFF8F2]/95 backdrop-blur-xl`.
- **Animasi Underline Hover**:
  - Garis bawah setinggi `1.5px` diposisikan `-bottom-1.5` (`6px` di bawah teks) dengan `origin-left` dan durasi `300ms ease-out`.
  - Menu aktif: `bg-[#B53014] opacity-100 scale-x-100`.
  - Menu inaktif saat hover: `bg-[#E85D24] opacity-0 scale-x-0 group-hover:opacity-100 group-hover:scale-x-100`.

### 5.2 Tombol (Buttons)

- **Primary Pill Button**: `bg-[#E85D24] hover:bg-[#D24B16] text-white px-5 sm:px-6 py-3 rounded-full shadow-[0_10px_28px_rgba(232,93,36,0.28)]`. Ikon panah kanan (`ArrowRight`) bergeser `translate-x-1` saat hover; tombol mengecil halus `active:scale-[0.97]` saat ditekan.
- **Secondary Action (Play / Preview)**: Lingkaran kaca terang (`w-9 h-9 sm:w-10 sm:h-10 rounded-full bg-white/80 hover:bg-white border border-[#E85D24]/25`) dengan ikon `Play` berwarna `#E85D24`, diikuti label teks `#B53014` (`hover:text-[#E85D24]`).

### 5.3 Modal & Form Pendataan

- **Backdrop**: `bg-[#3A1B0E]/40 backdrop-blur-sm` (menutup modal saat klik di luar area atau menekan tombol Escape).
- **Panel Modal**: `bg-[#FFFBF7] border border-[#E85D24]/20 rounded-[24px] p-6 sm:p-7 max-w-lg w-full`.
- **Input & Select**: `bg-white border border-[#E85D24]/25 rounded-xl px-3.5 py-2.5 text-[13px] focus:border-[#E85D24] focus:outline-none`.
- **Feedback Sukses**: Menggunakan warna Secondary Park Sage Teal (`bg-[#2B7A62]/8 border-[#2B7A62]/25` dengan ikon centang solid `#2B7A62`).

## 6. Motion & Interaksi

| Pola Motion | Kurva / Parameter | Tujuan Fungsional |
| --- | --- | --- |
| Staggered Entrance | `cubic-bezier(0.22, 1, 0.36, 1)`, 700-800ms, jeda 120ms | Memandu fokus mata berurutan: Navbar -> Headline -> CTA |
| Navbar Underline Sweep | `duration-300 ease-out`, `origin-left`, `scale-x-0 -> 100` | Menunjukkan arah interaksi menu secara tegas dan rapi |
| Weighted Pointer Parallax | `requestAnimationFrame` lerp 0.05 (latar +-7px, cahaya +-12px) | Memberi kedalaman ruang tanpa membuat pusing |
| Sunlit Ambient Glow & Motes | `sunBreathe` 8s ease-in-out + partikel `<canvas>` lambat | Menghidupkan suasana senja taman secara halus |
| Tactile Button Press | `hover:-translate-y-[1.5px]`, `active:scale-[0.97]` | Umpan balik klik yang responsif dan berbobot |

Aksesibilitas Motion: Untuk halaman produksi, tambahkan dukungan `@media (prefers-reduced-motion: reduce)` guna menonaktifkan paralaks pointer dan partikel latar bagi pengguna yang sensitif terhadap gerak.

## 7. Arah Ilustrasi & Ikonografi

- **Gaya Ilustrasi**: Editorial gouache / soft pastel illustration bergaya lukisan tangan hangat (bukan ilustrasi vektor flat generik atau 3D plastik).
- **Komposisi Aman Teks**: Pastikan minimal 40% sisi kiri kanvas berupa ruang langit/latar bersih bernuansa `#FFF4EA` agar tipografi tetap kontras tanpa perlu kotak latar tambahan.
- **Subjek Visual**: Aktivitas remaja Indonesia yang hangat dan kolaboratif (piknik di taman, berdiskusi, mencatat di buku) dalam cahaya cerah menuju senja.
- **Ikonografi**: Gunakan `lucide-react` secara konsisten dengan ketebalan garis `strokeWidth={1.65}` hingga `1.9` dan ukuran standar `w-3.5 h-3.5` (inline/tombol) atau `w-4 h-4` (navigasi/input).

## 8. Panduan Melanjutkan ke Halaman Berikutnya (FE Roadmap)

Saat memperluas dari landing page menjadi aplikasi penuh, terapkan pola berikut agar transisi halaman terasa menyatu:

- **Halaman Dashboard & Direktori Remaja**: Gunakan kanvas solid `#FFF4EA` dengan kartu konten `bg-[#FFFBF7] border border-[#E85D24]/15 rounded-2xl` (hindari drop shadow abu-abu pekat; gunakan bayangan hangat `rgba(74, 37, 22, 0.08)`).
- **Tabel & Filter Data**: Header kolom memakai `text-[11.5px] font-semibold uppercase tracking-wider text-[#633C2C]`, baris hover memakai `hover:bg-[#E85D24]/[0.04]`, dan badge status terverifikasi selalu memakai `#2B7A62`.
- **Grafik & Statistik Demografi**: Kunci urutan warna serial grafik pada triade Golden Ratio: Seri 1 `#E85D24` (Remaja Awal), Seri 2 `#2B7A62` (Remaja Tengah), Seri 3 `#7B4272` (Remaja Akhir).
- **Konsistensi Navigasi**: Pertahankan tinggi, padding, ukuran font (`13px`), dan animasi underline navbar yang sama di seluruh rute aplikasi.
