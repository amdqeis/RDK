import { useId, useMemo, useRef, useState } from "react";
import type { ChangeEvent, FormEvent } from "react";
import {
  AlertCircle,
  ArrowRight,
  FileSpreadsheet,
  Plus,
  RotateCcw,
  Trash2,
  Upload,
  UserPlus,
  Users,
} from "lucide-react";
import { WarmSelect } from "./WarmSelect";
import type { WarmSelectOption } from "./WarmSelect";
import { useToast } from "./ToastProvider";
import {
  ALL_KB_OPTIONS,
  ANGGOTA_TAMBAHAN_HUBUNGAN,
  DISABILITAS_OPTIONS,
  JENIS_KELAMIN_OPTIONS,
  PEKERJAAN_OPTIONS,
  PENDIDIKAN_OPTIONS,
  RW_LIST,
  STATUS_MENIKAH_OPTIONS,
} from "../data/rdkTypes";
import type {
  Anggota,
  Disabilitas,
  Hubungan,
  JenisKelamin,
  Keluarga,
  MetodeKB,
  Pekerjaan,
  Pendidikan,
  StatusMenikah,
} from "../data/rdkTypes";
import { api } from "../data/api";
import type { ApiError, ImportPreviewResponse } from "../data/api";

type InputTab = "manual" | "excel";

