export type Hubungan =
  | "Kepala Keluarga"
  | "Istri"
  | "Anak"
  | "Ayah"
  | "Ibu"
  | "Kakek"
  | "Nenek"
  | "Keponakan"
  | "Cucu"
  | "Lainnya";

export type JenisKelamin = "Laki-laki" | "Perempuan";
export type StatusMenikah = "Belum Menikah" | "Menikah" | "Cerai";
export type Pendidikan =
  | "Belum Sekolah"
  | "Putus Sekolah"
  | "SD"
  | "SMP"
  | "SMA"
  | "S1"
  | "Diploma III"
  | "S2"
  | "S3";
export type Disabilitas =
  | "Tidak"
  | "Netra"
  | "Rungu"
  | "Wicara"
  | "Daksa"
  | "Intelektual"
  | "Psikososial"
  | "Ganda";
export type Pekerjaan =
  | "Belum Bekerja"
  | "Buruh Harian Lepas"
  | "Pedagang"
  | "Wiraswasta"
  | "Pegawai Swasta/Honorer"
  | "PNS/BUMN"
  | "TNI/Polri"
  | "Pensiunan"
  | "Pelaut"
  | "Mengurus Rumah Tangga";
export type MetodeKB =
  | "Tidak Menggunakan"
  | "Tradisional"
  | "Kondom"
  | "Pil"
  | "Suntik"
  | "Implan"
  | "IUD"
  | "MOW"
  | "MOP";

export interface Anggota {
  id: string;
  nama: string;
  nik: string;
  tanggalLahir: string;
  jenisKelamin: JenisKelamin;
  hubungan: Hubungan;
  statusMenikah: StatusMenikah;
  pendidikan: Pendidikan;
  disabilitas: Disabilitas;
  pekerjaan: Pekerjaan;
}

export interface Keluarga {
  kk: string;
  rt: string;
  rw: string;
  alamat: string;
  metodeKB: MetodeKB;
  hamil: boolean;
  updatedAt: string;
  anggota: Anggota[];
}

export type ReportSelection = number | "attention" | "review";

export interface ReportDef {
  id: number;
  path: string;
  title: string;
  shortTitle: string;
  group: "Utama" | "Keluarga" | "Individu" | "KB";
  unit: "KK" | "Individu";
  usesDate: boolean;
  criteria: string;
}

export interface IndividualRow extends Anggota {
  kk: string;
  rt: string;
  rw: string;
  kepalaKeluarga: string;
  age: number;
}

export function utcTodayISO(): string {
  return new Date().toISOString().slice(0, 10);
}

export const RW_LIST = [
  "01",
  "02",
  "03",
  "04",
  "05",
  "06",
  "07",
  "08",
  "09",
  "10",
  "11",
  "12",
] as const;

export const KB_METHODS_8: MetodeKB[] = [
  "Suntik",
  "Pil",
  "IUD",
  "Implan",
  "Kondom",
  "MOW",
  "MOP",
  "Tradisional",
];

export const ALL_KB_OPTIONS: MetodeKB[] = ["Tidak Menggunakan", ...KB_METHODS_8];

export const JENIS_KELAMIN_OPTIONS: JenisKelamin[] = ["Laki-laki", "Perempuan"];

export const HUBUNGAN_OPTIONS: Hubungan[] = [
  "Kepala Keluarga",
  "Istri",
  "Anak",
  "Ayah",
  "Ibu",
  "Kakek",
  "Nenek",
  "Keponakan",
  "Cucu",
  "Lainnya",
];

export const ANGGOTA_TAMBAHAN_HUBUNGAN: Hubungan[] = [
  "Anak",
  "Ayah",
  "Ibu",
  "Kakek",
  "Nenek",
  "Keponakan",
  "Cucu",
  "Lainnya",
];

export const STATUS_MENIKAH_OPTIONS: StatusMenikah[] = [
  "Belum Menikah",
  "Menikah",
  "Cerai",
];

export const PENDIDIKAN_OPTIONS: Pendidikan[] = [
  "Belum Sekolah",
  "Putus Sekolah",
  "SD",
  "SMP",
  "SMA",
  "S1",
  "Diploma III",
  "S2",
  "S3",
];

export const DISABILITAS_OPTIONS: Disabilitas[] = [
  "Tidak",
  "Netra",
  "Rungu",
  "Wicara",
  "Daksa",
  "Intelektual",
  "Psikososial",
  "Ganda",
];