interface PersonDraft {
  uid: string;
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

const RW_OPTIONS: WarmSelectOption[] = RW_LIST.map((rw) => ({ value: rw, label: `RW ${rw}` }));
const KB_OPTIONS: WarmSelectOption[] = ALL_KB_OPTIONS.map((kb) => ({ value: kb, label: kb }));
const GENDER_OPTIONS: WarmSelectOption[] = JENIS_KELAMIN_OPTIONS.map((g) => ({ value: g, label: g }));
const STATUS_MENIKAH_SELECT: WarmSelectOption[] = STATUS_MENIKAH_OPTIONS.map((s) => ({
  value: s,
  label: s,
}));
const PENDIDIKAN_SELECT: WarmSelectOption[] = PENDIDIKAN_OPTIONS.map((p) => ({
  value: p,
  label: p,
}));
const DISABILITAS_SELECT: WarmSelectOption[] = DISABILITAS_OPTIONS.map((d) => ({
  value: d,
  label: d,
}));
const PEKERJAAN_SELECT: WarmSelectOption[] = PEKERJAAN_OPTIONS.map((p) => ({
  value: p,
  label: p,
}));
const TAMBAHAN_HUBUNGAN_SELECT: WarmSelectOption[] = ANGGOTA_TAMBAHAN_HUBUNGAN.map((h) => ({
  value: h,
  label: h,
}));

function makeEmptyKepala(): PersonDraft {
  return {
    uid: "kepala",
    nama: "",
    nik: "",
    tanggalLahir: "",
    jenisKelamin: "Laki-laki",
    hubungan: "Kepala Keluarga",
    statusMenikah: "Menikah",
    pendidikan: "SMA",
    disabilitas: "Tidak",
    pekerjaan: "Wiraswasta",
  };
}

function makeEmptyIstri(): PersonDraft {
  return {
    uid: "istri",
    nama: "",
    nik: "",
    tanggalLahir: "",
    jenisKelamin: "Perempuan",
    hubungan: "Istri",
    statusMenikah: "Menikah",
    pendidikan: "SMA",
    disabilitas: "Tidak",
    pekerjaan: "Mengurus Rumah Tangga",
  };
}

function makeEmptyTambahan(seq: number): PersonDraft {
  return {
    uid: `extra-${Date.now()}-${seq}`,
    nama: "",
    nik: "",
    tanggalLahir: "",
    jenisKelamin: "Laki-laki",
    hubungan: "Anak",
    statusMenikah: "Belum Menikah",
    pendidikan: "SD",
    disabilitas: "Tidak",
    pekerjaan: "Belum Bekerja",
  };
}

export interface DashboardInputViewProps {
  lockedRw: string | null;
  existingFamilies: Keluarga[];
  onCreateFamily: (family: Keluarga) => Promise<void> | void;
  onImportCommitted?: () => void;
  onUnauthorized?: () => void;
}

export function DashboardInputView({
  lockedRw,
  existingFamilies,
  onCreateFamily,
  onImportCommitted,
  onUnauthorized,
}: DashboardInputViewProps) {
  const showToast = useToast();
  const formIdPrefix = useId();
  const [activeTab, setActiveTab] = useState<InputTab>(() =>
    new URLSearchParams(window.location.search).get("tab") === "excel" ? "excel" : "manual",
  );
  const [savingFamily, setSavingFamily] = useState(false);
  const savingFamilyRef = useRef(false);

  // Family header fields
  const [kk, setKk] = useState("");
  const [rw, setRw] = useState(lockedRw ?? "01");
  const [rt, setRt] = useState("01");
  const [alamat, setAlamat] = useState("");
  const [metodeKB, setMetodeKB] = useState<MetodeKB>("Suntik");
  const [hamil, setHamil] = useState(false);

  // Person sections
  const [kepala, setKepala] = useState<PersonDraft>(() => makeEmptyKepala());
  const [includeIstri, setIncludeIstri] = useState(false);
  const [istri, setIstri] = useState<PersonDraft>(() => makeEmptyIstri());
  const [extras, setExtras] = useState<PersonDraft[]>([]);

  // Inline validation state
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [formBannerError, setFormBannerError] = useState<string | null>(null);

  // Server import selection and preview
  const [selectedFileName, setSelectedFileName] = useState<string | null>(null);
  const [selectedTemplate, setSelectedTemplate] = useState<string>(
    lockedRw ? `Form_Data_Keluarga_RW${lockedRw}.xlsx` : "Form_Data_Keluarga_admin.xlsx",
  );
  const [excelError, setExcelError] = useState<string | null>(null);
  const [excelSuccess, setExcelSuccess] = useState<string | null>(null);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [preview, setPreview] = useState<(ImportPreviewResponse & { file: File }) | null>(null);
  const [importBusy, setImportBusy] = useState(false);
  const [templateBusy, setTemplateBusy] = useState(false);
  const selectedFileRef = useRef<File | null>(null);
  const importRequestRef = useRef(0);
  const importBusyRef = useRef(false);
  const templateBusyRef = useRef(false);

  const existingKKSet = useMemo(
    () => new Set(existingFamilies.map((f) => f.kk)),
    [existingFamilies],
  );
  const existingNikSet = useMemo(() => {
    const s = new Set<string>();
    for (const f of existingFamilies) {
      for (const a of f.anggota) s.add(a.nik);
    }
    return s;
  }, [existingFamilies]);

  const clearErrorKey = (key: string) => {
    setFieldErrors((prev) => {
      if (!(key in prev)) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
    if (formBannerError) setFormBannerError(null);
  };

  const validateSingleField = (key: string, value: string) => {
    if (key === "kk") {
      if (!/^\d{16}$/.test(value)) {
        setFieldErrors((p) => ({ ...p, kk: "Nomor KK harus terdiri dari tepat 16 digit angka." }));
      } else if (existingKKSet.has(value)) {
        setFieldErrors((p) => ({ ...p, kk: "Nomor KK ini sudah terdaftar di daftar keluarga." }));
      } else {
        clearErrorKey("kk");
      }
      return;
    }
    if (key.endsWith(".nik")) {
      if (!/^\d{16}$/.test(value)) {
        setFieldErrors((p) => ({ ...p, [key]: "NIK harus tepat 16 digit angka." }));
      } else if (existingNikSet.has(value)) {
        setFieldErrors((p) => ({ ...p, [key]: "NIK ini sudah terdaftar pada anggota lain." }));
      } else {
        clearErrorKey(key);
      }
      return;
    }
    if (key.endsWith(".nama")) {
      if (!value.trim()) {
        setFieldErrors((p) => ({ ...p, [key]: "Nama lengkap wajib diisi." }));
      } else {
        clearErrorKey(key);
      }
    }
  };

  const resetManualForm = () => {
    setKk("");
    setRw(lockedRw ?? "01");
    setRt("01");
    setAlamat("");
    setMetodeKB("Suntik");
    setHamil(false);
    setKepala(makeEmptyKepala());
    setIncludeIstri(false);
    setIstri(makeEmptyIstri());
    setExtras([]);
    setFieldErrors({});
    setFormBannerError(null);
  };

  const handleManualSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (savingFamilyRef.current) return;
    const errs: Record<string, string> = {};
    const formNiks = new Set<string>();

    if (!/^\d{16}$/.test(kk)) {
      errs.kk = "Nomor KK harus terdiri dari tepat 16 digit angka.";
    } else if (existingKKSet.has(kk)) {
      errs.kk = "Nomor KK ini sudah terdaftar di daftar keluarga.";
    }

    const effectiveRw = lockedRw ?? rw;
    if (!effectiveRw) {
      errs.rw = "RW wajib dipilih.";
    }
    if (!/^\d{1,5}$/.test(rt.trim())) {
      errs.rt = "RT wajib diisi dengan 1 sampai 5 digit angka.";
    }

    const checkPerson = (prefix: string, p: PersonDraft) => {
      if (!p.nama.trim()) errs[`${prefix}.nama`] = "Nama lengkap wajib diisi.";
      if (!/^\d{16}$/.test(p.nik)) {
        errs[`${prefix}.nik`] = "NIK harus tepat 16 digit angka.";
      } else if (existingNikSet.has(p.nik)) {
        errs[`${prefix}.nik`] = "NIK ini sudah terdaftar pada anggota lain.";
      } else if (formNiks.has(p.nik)) {
        errs[`${prefix}.nik`] = "NIK duplikat di dalam formulir ini.";
      } else {
        formNiks.add(p.nik);
      }
      if (!p.tanggalLahir) {
        errs[`${prefix}.dob`] = "Tanggal lahir wajib diisi.";
      }
    };

    checkPerson("kepala", kepala);
    if (includeIstri) checkPerson("istri", istri);
    extras.forEach((ex, idx) => checkPerson(`extra-${idx}`, ex));

    if (Object.keys(errs).length > 0) {
      setFieldErrors(errs);
      setFormBannerError(
        `Terdapat ${Object.keys(errs).length} isian yang perlu dilengkapi atau diperbaiki sebelum menyimpan.`,
      );
      return;
    }

    const baseId = `pending-${Date.now()}`;
    const members: Anggota[] = [
      {
        id: `${baseId}-0`,
        nama: kepala.nama.trim(),
        nik: kepala.nik,
        tanggalLahir: kepala.tanggalLahir,
        jenisKelamin: kepala.jenisKelamin,
        hubungan: "Kepala Keluarga",
        statusMenikah: kepala.statusMenikah,
        pendidikan: kepala.pendidikan,
        disabilitas: kepala.disabilitas,
        pekerjaan: kepala.pekerjaan,
      },
    ];

    if (includeIstri) {
      members.push({
        id: `${baseId}-1`,
        nama: istri.nama.trim(),
        nik: istri.nik,
        tanggalLahir: istri.tanggalLahir,
        jenisKelamin: "Perempuan",
        hubungan: "Istri",
        statusMenikah: istri.statusMenikah,
        pendidikan: istri.pendidikan,
        disabilitas: istri.disabilitas,
        pekerjaan: istri.pekerjaan,
      });
    }

    extras.forEach((ex, idx) => {
      members.push({
        id: `${baseId}-e${idx}`,
        nama: ex.nama.trim(),
        nik: ex.nik,
        tanggalLahir: ex.tanggalLahir,
        jenisKelamin: ex.jenisKelamin,
        hubungan: ex.hubungan,
        statusMenikah: ex.statusMenikah,
        pendidikan: ex.pendidikan,
        disabilitas: ex.disabilitas,
        pekerjaan: ex.pekerjaan,
      });
    });

    const newFamily: Keluarga = {
      kk,
      rt: rt.trim(),
      rw: effectiveRw,
      alamat: alamat.trim(),
      metodeKB,
      hamil,
      updatedAt: new Date().toISOString().slice(0, 10),
      anggota: members,
    };

    savingFamilyRef.current = true;
    setSavingFamily(true);
    try {
      await onCreateFamily(newFamily);
      resetManualForm();
    } catch (error) {
      setFormBannerError(error instanceof Error ? error.message : "Gagal menyimpan data keluarga.");
    } finally {
      savingFamilyRef.current = false;
      setSavingFamily(false);
    }
  };

  const handleExcelFileChange = (e: ChangeEvent<HTMLInputElement>) => {
    if (importBusyRef.current) return;
    setExcelError(null);
    setExcelSuccess(null);
    setPreview(null);
    importRequestRef.current += 1;
    const file = e.target.files?.[0];
    if (!file) {
      selectedFileRef.current = null;
      setSelectedFile(null);
      setSelectedFileName(null);
      return;
    }
    if (!/\.xlsx$/i.test(file.name)) {
      setExcelError("Format berkas harus .xlsx sesuai templat RDK.");
      setSelectedFileName(null);
      setSelectedFile(null);
      selectedFileRef.current = null;
      return;
    }
    if (file.size > 16 * 1024 * 1024) {
      setExcelError("Ukuran berkas melebihi batas maksimum 16 MB.");
      setSelectedFileName(null);
      setSelectedFile(null);
      selectedFileRef.current = null;
      return;
    }
    setSelectedFileName(file.name);
    setSelectedFile(file);
    selectedFileRef.current = file;
  };

  const templateFilename = lockedRw
    ? `Form_Data_Keluarga_RW${lockedRw}.xlsx`
    : selectedTemplate;

  const downloadTemplate = async () => {
    if (templateBusyRef.current) return;
    templateBusyRef.current = true;
    setTemplateBusy(true);
    setExcelError(null);
    try {
      const file = await api.download(`/templates/${templateFilename}`);
      const url = URL.createObjectURL(file.blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = file.filename;
      link.click();
      URL.revokeObjectURL(url);
    } catch (error) {
      if ((error as ApiError).status === 401) onUnauthorized?.();
      setExcelError(error instanceof Error ? error.message : "Templat gagal diunduh.");
    } finally {
      templateBusyRef.current = false;
      setTemplateBusy(false);
    }
  };

  const uploadExcel = async (dryRun: boolean) => {
    if (importBusyRef.current || !selectedFile) return;
    if (!dryRun && (!preview || preview.file !== selectedFile || selectedFileRef.current !== selectedFile)) {
      setPreview(null);
      setExcelError("Berkas yang akan disimpan berbeda dari berkas yang dipratinjau. Jalankan pratinjau lagi.");
      return;
    }
    importBusyRef.current = true;
    const requestId = ++importRequestRef.current;
    setExcelError(null);
    setExcelSuccess(null);
    setImportBusy(true);
    const file = dryRun ? selectedFile : preview!.file;
    const form = new FormData();
    form.append("file", file);
    try {
      const result = await api.request<ImportPreviewResponse>(`/import/excel?dry_run=${dryRun}`, {
        method: "POST",
        body: form,
      });
      if (requestId !== importRequestRef.current || selectedFileRef.current !== file) return;
      if (dryRun) {
        setPreview({ ...result, file });
      } else if (result.committed) {
        const msg = `Impor berhasil: KK ${result.family.kk} (${result.member_count} jiwa tersimpan).`;
        setExcelSuccess(msg);
        showToast({ kind: "success", title: `KK ${result.family.kk} berhasil diimpor`, description: `${result.member_count} anggota tersimpan` });
        setSelectedFile(null);
        setSelectedFileName(null);
        selectedFileRef.current = null;
        setPreview(null);
        onImportCommitted?.();
      } else {
        setExcelError("Server tidak mengonfirmasi penyimpanan impor.");
      }
    } catch (error) {
      const apiError = error as ApiError;
      if (apiError.status === 401) onUnauthorized?.();
      setExcelError(apiError.message || "Impor gagal.");
    } finally {
      if (requestId === importRequestRef.current) {
        importBusyRef.current = false;
        setImportBusy(false);
      }
    }
  };

  return (
    <section aria-label="Formulir Input Data Keluarga" className="space-y-4">
      {/* Metode input */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] px-4 py-3.5 sm:px-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)]">
        <div
          role="tablist"
          aria-label="Metode input data keluarga"
          className="inline-flex w-fit items-center rounded-full border border-[#E85D24]/20 bg-[#FFF4EA] p-1"
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "manual"}
            onClick={() => setActiveTab("manual")}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full px-3.5 text-xs transition-all cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
              activeTab === "manual"
                ? "bg-[#E85D24] font-semibold text-white shadow-[0_2px_8px_rgba(232,93,36,0.22)]"
                : "font-medium text-[#633C2C] hover:text-[#4A2516]"
            }`}
          >
            <UserPlus className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Input Manual (1 KK)</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "excel"}
            onClick={() => setActiveTab("excel")}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full px-3.5 text-xs transition-all cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
              activeTab === "excel"
                ? "bg-[#E85D24] font-semibold text-white shadow-[0_2px_8px_rgba(232,93,36,0.22)]"
                : "font-medium text-[#633C2C] hover:text-[#4A2516]"
            }`}
          >
            <FileSpreadsheet className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Impor Excel</span>
          </button>
        </div>

      </div>

      {activeTab === "manual" ? (
        <div className="space-y-4">
          {formBannerError && (
            <div
              role="alert"
              className="rounded-2xl border border-[#B53014]/30 bg-[#B53014]/[0.07] px-4 py-3 flex items-center gap-2.5 text-xs font-medium text-[#B53014]"
            >
              <AlertCircle className="h-4 w-4 shrink-0" aria-hidden="true" />
              <span>{formBannerError}</span>
            </div>
          )}

          <form onSubmit={handleManualSubmit} noValidate className="space-y-4">
            {/* 1. INFORMASI KELUARGA */}
            <div className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)]">
              <div className="mb-3.5 flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-[#4A2516]">1. Informasi Keluarga</h2>
                  <p className="text-[11.5px] text-[#633C2C]">
                    Nomor KK 16 digit, wilayah RT/RW, metode KB, dan status kehamilan.
                  </p>
                </div>
                {lockedRw && (
                  <span className="rounded-full bg-[#E85D24]/10 px-2.5 py-1 text-[11px] font-semibold text-[#B53014]">
                    RW terkunci otomatis: RW {lockedRw}
                  </span>
                )}
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <div className="sm:col-span-2">
                  <label
                    htmlFor={`${formIdPrefix}-kk`}
                    className="block text-[11.5px] font-medium text-[#633C2C]"
                  >
                    Nomor KK (16 digit angka)
                  </label>
                  <input
                    id={`${formIdPrefix}-kk`}
                    type="text"
                    inputMode="numeric"
                    maxLength={16}
                    value={kk}
                    onChange={(e) => {
                      const clean = e.target.value.replace(/\D/g, "");
                      setKk(clean);
                      clearErrorKey("kk");
                    }}
                    onBlur={() => validateSingleField("kk", kk)}
                    aria-invalid={Boolean(fieldErrors.kk)}
                    aria-describedby={fieldErrors.kk ? `${formIdPrefix}-kk-err` : undefined}
                    placeholder="Contoh: 3273230512260001"
                    className={`mt-1 w-full rounded-xl border bg-white px-3 py-2 text-xs mono text-[#4A2516] placeholder:text-[#633C2C]/60 focus:outline-none ${
                      fieldErrors.kk
                        ? "border-[#B53014] focus:border-[#B53014]"
                        : "border-[#E85D24]/25 focus:border-[#E85D24]"
                    }`}
                  />
                  {fieldErrors.kk && (
                    <p id={`${formIdPrefix}-kk-err`} className="mt-1 text-[11px] text-[#B53014]">
                      {fieldErrors.kk}
                    </p>
                  )}
                </div>

                <div>
                  <label
                    htmlFor={`${formIdPrefix}-rw`}
                    className="block text-[11.5px] font-medium text-[#633C2C]"
                  >
                    RW
                  </label>
                  {lockedRw ? (
                    <div
                      id={`${formIdPrefix}-rw`}
                      className="mt-1 rounded-xl border border-[#E85D24]/15 bg-[#FFF4EA] px-3 py-2 text-xs mono font-medium text-[#633C2C]"
                    >
                      RW {lockedRw}
                    </div>
                  ) : (
                    <div className="mt-1">
                      <WarmSelect
                        id={`${formIdPrefix}-rw`}
                        ariaLabel="Pilih RW"
                        value={rw}
                        options={RW_OPTIONS}
                        fullWidth
                        menuMinWidth={140}
                        onChange={(val) => {
                          setRw(val);
                          clearErrorKey("rw");
                        }}
                      />
                    </div>
                  )}
                </div>

                <div>
                  <label
                    htmlFor={`${formIdPrefix}-rt`}
                    className="block text-[11.5px] font-medium text-[#633C2C]"
                  >
                    RT (wajib, 1–5 digit)
                  </label>
                  <input
                    id={`${formIdPrefix}-rt`}
                    type="text"
                    inputMode="numeric"
                    maxLength={5}
                    required
                    value={rt}
                    onChange={(e) => { setRt(e.target.value.replace(/\D/g, "").slice(0, 5)); clearErrorKey("rt"); }}
                    placeholder="01"
                    className="mt-1 w-full rounded-xl border border-[#E85D24]/25 bg-white px-3 py-2 text-xs mono text-[#4A2516] focus:border-[#E85D24] focus:outline-none"
                  />
                  {fieldErrors.rt && <p className="mt-1 text-[11px] text-red-700">{fieldErrors.rt}</p>}
                </div>

                <div className="sm:col-span-2">
                  <label
                    htmlFor={`${formIdPrefix}-alamat`}
                    className="block text-[11.5px] font-medium text-[#633C2C]"
                  >
                    Alamat Lengkap (opsional)
                  </label>
                  <textarea
                    id={`${formIdPrefix}-alamat`}
                    rows={2}
                    maxLength={200}
                    value={alamat}
                    onChange={(e) => setAlamat(e.target.value)}
                    placeholder="Jl. Cipamokolan Raya No. ..."
                    className="mt-1 w-full rounded-xl border border-[#E85D24]/25 bg-white px-3 py-2 text-xs text-[#4A2516] placeholder:text-[#633C2C]/60 focus:border-[#E85D24] focus:outline-none"
                  />
                </div>

                <div>
                  <label
                    htmlFor={`${formIdPrefix}-kb`}
                    className="block text-[11.5px] font-medium text-[#633C2C]"
                  >
                    Metode KB
                  </label>
                  <div className="mt-1">
                    <WarmSelect
                      id={`${formIdPrefix}-kb`}
                      ariaLabel="Metode KB"
                      value={metodeKB}
                      options={KB_OPTIONS}
                      fullWidth
                      menuMinWidth={180}
                      onChange={(val) => setMetodeKB(val as MetodeKB)}
                    />
                  </div>
                </div>

                <div className="flex items-end pb-1.5">
                  <label className="inline-flex items-center gap-2 text-xs font-medium text-[#4A2516] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={hamil}
                      onChange={(e) => setHamil(e.target.checked)}
                      className="h-4 w-4 rounded accent-[#E85D24]"
                    />
                    <span>Ada Ibu Hamil Aktif</span>
                  </label>
                </div>
              </div>
            </div>

            {/* 2. KEPALA KELUARGA */}
            <PersonFieldsCard
              title="2. Kepala Keluarga"
              subtitle="Wajib diisi sebagai penanggung jawab utama pada Kartu Keluarga."
              prefix="kepala"
              idBase={`${formIdPrefix}-kepala`}
              person={kepala}
              lockHubungan="Kepala Keluarga"
              fieldErrors={fieldErrors}
              onChange={(next) => {
                setKepala(next);
                clearErrorKey("kepala.nama");
                clearErrorKey("kepala.nik");
                clearErrorKey("kepala.dob");
              }}
              onBlurField={validateSingleField}
            />

            {/* 3. DATA ISTRI (OPSIONAL, PROGRESSIVE DISCLOSURE) */}
            <div className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)]">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-[#4A2516]">
                    3. Data Istri (Opsional)
                  </h2>
                  <p className="text-[11.5px] text-[#633C2C]">
                    Aktifkan jika kepala keluarga memiliki istri tercatat dalam KK yang sama.
                  </p>
                </div>
                <button
                  type="button"
                  aria-expanded={includeIstri}
                  onClick={() =>
                    setIncludeIstri((prev) => {
                      if (prev) {
                        clearErrorKey("istri.nama");
                        clearErrorKey("istri.nik");
                        clearErrorKey("istri.dob");
                      }
                      return !prev;
                    })
                  }
                  className={`inline-flex h-8 items-center gap-1.5 rounded-full border px-3.5 text-xs font-medium transition-colors cursor-pointer ${
                    includeIstri
                      ? "border-[#B53014]/30 bg-[#B53014]/10 text-[#B53014]"
                      : "border-[#E85D24]/25 bg-white text-[#4A2516] hover:bg-[#FFF4EA]"
                  }`}
                >
                  {includeIstri ? (
                    <>
                      <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>Hapus Bagian Istri</span>
                    </>
                  ) : (
                    <>
                      <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>Tambahkan Data Istri</span>
                    </>
                  )}
                </button>
              </div>

              {includeIstri && (
                <div className="mt-4 border-t border-[#E85D24]/12 pt-4">
                  <PersonFieldsGrid
                    prefix="istri"
                    idBase={`${formIdPrefix}-istri`}
                    person={istri}
                    lockHubungan="Istri"
                    lockGender="Perempuan"
                    fieldErrors={fieldErrors}
                    onChange={(next) => {
                      setIstri(next);
                      clearErrorKey("istri.nama");
                      clearErrorKey("istri.nik");
                      clearErrorKey("istri.dob");
                    }}
                    onBlurField={validateSingleField}
                  />
                </div>
              )}
            </div>

            {/* 4. ANGGOTA TAMBAHAN (0..10) */}
            <div className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)] space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-semibold text-[#4A2516]">
                    4. Anggota Keluarga Tambahan ({extras.length} / 10)
                  </h2>
                  <p className="text-[11.5px] text-[#633C2C]">
                    Tambahkan anak, orang tua, cucu, atau anggota lain hingga 10 orang per KK.
                  </p>
                </div>
                <button
                  type="button"
                  disabled={extras.length >= 10}
                  onClick={() => setExtras((prev) => [...prev, makeEmptyTambahan(prev.length + 1)])}
                  className="inline-flex h-8 items-center gap-1.5 rounded-full border border-[#2B7A62]/30 bg-white px-3.5 text-xs font-semibold text-[#2B7A62] transition hover:bg-[#2B7A62]/10 disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
                >
                  <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>Tambah Anggota</span>
                </button>
              </div>

              {extras.length === 0 ? (
                <p className="rounded-xl border border-dashed border-[#E85D24]/25 bg-[#FFF4EA]/50 px-4 py-3 text-xs text-[#633C2C]">
                  Belum ada anggota tambahan. Anda dapat menyimpan KK hanya dengan Kepala Keluarga
                  atau klik tombol Tambah Anggota di atas.
                </p>
              ) : (
                <div className="space-y-3">
                  {extras.map((ex, idx) => (
                    <div
                      key={ex.uid}
                      className="rounded-xl border border-[#E85D24]/15 bg-white p-4 space-y-3"
                    >
                      <div className="flex items-center justify-between">
                        <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-[#4A2516]">
                          <Users className="h-3.5 w-3.5 text-[#E85D24]" aria-hidden="true" />
                          <span>Anggota Tambahan {idx + 1}</span>
                        </span>
                        <button
                          type="button"
                          onClick={() =>
                            setExtras((prev) => prev.filter((item) => item.uid !== ex.uid))
                          }
                          aria-label={`Hapus blok Anggota Tambahan ${idx + 1}`}
                          className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium text-[#B53014] hover:bg-[#B53014]/10 cursor-pointer"
                        >
                          <Trash2 className="h-3 w-3" aria-hidden="true" />
                          <span>Hapus</span>
                        </button>
                      </div>

                      <PersonFieldsGrid
                        prefix={`extra-${idx}`}
                        idBase={`${formIdPrefix}-extra-${idx}`}
                        person={ex}
                        fieldErrors={fieldErrors}
                        onChange={(next) => {
                          setExtras((prev) =>
                            prev.map((item) => (item.uid === ex.uid ? next : item)),
                          );
                          clearErrorKey(`extra-${idx}.nama`);
                          clearErrorKey(`extra-${idx}.nik`);
                          clearErrorKey(`extra-${idx}.dob`);
                        }}
                        onBlurField={validateSingleField}
                      />
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* SUBMIT BAR */}
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] px-4 py-3.5 sm:px-5">
              <div className="text-xs text-[#633C2C] tnum">
                Total akan disimpan:{" "}
                <strong className="font-semibold text-[#4A2516]">
                  1 KK · {1 + (includeIstri ? 1 : 0) + extras.length} jiwa
                </strong>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={resetManualForm}
                  className="inline-flex h-10 items-center gap-1.5 rounded-full border border-[#E85D24]/25 bg-white px-4 text-xs font-medium text-[#633C2C] transition hover:bg-[#FFF4EA] cursor-pointer"
                >
                  <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>Kosongkan Form</span>
                </button>
                  <button
                  type="submit"
                    disabled={savingFamily}
                  className="inline-flex h-10 items-center gap-1.5 rounded-full bg-[#E85D24] px-5 text-xs font-semibold text-white shadow-[0_10px_24px_rgba(232,93,36,0.26)] transition hover:bg-[#D24B16] active:scale-[0.97] cursor-pointer"
                >
                  <span>{savingFamily ? "Menyimpan…" : "Simpan Data Keluarga"}</span>
                  <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            </div>
          </form>
        </div>
      ) : (
        /* EXCEL IMPORT (I02 / I03) */
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
          <div className="lg:col-span-5 rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)] space-y-3">
            <div className="flex items-center gap-2">
              <FileSpreadsheet className="h-4 w-4 text-[#2B7A62]" aria-hidden="true" />
              <h2 className="text-sm font-semibold text-[#4A2516]">
                Struktur Templat Excel RDK (1 KK / Berkas)
              </h2>
            </div>
            <p className="text-xs leading-relaxed text-[#633C2C]">
              Pembaca berkas RDK memproses kolom <strong className="text-[#4A2516]">D</strong> pada
              lembar pertama untuk satu KK beserta anggotanya:
            </p>
            <ul className="space-y-1.5 text-xs text-[#4A2516]">
              <li className="rounded-xl bg-white border border-[#E85D24]/12 px-3 py-2 flex items-center justify-between gap-2">
                <span className="mono font-semibold text-[#B53014]">D2–D7</span>
                <span className="text-[#633C2C] text-right">RW, RT, Alamat, No. KK, KB, Hamil</span>
              </li>
              <li className="rounded-xl bg-white border border-[#E85D24]/12 px-3 py-2 flex items-center justify-between gap-2">
                <span className="mono font-semibold text-[#B53014]">D8–D15</span>
                <span className="text-[#633C2C] text-right">Biodata Kepala Keluarga</span>
              </li>
              <li className="rounded-xl bg-white border border-[#E85D24]/12 px-3 py-2 flex items-center justify-between gap-2">
                <span className="mono font-semibold text-[#B53014]">D16–D23</span>
                <span className="text-[#633C2C] text-right">Biodata Istri (opsional)</span>
              </li>
              <li className="rounded-xl bg-white border border-[#E85D24]/12 px-3 py-2 flex items-center justify-between gap-2">
                <span className="mono font-semibold text-[#B53014]">D24–D113</span>
                <span className="text-[#633C2C] text-right">Hingga 10 Anggota Tambahan</span>
              </li>
            </ul>
            <div className="rounded-xl border border-[#E85D24]/15 bg-[#FFF4EA] px-3.5 py-3 text-[11.5px] text-[#633C2C] space-y-2">
              {!lockedRw && (
                <label className="block text-[11px] font-medium text-[#4A2516]">
                  Pilih templat unduhan
                  <select
                    value={selectedTemplate}
                    onChange={(event) => setSelectedTemplate(event.target.value)}
                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                  >
                    <option value="Form_Data_Keluarga_admin.xlsx">
                      Form_Data_Keluarga_admin.xlsx (Semua RW)
                    </option>
                    {RW_LIST.map((rwValue) => (
                      <option
                        key={rwValue}
                        value={`Form_Data_Keluarga_RW${rwValue}.xlsx`}
                      >
                        Form_Data_Keluarga_RW{rwValue}.xlsx
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="mono font-semibold text-[#4A2516]">{templateFilename}</span>
                <button
                  type="button"
                  disabled={templateBusy}
                  onClick={() => void downloadTemplate()}
                  className="rounded-full border border-[#E85D24]/30 bg-white px-3 py-1 text-xs font-medium text-[#B53014] hover:bg-[#FFFBF7] disabled:opacity-50 cursor-pointer"
                >
                  {templateBusy ? "Mengunduh..." : "Unduh templat"}
                </button>
              </div>
            </div>
          </div>

          <div className="lg:col-span-7 rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)] space-y-4">
            <div>
              <h2 className="text-sm font-semibold text-[#4A2516]">
                Impor Berkas Excel
              </h2>
              <p className="mt-0.5 text-xs text-[#633C2C]">
                Pilih berkas .xlsx sesuai templat RDK (maks. 16 MB).
              </p>
            </div>

            {excelError && (
              <div
                role="alert"
                className="rounded-xl border border-[#B53014]/30 bg-[#B53014]/[0.07] px-3.5 py-2.5 text-xs font-medium text-[#B53014]"
              >
                {excelError}
              </div>
            )}

            {excelSuccess && (
              <div
                role="status"
                className="rounded-xl border border-[#2B7A62]/30 bg-[#2B7A62]/[0.08] px-3.5 py-2.5 text-xs font-medium text-[#2B7A62]"
              >
                {excelSuccess}
              </div>
            )}

            <div className="rounded-2xl border border-dashed border-[#E85D24]/35 bg-white p-5 text-center space-y-3">
              <div className="mx-auto flex h-10 w-10 items-center justify-center rounded-full bg-[#FFF4EA] text-[#E85D24]">
                <Upload className="h-5 w-5" aria-hidden="true" />
              </div>
              <div className="space-y-2">
                <label
                  htmlFor={`${formIdPrefix}-excel-file`}
                  className="inline-flex h-9 items-center gap-1.5 rounded-full bg-[#E85D24] px-4 text-xs font-semibold text-white shadow-[0_8px_20px_rgba(232,93,36,0.24)] transition hover:bg-[#D24B16] cursor-pointer"
                >
                  <span>Pilih Berkas Excel (.xlsx)</span>
                  <input
                    id={`${formIdPrefix}-excel-file`}
                    type="file"
                    accept=".xlsx"
                    onChange={handleExcelFileChange}
                    disabled={importBusy}
                    className="sr-only"
                  />
                </label>
                {selectedFileName && (
                  <div className="space-y-2 text-[11.5px] text-[#633C2C]">
                    <p>
                      Berkas dipilih: <span className="font-semibold text-[#4A2516]">{selectedFileName}</span>
                    </p>
                    <div className="flex flex-wrap justify-center gap-2">
                      <button
                        type="button"
                        disabled={importBusy}
                        onClick={() => void uploadExcel(true)}
                        className="rounded-full border border-[#E85D24]/25 bg-white px-3.5 py-1.5 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-50 cursor-pointer"
                      >
                        Pratinjau server
                      </button>
                      <button
                        type="button"
                        disabled={importBusy || !preview || preview.file !== selectedFile || preview.committed}
                        onClick={() => void uploadExcel(false)}
                        className="rounded-full bg-[#E85D24] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#D24B16] disabled:opacity-45 cursor-pointer"
                      >
                        Konfirmasi simpan
                      </button>
                    </div>
                    {importBusy && <p role="status">Memproses berkas...</p>}
                  </div>
                )}
              </div>
            </div>

            {preview && !preview.committed && (
              <div
                role="status"
                className="rounded-2xl border border-[#2B7A62]/25 bg-[#2B7A62]/[0.06] p-4 space-y-3 text-left"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="text-xs font-semibold text-[#2B7A62]">
                    Pratinjau Valid (belum disimpan ke database)
                  </h3>
                  <span className="tnum rounded-full bg-white px-2.5 py-0.5 text-[11px] font-semibold text-[#2B7A62]">
                    {preview.member_count} jiwa
                  </span>
                </div>
                <div className="rounded-xl border border-[#E85D24]/15 bg-white p-3 text-xs text-[#4A2516] space-y-1">
                  <p>
                    <strong>KK:</strong> <span className="mono">{preview.family.kk}</span> ·{" "}
                    <strong>RW/RT:</strong>{" "}
                    <span className="mono">
                      {preview.family.rw}/{preview.family.rt}
                    </span>
                  </p>
                  <p className="text-[#633C2C]">
                    Alamat: {preview.family.address || "-"} · KB: {preview.family.kb} · Ibu hamil:{" "}
                    {preview.family.status_hamil ? "Ya" : "Tidak"}
                  </p>
                  <p className="text-[#633C2C]">
                    Flag otomatis — Disabilitas: {preview.family.disability ? "Ya" : "Tidak"} · Putus sekolah:{" "}
                    {preview.family.putus_sekolah ? "Ya" : "Tidak"}
                  </p>
                </div>
                <div className="max-h-60 overflow-y-auto rounded-xl border border-[#E85D24]/15 bg-white">
                  <table className="w-full text-left text-[11px]">
                    <thead className="bg-[#FFF4EA]/80 text-[#633C2C]">
                      <tr>
                        <th className="px-2.5 py-1.5 font-semibold">Nama</th>
                        <th className="px-2.5 py-1.5 font-semibold">NIK</th>
                        <th className="px-2.5 py-1.5 font-semibold">Hubungan</th>
                        <th className="px-2.5 py-1.5 font-semibold">Tgl Lahir</th>
                        <th className="px-2.5 py-1.5 font-semibold">Menikah</th>
                        <th className="px-2.5 py-1.5 font-semibold">Pendidikan</th>
                      </tr>
                    </thead>
                    <tbody>
                      {preview.members.map((m) => (
                        <tr key={m.nik} className="border-t border-[#E85D24]/10 text-[#4A2516]">
                          <td className="px-2.5 py-1.5 font-medium">{m.name}</td>
                          <td className="mono px-2.5 py-1.5">{m.nik}</td>
                          <td className="px-2.5 py-1.5">{m.status}</td>
                          <td className="mono px-2.5 py-1.5">{m.dob}</td>
                          <td className="px-2.5 py-1.5">{m.menikah}</td>
                          <td className="px-2.5 py-1.5">{m.pendidikan}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}

interface PersonFieldsCardProps {
  title: string;
  subtitle: string;
  prefix: string;
  idBase: string;
  person: PersonDraft;
  lockHubungan?: Hubungan;
  fieldErrors: Record<string, string>;
  onChange: (next: PersonDraft) => void;
  onBlurField: (key: string, value: string) => void;
}

function PersonFieldsCard({
  title,
  subtitle,
  prefix,
  idBase,
  person,
  lockHubungan,
  fieldErrors,
  onChange,
  onBlurField,
}: PersonFieldsCardProps) {
  return (
    <div className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5 shadow-[0_8px_24px_rgba(74,37,22,0.05)]">
      <div className="mb-3.5">
        <h2 className="text-sm font-semibold text-[#4A2516]">{title}</h2>
        <p className="text-[11.5px] text-[#633C2C]">{subtitle}</p>
      </div>
      <PersonFieldsGrid
        prefix={prefix}
        idBase={idBase}
        person={person}
        lockHubungan={lockHubungan}
        fieldErrors={fieldErrors}
        onChange={onChange}
        onBlurField={onBlurField}
      />
    </div>
  );
}

interface PersonFieldsGridProps {
  prefix: string;
  idBase: string;
  person: PersonDraft;
  lockHubungan?: Hubungan;
  lockGender?: JenisKelamin;
  fieldErrors: Record<string, string>;
  onChange: (next: PersonDraft) => void;
  onBlurField: (key: string, value: string) => void;
}

function PersonFieldsGrid({
  prefix,
  idBase,
  person,
  lockHubungan,
  lockGender,
  fieldErrors,
  onChange,
  onBlurField,
}: PersonFieldsGridProps) {
  const namaErr = fieldErrors[`${prefix}.nama`];
  const nikErr = fieldErrors[`${prefix}.nik`];
  const dobErr = fieldErrors[`${prefix}.dob`];

  return (
    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
      <div>
        <label htmlFor={`${idBase}-nama`} className="block text-[11.5px] font-medium text-[#633C2C]">
          Nama Lengkap
        </label>
        <input
          id={`${idBase}-nama`}
          type="text"
          value={person.nama}
          onChange={(e) => onChange({ ...person, nama: e.target.value })}
          onBlur={() => onBlurField(`${prefix}.nama`, person.nama)}
          aria-invalid={Boolean(namaErr)}
          className={`mt-1 w-full rounded-xl border bg-white px-3 py-2 text-xs text-[#4A2516] focus:outline-none ${
            namaErr
              ? "border-[#B53014] focus:border-[#B53014]"
              : "border-[#E85D24]/25 focus:border-[#E85D24]"
          }`}
        />
        {namaErr && <p className="mt-1 text-[11px] text-[#B53014]">{namaErr}</p>}
      </div>

      <div>
        <label htmlFor={`${idBase}-nik`} className="block text-[11.5px] font-medium text-[#633C2C]">
          NIK (16 digit)
        </label>
        <input
          id={`${idBase}-nik`}
          type="text"
          inputMode="numeric"
          maxLength={16}
          value={person.nik}
          onChange={(e) => onChange({ ...person, nik: e.target.value.replace(/\D/g, "") })}
          onBlur={() => onBlurField(`${prefix}.nik`, person.nik)}
          aria-invalid={Boolean(nikErr)}
          className={`mt-1 w-full rounded-xl border bg-white px-3 py-2 text-xs mono text-[#4A2516] focus:outline-none ${
            nikErr
              ? "border-[#B53014] focus:border-[#B53014]"
              : "border-[#E85D24]/25 focus:border-[#E85D24]"
          }`}
        />
        {nikErr && <p className="mt-1 text-[11px] text-[#B53014]">{nikErr}</p>}
      </div>

      <div>
        <label htmlFor={`${idBase}-dob`} className="block text-[11.5px] font-medium text-[#633C2C]">
          Tanggal Lahir
        </label>
        <input
          id={`${idBase}-dob`}
          type="date"
          min="1900-01-01"
          max="2100-12-31"
          value={person.tanggalLahir}
          onChange={(e) => onChange({ ...person, tanggalLahir: e.target.value })}
          aria-invalid={Boolean(dobErr)}
          className={`mt-1 w-full rounded-xl border bg-white px-3 py-2 text-xs mono text-[#4A2516] focus:outline-none ${
            dobErr
              ? "border-[#B53014] focus:border-[#B53014]"
              : "border-[#E85D24]/25 focus:border-[#E85D24]"
          }`}
        />
        {dobErr && <p className="mt-1 text-[11px] text-[#B53014]">{dobErr}</p>}
      </div>

      <div>
        <label
          htmlFor={`${idBase}-gender`}
          className="block text-[11.5px] font-medium text-[#633C2C]"
        >
          Jenis Kelamin
        </label>
        {lockGender ? (
          <div
            id={`${idBase}-gender`}
            className="mt-1 rounded-xl border border-[#E85D24]/15 bg-[#FFF4EA] px-3 py-2 text-xs text-[#633C2C]"
          >
            {lockGender}
          </div>
        ) : (
          <div className="mt-1">
            <WarmSelect
              id={`${idBase}-gender`}
              ariaLabel="Jenis Kelamin"
              value={person.jenisKelamin}
              options={GENDER_OPTIONS}
              fullWidth
              menuMinWidth={150}
              onChange={(val) => onChange({ ...person, jenisKelamin: val as JenisKelamin })}
            />
          </div>
        )}
      </div>

      {!lockHubungan && (
        <div>
          <label
            htmlFor={`${idBase}-hubungan`}
            className="block text-[11.5px] font-medium text-[#633C2C]"
          >
            Hubungan dengan Kepala
          </label>
          <div className="mt-1">
            <WarmSelect
              id={`${idBase}-hubungan`}
              ariaLabel="Hubungan dengan Kepala Keluarga"
              value={person.hubungan}
              options={TAMBAHAN_HUBUNGAN_SELECT}
              fullWidth
              menuMinWidth={160}
              onChange={(val) => onChange({ ...person, hubungan: val as Hubungan })}
            />
          </div>
        </div>
      )}

      <div>
        <label
          htmlFor={`${idBase}-menikah`}
          className="block text-[11.5px] font-medium text-[#633C2C]"
        >
          Status Menikah
        </label>
        <div className="mt-1">
          <WarmSelect
            id={`${idBase}-menikah`}
            ariaLabel="Status Menikah"
            value={person.statusMenikah}
            options={STATUS_MENIKAH_SELECT}
            fullWidth
            menuMinWidth={150}
            onChange={(val) => onChange({ ...person, statusMenikah: val as StatusMenikah })}
          />
        </div>
      </div>

      <div>
        <label
          htmlFor={`${idBase}-pendidikan`}
          className="block text-[11.5px] font-medium text-[#633C2C]"
        >
          Pendidikan Terakhir
        </label>
        <div className="mt-1">
          <WarmSelect
            id={`${idBase}-pendidikan`}
            ariaLabel="Pendidikan Terakhir"
            value={person.pendidikan}
            options={PENDIDIKAN_SELECT}
            fullWidth
            menuMinWidth={150}
            onChange={(val) => onChange({ ...person, pendidikan: val as Pendidikan })}
          />
        </div>
      </div>

      <div>
        <label
          htmlFor={`${idBase}-disabilitas`}
          className="block text-[11.5px] font-medium text-[#633C2C]"
        >
          Disabilitas
        </label>
        <div className="mt-1">
          <WarmSelect
            id={`${idBase}-disabilitas`}
            ariaLabel="Status Disabilitas"
            value={person.disabilitas}
            options={DISABILITAS_SELECT}
            fullWidth
            menuMinWidth={150}
            onChange={(val) => onChange({ ...person, disabilitas: val as Disabilitas })}
          />
        </div>
      </div>

      <div className={lockHubungan ? "" : "sm:col-span-2 lg:col-span-4"}>
        <label
          htmlFor={`${idBase}-pekerjaan`}
          className="block text-[11.5px] font-medium text-[#633C2C]"
        >
          Pekerjaan
        </label>
        <div className="mt-1">
          <WarmSelect
            id={`${idBase}-pekerjaan`}
            ariaLabel="Pekerjaan"
            value={person.pekerjaan}
            options={PEKERJAAN_SELECT}
            fullWidth
            menuMinWidth={200}
            onChange={(val) => onChange({ ...person, pekerjaan: val as Pekerjaan })}
          />
        </div>
      </div>
    </div>
  );
}