export const PEKERJAAN_OPTIONS: Pekerjaan[] = [
  "Belum Bekerja",
  "Buruh Harian Lepas",
  "Pedagang",
  "Wiraswasta",
  "Pegawai Swasta/Honorer",
  "PNS/BUMN",
  "TNI/Polri",
  "Pensiunan",
  "Pelaut",
  "Mengurus Rumah Tangga",
];

export const REPORT_SLUGS = [
  "all-data",
  "pus",
  "ibu-hamil",
  "balita",
  "remaja",
  "lansia",
  "kelompok-balita",
  "kelompok-remaja",
  "kelompok-usia-subur",
  "kelompok-usia-lansia",
  "kelompok-kb",
  "keluarga-disabilitas",
  "keluarga-putus-sekolah",
] as const;

export function isPersonReportSlug(slug: string): boolean {
  return [
    "kelompok-balita",
    "kelompok-remaja",
    "kelompok-usia-subur",
    "kelompok-usia-lansia",
  ].includes(slug);
}

export interface CanonicalOption {
  value: string;
  label: string;
}

export const BACKEND_KB_METHODS_8: CanonicalOption[] = [
  { value: "KB tradisional", label: "KB Tradisional" },
  { value: "Kondom", label: "Kondom" },
  { value: "Pil", label: "Pil" },
  { value: "Suntik", label: "Suntik" },
  { value: "Implan", label: "Implan" },
  { value: "IUD", label: "IUD" },
  { value: "MOW", label: "MOW" },
  { value: "MOP", label: "MOP" },
];

export const BACKEND_KB_OPTIONS: CanonicalOption[] = [
  { value: "Tidak Menggunakan", label: "Tidak Menggunakan" },
  ...BACKEND_KB_METHODS_8,
];

export const BACKEND_DISABILITAS_OPTIONS: CanonicalOption[] = [
  { value: "Tidak", label: "Tidak" },
  { value: "Disabilitas Netra", label: "Disabilitas Netra" },
  { value: "Disabilitas Rungu", label: "Disabilitas Rungu" },
  { value: "Disabilitas Wicara", label: "Disabilitas Wicara" },
  { value: "Disabilitas Daksa", label: "Disabilitas Daksa" },
  { value: "Disabilitas Intelektual", label: "Disabilitas Intelektual" },
  { value: "Disabilitas Psikososial", label: "Disabilitas Psikososial" },
  { value: "Disabilitas Ganda", label: "Disabilitas Ganda" },
];

export const BACKEND_PEKERJAAN_OPTIONS: CanonicalOption[] = [
  { value: "Belum bekerja", label: "Belum bekerja" },
  { value: "Buruh harian lepas", label: "Buruh harian lepas" },
  { value: "Pedagang", label: "Pedagang" },
  { value: "Wiraswasta", label: "Wiraswasta" },
  { value: "Pegawai swasta/honorer", label: "Pegawai swasta/honorer" },
  { value: "PNS/BUMN", label: "PNS/BUMN" },
  { value: "TNI/Polri", label: "TNI/Polri" },
  { value: "Pensiunan", label: "Pensiunan" },
  { value: "Mengurus rumah tangga", label: "Mengurus rumah tangga" },
];

export function toBackendKb(raw: string): string {
  const normalized = raw.trim().toLowerCase();
  if (!normalized || normalized === "tidak" || normalized === "tidak menggunakan") {
    return "Tidak Menggunakan";
  }
  if (normalized === "tradisional" || normalized === "kb tradisional") {
    return "KB tradisional";
  }
  if (normalized === "lud" || normalized === "iud") return "IUD";
  if (normalized === "mow") return "MOW";
  if (normalized === "mop") return "MOP";
  const matched = BACKEND_KB_OPTIONS.find((opt) => opt.value.toLowerCase() === normalized);
  return matched ? matched.value : raw.trim();
}

export function toBackendDisabilitas(raw: string): string {
  const normalized = raw.trim().toLowerCase();
  if (!normalized || normalized === "tidak") return "Tidak";
  const matched = BACKEND_DISABILITAS_OPTIONS.find(
    (opt) =>
      opt.value.toLowerCase() === normalized ||
      opt.value.toLowerCase() === `disabilitas ${normalized}`,
  );
  return matched ? matched.value : raw.trim();
}

export function toBackendPekerjaan(raw: string): string {
  const normalized = raw.trim().toLowerCase();
  const matched = BACKEND_PEKERJAAN_OPTIONS.find((opt) => opt.value.toLowerCase() === normalized);
  return matched ? matched.value : raw.trim();
}

export const REPORTS: ReportDef[] = [
  {
    id: 0,
    path: "/page/0",
    title: "Semua Data",
    shortTitle: "Semua Data",
    group: "Utama",
    unit: "KK",
    usesDate: false,
    criteria: "Satu KK yang memiliki anggota. Rekap menghitung total jiwa, tabel mengelompokkan per KK.",
  },
  {
    id: 1,
    path: "/page/1",
    title: "Keluarga Pasangan Usia Subur (PUS)",
    shortTitle: "Keluarga PUS",
    group: "Keluarga",
    unit: "KK",
    usesDate: true,
    criteria: "Satu KK dengan anggota berstatus Istri berusia 15–49 tahun pada tanggal acuan.",
  },
  {
    id: 2,
    path: "/page/2",
    title: "Keluarga Ibu Hamil",
    shortTitle: "Ibu Hamil",
    group: "Keluarga",
    unit: "KK",
    usesDate: false,
    criteria: "Satu KK dengan status kehamilan aktif.",
  },
  {
    id: 3,
    path: "/page/3",
    title: "Keluarga Balita",
    shortTitle: "Keluarga Balita",
    group: "Keluarga",
    unit: "KK",
    usesDate: true,
    criteria: "Satu KK dengan minimal satu anggota berusia di bawah 5 tahun pada tanggal acuan.",
  },
  {
    id: 4,
    path: "/page/4",
    title: "Keluarga Remaja",
    shortTitle: "Keluarga Remaja",
    group: "Keluarga",
    unit: "KK",
    usesDate: true,
    criteria: "Satu KK dengan anggota berusia 10–24 tahun yang berstatus Belum Menikah.",
  },
  {
    id: 5,
    path: "/page/5",
    title: "Keluarga Lansia",
    shortTitle: "Keluarga Lansia",
    group: "Keluarga",
    unit: "KK",
    usesDate: true,
    criteria: "Satu KK dengan minimal satu anggota berusia 60 tahun atau lebih pada tanggal acuan.",
  },
  {
    id: 6,
    path: "/page/6",
    title: "Kelompok Balita",
    shortTitle: "Kelompok Balita",
    group: "Individu",
    unit: "Individu",
    usesDate: true,
    criteria: "Satu individu berusia di bawah 5 tahun pada tanggal acuan.",
  },
  {
    id: 7,
    path: "/page/7",
    title: "Kelompok Remaja",
    shortTitle: "Kelompok Remaja",
    group: "Individu",
    unit: "Individu",
    usesDate: true,
    criteria: "Satu individu berusia 10–24 tahun yang berstatus Belum Menikah pada tanggal acuan.",
  },
  {
    id: 8,
    path: "/page/8",
    title: "Kelompok Wanita Usia Subur",
    shortTitle: "Wanita Usia Subur",
    group: "Individu",
    unit: "Individu",
    usesDate: true,
    criteria: "Satu perempuan berusia 15–49 tahun pada tanggal acuan tanpa syarat status menikah.",
  },
  {
    id: 9,
    path: "/page/9",
    title: "Kelompok Lansia",
    shortTitle: "Kelompok Lansia",
    group: "Individu",
    unit: "Individu",
    usesDate: true,
    criteria: "Satu individu berusia 60 tahun atau lebih pada tanggal acuan.",
  },
  {
    id: 10,
    path: "/page/10",
    title: "Kelompok KB",
    shortTitle: "Kelompok KB",
    group: "KB",
    unit: "KK",
    usesDate: false,
    criteria: "Seluruh KK dalam wilayah akses; rekap merinci 8 metode KB dan keluarga Tanpa KB secara terpisah.",
  },
  {
    id: 11,
    path: "/page/11",
    title: "Keluarga Disabilitas",
    shortTitle: "Disabilitas",
    group: "Keluarga",
    unit: "KK",
    usesDate: false,
    criteria: 'Satu KK dengan minimal satu anggota penyandang disabilitas (selain "Tidak").',
  },
  {
    id: 12,
    path: "/page/12",
    title: "Keluarga Putus Sekolah",
    shortTitle: "Putus Sekolah",
    group: "Keluarga",
    unit: "KK",
    usesDate: false,
    criteria: 'Satu KK dengan minimal satu anggota berpendidikan "Putus Sekolah".',
  },
];

