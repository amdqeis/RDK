import { Fragment, useEffect, useId, useRef, useState } from "react";
import type { FormEvent } from "react";
import { ArrowDown, ArrowUp, ArrowUpDown } from "lucide-react";
import { useToast } from "./ToastProvider";
import { api } from "../data/api";
import type { ApiError, FamilyDetail, ReportResponse } from "../data/api";
import {
  BACKEND_DISABILITAS_OPTIONS,
  BACKEND_KB_METHODS_8,
  BACKEND_KB_OPTIONS,
  BACKEND_PEKERJAAN_OPTIONS,
  HUBUNGAN_OPTIONS,
  JENIS_KELAMIN_OPTIONS,
  PENDIDIKAN_OPTIONS,
  STATUS_MENIKAH_OPTIONS,
  isPersonReportSlug,
  toBackendDisabilitas,
  toBackendKb,
  toBackendPekerjaan,
} from "../data/rdkTypes";

interface Props {
  slug: string;
  title: string;
  criteria: string;
  referenceDate: string;
  usesDate: boolean;
  search: string;
  rw: string;
  rt: string;
  kb: string;
  refreshKey: number;
  onUnauthorized: () => void;
  onMutated: () => void;
}

interface ColumnDef {
  key: string;
  label: string;
  sortable: boolean;
}

const FAMILY_COLUMNS: ColumnDef[] = [
  { key: "kk", label: "No. KK", sortable: true },
  { key: "head", label: "Kepala Keluarga", sortable: true },
  { key: "rt", label: "RT", sortable: true },
  { key: "rw", label: "RW", sortable: true },
  { key: "kb", label: "Metode KB", sortable: true },
  { key: "status_hamil", label: "Ibu Hamil", sortable: false },
];

const PERSON_COLUMNS: ColumnDef[] = [
  { key: "name", label: "Nama", sortable: true },
  { key: "dob", label: "Tanggal Lahir", sortable: true },
  { key: "gender", label: "Jenis Kelamin", sortable: true },
  { key: "status", label: "Hubungan", sortable: false },
  { key: "menikah", label: "Status Menikah", sortable: false },
  { key: "pendidikan", label: "Pendidikan", sortable: true },
  { key: "disability", label: "Disabilitas", sortable: true },
  { key: "rt", label: "RT", sortable: true },
  { key: "rw", label: "RW", sortable: true },
];

type PendingDelete =
  | { kind: "family"; id: number; label: string }
  | { kind: "person"; id: number; label: string };

interface FamilyDraft {
  id: number;
  kk: string;
  rw: string;
  rt: string;
  address: string;
  kb: string;
  status_hamil: boolean;
}

interface MemberDraft {
  familyId: number;
  id?: number;
  name: string;
  nik: string;
  dob: string;
  gender: string;
  disability: string;
  pendidikan: string;
  status: string;
  menikah: string;
  pekerjaan: string;
}

const PAGE_SIZES = [10, 20, 50, 100] as const;

export function BackendReportTable({
  slug,
  title,
  criteria,
  referenceDate,
  usesDate,
  search,
  rw,
  rt,
  kb,
  refreshKey,
  onUnauthorized,
  onMutated,
}: Props) {
  const showToast = useToast();
  const captionId = useId();
  const deleteTitleId = useId();
  const formIdBase = useId();
  const deleteDialogRef = useRef<HTMLDialogElement | null>(null);

  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(20);
  const [result, setResult] = useState<{ key: string; data: ReportResponse<Record<string, unknown>> } | null>(null);
  const [reportError, setReportError] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exportingCsv, setExportingCsv] = useState(false);
  const [details, setDetails] = useState<Record<number, FamilyDetail>>({});
  const [detailLoading, setDetailLoading] = useState<Record<number, boolean>>({});
  const [detailError, setDetailError] = useState<string | null>(null);
  const [sortBy, setSortBy] = useState("");
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");
  const [mutationBusy, setMutationBusy] = useState(false);
  const [familyDraft, setFamilyDraft] = useState<FamilyDraft | null>(null);
  const [memberDraft, setMemberDraft] = useState<MemberDraft | null>(null);
  const [pendingDelete, setPendingDelete] = useState<PendingDelete | null>(null);

  const pendingMutation = useRef(false);
  const pendingExport = useRef(false);
  const exportGeneration = useRef(0);
  const exportController = useRef<AbortController | null>(null);
  const queryGeneration = useRef(0);
  const detailGeneration = useRef(0);
  const detailRequests = useRef(
    new Map<number, { controller: AbortController; generation: number; queryGeneration: number }>(),
  );

  const isPerson = isPersonReportSlug(slug);
  const columns = isPerson ? PERSON_COLUMNS : FAMILY_COLUMNS;

  const queryKey = JSON.stringify([
    slug,
    page,
    pageSize,
    search.trim(),
    rw,
    rt,
    kb,
    referenceDate,
    sortBy,
    sortDir,
    refreshKey,
  ]);
  const activeQueryKey = useRef(queryKey);
  activeQueryKey.current = queryKey;

  useEffect(() => {
    setPage(1);
  }, [referenceDate, search, rw, rt, kb, sortBy, sortDir, pageSize]);

  useEffect(() => {
    setPage(1);
    setSortBy("");
    setSortDir("asc");
  }, [slug]);

  useEffect(() => {
    const dialog = deleteDialogRef.current;
    if (!dialog) return;
    if (pendingDelete) {
      if (!dialog.open) dialog.showModal();
    } else if (dialog.open) {
      dialog.close();
    }
  }, [pendingDelete]);

  useEffect(() => {
    let active = true;
    const currentQueryGeneration = ++queryGeneration.current;
    const controller = new AbortController();
    const requestKey = JSON.stringify([
      slug,
      page,
      pageSize,
      search.trim(),
      rw,
      rt,
      kb,
      referenceDate,
      sortBy,
      sortDir,
      refreshKey,
    ]);
    setLoading(true);
    setExporting(false);
    setExportingCsv(false);
    setReportError(null);
    setExportError(null);
    setDetailError(null);
    setResult(null);
    setDetails({});
    setDetailLoading({});
    setFamilyDraft(null);
    setMemberDraft(null);

    const params = new URLSearchParams({
      page: String(page),
      page_size: String(pageSize),
      sort_dir: sortDir,
    });
    if (search.trim()) params.set("search", search.trim());
    if (rw) params.set("rw", rw);
    if (rt) params.set("rt", rt);
    if (kb) params.set("kb", kb);
    if (sortBy) params.set("sort_by", sortBy);
    if (usesDate) params.set("reference_date", referenceDate);

    void api
      .request<ReportResponse<Record<string, unknown>>>(`/${slug}?${params}`, {
        signal: controller.signal,
      })
      .then((data) => {
        if (active) setResult({ key: requestKey, data });
      })
      .catch((err: ApiError) => {
        if (!active || err.name === "AbortError") return;
        if (err.status === 401) {
          onUnauthorized();
          return;
        }
        setReportError(err.message);
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
      controller.abort();
      if (queryGeneration.current === currentQueryGeneration) queryGeneration.current++;
      exportGeneration.current++;
      exportController.current?.abort();
      exportController.current = null;
      pendingExport.current = false;
      for (const request of detailRequests.current.values()) request.controller.abort();
      detailRequests.current.clear();
    };
  }, [slug, page, pageSize, referenceDate, usesDate, search, rw, rt, kb, sortBy, sortDir, refreshKey, onUnauthorized]);

  const activeResult = result?.key === queryKey && !loading && !reportError ? result.data : null;
  const total = activeResult?.filtered_total ?? 0;
  const activePageSize = activeResult?.page_size ?? pageSize;
  const pages = Math.max(1, Math.ceil(total / activePageSize));

  const saveBlob = (blob: Blob, filename: string) => {
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    link.click();
    URL.revokeObjectURL(url);
  };

  const buildExportQuery = () => {
    const query = new URLSearchParams();
    if (search.trim()) query.set("search", search.trim());
    if (rw) query.set("rw", rw);
    if (rt) query.set("rt", rt);
    if (kb) query.set("kb", kb);
    if (sortBy) query.set("sort_by", sortBy);
    query.set("sort_dir", sortDir);
    if (usesDate) query.set("reference_date", referenceDate);
    return query;
  };

  const exportFile = async (format: "xlsx" | "csv") => {
    if (!activeResult || activeResult.filtered_total < 1 || pendingExport.current) return;
    pendingExport.current = true;
    if (format === "xlsx") setExporting(true);
    else setExportingCsv(true);
    setExportError(null);

    const generation = ++exportGeneration.current;
    const exportQueryGeneration = queryGeneration.current;
    const controller = new AbortController();
    exportController.current = controller;
    const exportQueryKey = activeQueryKey.current;
    const isCurrent = () =>
      !controller.signal.aborted &&
      generation === exportGeneration.current &&
      exportQueryGeneration === queryGeneration.current &&
      activeQueryKey.current === exportQueryKey;

    const query = buildExportQuery();
    if (format === "csv") query.set("format", "csv");

    try {
      const file = await api.download(`/export/${slug}?${query}`, controller.signal);
      if (isCurrent()) saveBlob(file.blob, file.filename);
    } catch (err) {
      const apiError = err as ApiError;
      if (controller.signal.aborted || apiError.name === "AbortError" || !isCurrent()) return;
      if (apiError.status === 401) onUnauthorized();
      else setExportError(apiError.message || `Ekspor ${format.toUpperCase()} gagal.`);
    } finally {
      if (generation === exportGeneration.current) {
        pendingExport.current = false;
        if (exportController.current === controller) exportController.current = null;
        setExporting(false);
        setExportingCsv(false);
      }
    }
  };

  const toggleSort = (colKey: string) => {
    if (sortBy === colKey) {
      setSortDir((value) => (value === "asc" ? "desc" : "asc"));
    } else {
      setSortBy(colKey);
      setSortDir("asc");
    }
  };

  const toggleDetail = async (id: number) => {
    const pending = detailRequests.current.get(id);
    if (pending) {
      pending.controller.abort();
      detailRequests.current.delete(id);
      setDetailLoading((current) => ({ ...current, [id]: false }));
      return;
    }
    if (details[id]) {
      setDetails((current) => {
        const next = { ...current };
        delete next[id];
        return next;
      });
      if (familyDraft?.id === id) setFamilyDraft(null);
      if (memberDraft?.familyId === id) setMemberDraft(null);
      return;
    }
    setDetailError(null);
    const detailQueryKey = activeQueryKey.current;
    const request = {
      controller: new AbortController(),
      generation: ++detailGeneration.current,
      queryGeneration: queryGeneration.current,
    };
    detailRequests.current.set(id, request);
    setDetailLoading((current) => ({ ...current, [id]: true }));
    const isCurrent = () =>
      detailRequests.current.get(id)?.generation === request.generation &&
      request.queryGeneration === queryGeneration.current &&
      activeQueryKey.current === detailQueryKey &&
      !request.controller.signal.aborted;
    try {
      const detail = await api.request<FamilyDetail>(`/families/${id}`, {
        signal: request.controller.signal,
      });
      if (isCurrent()) setDetails((current) => ({ ...current, [id]: detail }));
    } catch (err) {
      const apiError = err as ApiError;
      if (request.controller.signal.aborted || apiError.name === "AbortError" || !isCurrent()) return;
      if (apiError.status === 401) onUnauthorized();
      else setDetailError(apiError.message);
    } finally {
      if (detailRequests.current.get(id)?.generation === request.generation) {
        detailRequests.current.delete(id);
        setDetailLoading((current) => ({ ...current, [id]: false }));
      }
    }
  };

  const handleMutationError = (err: unknown) => {
    const apiError = err as ApiError;
    if (apiError.status === 401) onUnauthorized();
    else {
      const msg = apiError.message || "Perubahan gagal disimpan.";
      setDetailError(msg);
      showToast({ kind: "error", title: msg });
    }
  };

  const saveFamily = async (event: FormEvent) => {
    event.preventDefault();
    if (!familyDraft || pendingMutation.current) return;
    pendingMutation.current = true;
    setMutationBusy(true);
    setDetailError(null);
    try {
      await api.request(`/families/${familyDraft.id}`, {
        method: "PUT",
        body: JSON.stringify({
          rt: familyDraft.rt,
          address: familyDraft.address,
          kb: toBackendKb(familyDraft.kb),
          status_hamil: familyDraft.status_hamil,
        }),
      });
      const kkLabel = familyDraft.kk;
      setFamilyDraft(null);
      setDetails({});
      showToast({ kind: "success", title: `Data KK ${kkLabel} berhasil diperbarui` });
      onMutated();
    } catch (err) {
      handleMutationError(err);
    } finally {
      pendingMutation.current = false;
      setMutationBusy(false);
    }
  };

  const saveMember = async (event: FormEvent) => {
    event.preventDefault();
    if (!memberDraft || pendingMutation.current) return;
    pendingMutation.current = true;
    setMutationBusy(true);
    setDetailError(null);
    try {
      const { familyId, id, ...rawPayload } = memberDraft;
      const payload = {
        ...rawPayload,
        disability: toBackendDisabilitas(rawPayload.disability),
        pekerjaan: toBackendPekerjaan(rawPayload.pekerjaan),
      };
      if (id) {
        await api.request(`/persons/${id}`, {
          method: "PUT",
          body: JSON.stringify(payload),
        });
        showToast({ kind: "success", title: `Data ${payload.name} berhasil diperbarui` });
      } else {
        await api.request(`/families/${familyId}/persons`, {
          method: "POST",
          body: JSON.stringify(payload),
        });
        showToast({ kind: "success", title: `${payload.name} berhasil ditambahkan ke KK` });
      }
      setMemberDraft(null);
      setDetails({});
      onMutated();
    } catch (err) {
      handleMutationError(err);
    } finally {
      pendingMutation.current = false;
      setMutationBusy(false);
    }
  };

  const confirmDelete = async () => {
    if (!pendingDelete || pendingMutation.current) return;
    const target = pendingDelete;
    pendingMutation.current = true;
    setMutationBusy(true);
    setDetailError(null);
    try {
      if (target.kind === "family") {
        await api.request(`/families/${target.id}`, { method: "DELETE" });
        showToast({ kind: "success", title: `Keluarga ${target.label} berhasil dihapus` });
      } else {
        await api.request(`/persons/${target.id}`, { method: "DELETE" });
        showToast({ kind: "success", title: `Anggota ${target.label} berhasil dihapus` });
      }
      setPendingDelete(null);
      setDetails({});
      onMutated();
    } catch (err) {
      setPendingDelete(null);
      handleMutationError(err);
    } finally {
      pendingMutation.current = false;
      setMutationBusy(false);
    }
  };

  const summaryUnitLabel = activeResult?.summary.unit === "orang" ? "jiwa" : "KK";
  const rowUnitLabel = isPerson ? "jiwa" : "KK";

  return (
    <section
      className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5 space-y-4"
      aria-label={`Tabel ${title}`}
    >
      {/* Header & Controls */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <h2 className="text-sm font-semibold text-[#4A2516]">{title}</h2>
          <p className="text-xs text-[#633C2C]">{criteria}</p>
          <p className="tnum text-[11px] font-medium text-[#633C2C]">
            {loading
              ? "Memuat laporan dari server..."
              : reportError
                ? reportError
                : `${total.toLocaleString("id-ID")} ${rowUnitLabel} terfilter · halaman ${page} dari ${pages}`}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <label className="text-[11px] font-medium text-[#633C2C]">
            Baris
            <select
              value={pageSize}
              onChange={(event) => setPageSize(Number(event.target.value))}
              className="ml-1.5 rounded-lg border border-[#E85D24]/25 bg-white px-2 py-1 text-xs text-[#4A2516]"
            >
              {PAGE_SIZES.map((size) => (
                <option key={size} value={size}>
                  {size}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            disabled={!activeResult || activeResult.filtered_total < 1 || loading || exporting || exportingCsv}
            onClick={() => void exportFile("csv")}
            className="rounded-full border border-[#E85D24]/25 bg-white px-3 py-1.5 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
          >
            {exportingCsv ? "Menyiapkan CSV..." : "CSV semua hasil"}
          </button>
          <button
            type="button"
            disabled={!activeResult || activeResult.filtered_total < 1 || loading || exporting || exportingCsv}
            onClick={() => void exportFile("xlsx")}
            className="rounded-full border border-[#E85D24]/25 bg-white px-3 py-1.5 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
          >
            {exporting ? "Menyiapkan XLSX..." : "XLSX semua hasil"}
          </button>
        </div>
      </div>

      {/* Rekapitulasi Panel (synchronized with active filter & scope) */}
      {activeResult && (
        <div
          aria-label="Rekapitulasi laporan"
          className="rounded-xl border border-[#E85D24]/15 bg-[#FFF4EA]/70 p-3.5 space-y-3"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-4 text-xs">
              <div>
                <span className="text-[#633C2C]">Total rekap: </span>
                <strong className="tnum font-semibold text-[#B53014]">
                  {activeResult.summary.total.toLocaleString("id-ID")} {summaryUnitLabel}
                </strong>
              </div>
              <div>
                <span className="text-[#633C2C]">Baris terfilter: </span>
                <strong className="tnum font-semibold text-[#4A2516]">
                  {activeResult.filtered_total.toLocaleString("id-ID")} {rowUnitLabel}
                </strong>
              </div>
            </div>
            <div className="text-[11px] text-[#633C2C]">
              Cakupan: {activeResult.scope === "all" ? "Semua RW (01-12)" : `RW ${activeResult.scope}`}
              {usesDate && activeResult.reference_date ? ` · Acuan ${activeResult.reference_date}` : ""}
            </div>
          </div>

          {activeResult.summary.per_rw && (
            <div className="grid grid-cols-3 gap-1.5 sm:grid-cols-4 md:grid-cols-6 lg:grid-cols-12">
              {Object.entries(activeResult.summary.per_rw)
                .sort(([a], [b]) => a.localeCompare(b))
                .map(([rwKey, count]) => (
                <div
                  key={rwKey}
                  className="rounded-lg border border-[#E85D24]/15 bg-white px-2 py-1.5 text-center"
                >
                  <span className="block text-[10px] font-medium text-[#633C2C]">RW {rwKey}</span>
                  <span className="tnum block text-xs font-semibold text-[#4A2516]">
                    {count.toLocaleString("id-ID")}
                  </span>
                </div>
              ))}
            </div>
          )}

          {activeResult.summary.per_kb && (
            <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3 lg:grid-cols-5">
              {BACKEND_KB_METHODS_8.map((method) => (
                <div
                  key={method.value}
                  className="rounded-lg border border-[#E85D24]/15 bg-white px-2.5 py-2"
                >
                  <span className="block text-[10.5px] text-[#633C2C]">{method.label}</span>
                  <span className="tnum block text-sm font-semibold text-[#4A2516]">
                    {(activeResult.summary.per_kb?.[method.value] ?? 0).toLocaleString("id-ID")} KK
                  </span>
                </div>
              ))}
              <div className="rounded-lg border border-[#7B4272]/25 bg-white px-2.5 py-2">
                <span className="block text-[10.5px] font-medium text-[#7B4272]">
                  Tidak Menggunakan KB
                </span>
                <span className="tnum block text-sm font-semibold text-[#7B4272]">
                  {(activeResult.summary.tanpa_kb ?? 0).toLocaleString("id-ID")} KK
                </span>
              </div>
            </div>
          )}
        </div>
      )}

      <p className="text-[11px] text-[#633C2C]">
        Filter RW, RT, KB, pencarian, tanggal acuan, dan pengurutan diterapkan di server. CSV mengunduh kolom tabel; untuk menjaga nol awal 16 digit KK/NIK gunakan XLSX.
      </p>

      {exportError && (
        <p role="alert" className="rounded-xl bg-red-50 p-2.5 text-xs text-red-800">
          Ekspor gagal: {exportError}
        </p>
      )}
      {detailError && (
        <p role="alert" className="rounded-xl bg-red-50 p-2.5 text-xs text-red-800">
          {detailError}
        </p>
      )}

      {reportError ? (
        <p role="alert" className="rounded-xl bg-red-50 p-3 text-sm text-red-800">
          Laporan gagal dimuat: {reportError}
        </p>
      ) : activeResult && activeResult.data.length === 0 ? (
        <div className="rounded-xl border border-dashed border-[#E85D24]/25 bg-[#FFF4EA]/40 p-8 text-center space-y-1">
          <p className="text-sm font-semibold text-[#4A2516]">Tidak ada data untuk filter ini</p>
          <p className="text-xs text-[#633C2C]">
            Ubah kata kunci pencarian, wilayah RW/RT, metode KB, atau tanggal acuan untuk melihat hasil lain.
          </p>
        </div>
      ) : (
        <div
          tabIndex={0}
          role="region"
          aria-labelledby={captionId}
          className="overflow-x-auto rounded-xl border border-[#E85D24]/15 bg-white"
        >
          <table className="w-full min-w-[760px] text-left text-xs">
            <caption id={captionId} className="sr-only">
              {title}
            </caption>
            <thead className="bg-[#FFF4EA]/80 text-[11px] font-semibold uppercase tracking-wider text-[#633C2C]">
              <tr>
                {columns.map((col) => {
                  const isSorted = sortBy === col.key;
                  const ariaSort = isSorted
                    ? sortDir === "asc"
                      ? "ascending"
                      : "descending"
                    : undefined;
                  return (
                    <th
                      key={col.key}
                      scope="col"
                      aria-sort={ariaSort}
                      className={`border-b border-[#E85D24]/15 whitespace-nowrap ${
                        col.sortable ? "p-0" : "px-3 py-2.5"
                      }`}
                    >
                      {col.sortable ? (
                        <button
                          type="button"
                          aria-description="Dapat diurutkan"
                          onClick={() => toggleSort(col.key)}
                          className="inline-flex w-full items-center gap-1.5 px-3 py-2.5 text-left uppercase tracking-wider hover:bg-[#E85D24]/[0.06] hover:text-[#4A2516] cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[#E85D24]"
                        >
                          <span>{col.label}</span>
                          {isSorted ? (
                            sortDir === "asc" ? (
                              <ArrowUp className="h-3.5 w-3.5 text-[#E85D24]" aria-hidden="true" />
                            ) : (
                              <ArrowDown className="h-3.5 w-3.5 text-[#E85D24]" aria-hidden="true" />
                            )
                          ) : (
                            <ArrowUpDown className="h-3 w-3 opacity-45" aria-hidden="true" />
                          )}
                        </button>
                      ) : (
                        col.label
                      )}
                    </th>
                  );
                })}
                {!isPerson && (
                  <th scope="col" className="border-b border-[#E85D24]/15 px-3 py-2.5 whitespace-nowrap">
                    Aksi
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {activeResult?.data.map((row, index) => {
                const rowId = Number(row.id ?? 0);
                const detail = details[rowId];
                return (
                  <Fragment key={`${rowId}-${index}`}>
                    <tr className="border-b border-[#E85D24]/10 hover:bg-[#E85D24]/[0.03]">
                      {columns.map((col) => {
                        const raw = row[col.key];
                        const isMono = col.key === "kk" || col.key === "rt" || col.key === "rw" || col.key === "dob";
                        const text =
                          typeof raw === "boolean"
                            ? raw
                              ? "Ya"
                              : "Tidak"
                            : raw == null || raw === ""
                              ? "-"
                              : String(raw);
                        return (
                          <td
                            key={col.key}
                            className={`px-3 py-2.5 ${isMono ? "mono" : ""} text-[#4A2516]`}
                          >
                            {text}
                          </td>
                        );
                      })}
                      {!isPerson && (
                        <td className="px-3 py-2.5 whitespace-nowrap">
                          <button
                            type="button"
                            onClick={() => void toggleDetail(rowId)}
                            className="font-medium text-[#B53014] underline hover:text-[#E85D24] cursor-pointer"
                          >
                            {detail ? "Tutup" : detailLoading[rowId] ? "Batalkan" : "Rincian"}
                          </button>
                        </td>
                      )}
                    </tr>

                    {!isPerson && detail && (
                      <tr>
                        <td colSpan={columns.length + 1} className="bg-[#FFF4EA]/75 p-4 space-y-4">
                          <div className="flex flex-wrap items-start justify-between gap-3">
                            <div className="space-y-1 text-xs text-[#4A2516]">
                              <p className="font-semibold">
                                KK <span className="mono">{detail.family.kk}</span> · RW{" "}
                                <span className="mono">{detail.family.rw}</span> / RT{" "}
                                <span className="mono">{detail.family.rt}</span>
                              </p>
                              <p className="text-[#633C2C]">
                                Alamat: {detail.family.address || "-"}
                              </p>
                              <p className="text-[#633C2C]">
                                KB: {detail.family.kb} · Ibu hamil:{" "}
                                {detail.family.status_hamil ? "Ya" : "Tidak"} · Disabilitas:{" "}
                                {detail.family.disability ? "Ya" : "Tidak"} · Putus sekolah:{" "}
                                {detail.family.putus_sekolah ? "Ya" : "Tidak"}
                              </p>
                            </div>
                            <div className="flex flex-wrap gap-2">
                              <button
                                type="button"
                                disabled={mutationBusy}
                                onClick={() =>
                                  setFamilyDraft({
                                    id: detail.family.id,
                                    kk: detail.family.kk,
                                    rw: detail.family.rw,
                                    rt: detail.family.rt,
                                    address: detail.family.address,
                                    kb: toBackendKb(detail.family.kb),
                                    status_hamil: detail.family.status_hamil,
                                  })
                                }
                                className="rounded-full border border-[#E85D24]/30 bg-white px-3 py-1 text-xs font-medium text-[#4A2516] hover:bg-[#FFFBF7] disabled:opacity-50 cursor-pointer"
                              >
                                Ubah keluarga
                              </button>
                              <button
                                type="button"
                                disabled={mutationBusy}
                                onClick={() =>
                                  setPendingDelete({
                                    kind: "family",
                                    id: detail.family.id,
                                    label: `KK ${detail.family.kk}`,
                                  })
                                }
                                className="rounded-full border border-[#B53014]/35 bg-white px-3 py-1 text-xs font-medium text-[#B53014] hover:bg-[#B53014]/10 disabled:opacity-50 cursor-pointer"
                              >
                                Hapus keluarga
                              </button>
                            </div>
                          </div>

                          {familyDraft?.id === detail.family.id && (
                            <form
                              onSubmit={(event) => void saveFamily(event)}
                              className="rounded-xl border border-[#E85D24]/20 bg-white p-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-3"
                            >
                              <label className="text-[11px] font-medium text-[#633C2C]">
                                No. KK (hanya baca)
                                <input
                                  type="text"
                                  readOnly
                                  value={familyDraft.kk}
                                  className="mono mt-1 block w-full rounded-lg border border-[#E85D24]/15 bg-[#FFF4EA] px-2.5 py-1.5 text-xs text-[#633C2C]"
                                />
                              </label>
                              <label className="text-[11px] font-medium text-[#633C2C]">
                                RW (hanya baca)
                                <input
                                  type="text"
                                  readOnly
                                  value={familyDraft.rw}
                                  className="mono mt-1 block w-full rounded-lg border border-[#E85D24]/15 bg-[#FFF4EA] px-2.5 py-1.5 text-xs text-[#633C2C]"
                                />
                              </label>
                              <label
                                htmlFor={`${formIdBase}-fam-rt`}
                                className="text-[11px] font-medium text-[#633C2C]"
                              >
                                RT (1-5 digit)
                                <input
                                  id={`${formIdBase}-fam-rt`}
                                  type="text"
                                  required
                                  maxLength={5}
                                  inputMode="numeric"
                                  value={familyDraft.rt}
                                  onChange={(event) =>
                                    setFamilyDraft({
                                      ...familyDraft,
                                      rt: event.target.value.replace(/\D/g, "").slice(0, 5),
                                    })
                                  }
                                  className="mono mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                />
                              </label>
                              <label
                                htmlFor={`${formIdBase}-fam-addr`}
                                className="text-[11px] font-medium text-[#633C2C] sm:col-span-2"
                              >
                                Alamat
                                <textarea
                                  id={`${formIdBase}-fam-addr`}
                                  rows={2}
                                  maxLength={200}
                                  value={familyDraft.address}
                                  onChange={(event) =>
                                    setFamilyDraft({ ...familyDraft, address: event.target.value })
                                  }
                                  className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                />
                              </label>
                              <label
                                htmlFor={`${formIdBase}-fam-kb`}
                                className="text-[11px] font-medium text-[#633C2C]"
                              >
                                Metode KB
                                <select
                                  id={`${formIdBase}-fam-kb`}
                                  value={familyDraft.kb}
                                  onChange={(event) =>
                                    setFamilyDraft({ ...familyDraft, kb: event.target.value })
                                  }
                                  className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                >
                                  {BACKEND_KB_OPTIONS.map((opt) => (
                                    <option key={opt.value} value={opt.value}>
                                      {opt.label}
                                    </option>
                                  ))}
                                </select>
                              </label>
                              <label className="flex items-center gap-2 text-xs font-medium text-[#4A2516] sm:col-span-2 lg:col-span-3 cursor-pointer">
                                <input
                                  type="checkbox"
                                  checked={familyDraft.status_hamil}
                                  onChange={(event) =>
                                    setFamilyDraft({
                                      ...familyDraft,
                                      status_hamil: event.target.checked,
                                    })
                                  }
                                  className="h-4 w-4 rounded accent-[#E85D24]"
                                />
                                <span>Status ibu hamil aktif</span>
                              </label>
                              <div className="flex gap-2 sm:col-span-2 lg:col-span-3">
                                <button
                                  type="submit"
                                  disabled={mutationBusy}
                                  className="rounded-full bg-[#E85D24] px-4 py-1.5 text-xs font-semibold text-white hover:bg-[#D24B16] disabled:opacity-50 cursor-pointer"
                                >
                                  {mutationBusy ? "Menyimpan..." : "Simpan keluarga"}
                                </button>
                                <button
                                  type="button"
                                  onClick={() => setFamilyDraft(null)}
                                  className="rounded-full border border-[#E85D24]/25 bg-white px-4 py-1.5 text-xs font-medium text-[#633C2C] hover:bg-[#FFF4EA] cursor-pointer"
                                >
                                  Batal
                                </button>
                              </div>
                            </form>
                          )}

                          <div className="space-y-2">
                            <div className="flex flex-wrap items-center justify-between gap-2">
                              <h3 className="text-xs font-semibold text-[#4A2516]">
                                Anggota keluarga ({detail.members.length})
                              </h3>
                              <button
                                type="button"
                                disabled={mutationBusy}
                                onClick={() =>
                                  setMemberDraft({
                                    familyId: detail.family.id,
                                    name: "",
                                    nik: "",
                                    dob: "",
                                    gender: "Laki-laki",
                                    disability: "Tidak",
                                    pendidikan: "SD",
                                    status: "Anak",
                                    menikah: "Belum Menikah",
                                    pekerjaan: "Belum bekerja",
                                  })
                                }
                                className="rounded-full border border-[#2B7A62]/35 bg-white px-3 py-1 text-xs font-semibold text-[#2B7A62] hover:bg-[#2B7A62]/10 disabled:opacity-50 cursor-pointer"
                              >
                                Tambah anggota
                              </button>
                            </div>

                            <div className="grid gap-2 md:grid-cols-2 xl:grid-cols-3">
                              {detail.members.map((member) => (
                                <div
                                  key={member.id}
                                  className="rounded-xl border border-[#E85D24]/15 bg-white p-3 space-y-1.5"
                                >
                                  <div className="flex items-start justify-between gap-2">
                                    <div>
                                      <p className="font-semibold text-[#4A2516]">{member.name}</p>
                                      <p className="text-[11px] font-medium text-[#B53014]">
                                        {member.status}
                                      </p>
                                    </div>
                                    <span className="mono text-[10.5px] text-[#633C2C]">
                                      {member.nik}
                                    </span>
                                  </div>
                                  <dl className="grid grid-cols-2 gap-x-2 gap-y-0.5 text-[11px] text-[#633C2C]">
                                    <div>
                                      <dt className="inline">Lahir: </dt>
                                      <dd className="mono inline text-[#4A2516]">{member.dob}</dd>
                                    </div>
                                    <div>
                                      <dt className="inline">JK: </dt>
                                      <dd className="inline text-[#4A2516]">{member.gender}</dd>
                                    </div>
                                    <div>
                                      <dt className="inline">Menikah: </dt>
                                      <dd className="inline text-[#4A2516]">{member.menikah}</dd>
                                    </div>
                                    <div>
                                      <dt className="inline">Pendidikan: </dt>
                                      <dd className="inline text-[#4A2516]">{member.pendidikan}</dd>
                                    </div>
                                    <div className="col-span-2">
                                      <dt className="inline">Disabilitas: </dt>
                                      <dd className="inline text-[#4A2516]">{member.disability}</dd>
                                    </div>
                                    <div className="col-span-2">
                                      <dt className="inline">Pekerjaan: </dt>
                                      <dd className="inline text-[#4A2516]">{member.pekerjaan}</dd>
                                    </div>
                                  </dl>
                                  <div className="flex gap-3 pt-1">
                                    <button
                                      type="button"
                                      disabled={mutationBusy}
                                      onClick={() =>
                                        setMemberDraft({
                                          familyId: detail.family.id,
                                          id: member.id,
                                          name: member.name,
                                          nik: member.nik,
                                          dob: member.dob,
                                          gender: member.gender,
                                          disability: toBackendDisabilitas(member.disability),
                                          pendidikan: member.pendidikan,
                                          status: member.status,
                                          menikah: member.menikah,
                                          pekerjaan: toBackendPekerjaan(member.pekerjaan),
                                        })
                                      }
                                      className="text-xs font-medium text-[#4A2516] underline hover:text-[#E85D24] cursor-pointer"
                                    >
                                      Ubah
                                    </button>
                                    <button
                                      type="button"
                                      disabled={mutationBusy}
                                      onClick={() =>
                                        setPendingDelete({
                                          kind: "person",
                                          id: member.id,
                                          label: member.name,
                                        })
                                      }
                                      className="text-xs font-medium text-[#B53014] underline cursor-pointer"
                                    >
                                      Hapus
                                    </button>
                                  </div>
                                </div>
                              ))}
                            </div>

                            {memberDraft?.familyId === detail.family.id && (
                              <form
                                onSubmit={(event) => void saveMember(event)}
                                className="rounded-xl border border-[#E85D24]/20 bg-white p-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-3"
                              >
                                <h4 className="text-xs font-semibold text-[#4A2516] sm:col-span-2 lg:col-span-3">
                                  {memberDraft.id ? "Ubah data anggota" : "Tambah anggota baru"}
                                </h4>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Nama lengkap
                                  <input
                                    type="text"
                                    required
                                    maxLength={100}
                                    value={memberDraft.name}
                                    onChange={(event) =>
                                      setMemberDraft({ ...memberDraft, name: event.target.value })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  />
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  NIK (16 digit)
                                  <input
                                    type="text"
                                    required
                                    inputMode="numeric"
                                    pattern="\d{16}"
                                    minLength={16}
                                    maxLength={16}
                                    value={memberDraft.nik}
                                    onChange={(event) =>
                                      setMemberDraft({
                                        ...memberDraft,
                                        nik: event.target.value.replace(/\D/g, "").slice(0, 16),
                                      })
                                    }
                                    className="mono mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  />
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Tanggal lahir
                                  <input
                                    type="date"
                                    required
                                    min="1900-01-01"
                                    max="2100-12-31"
                                    value={memberDraft.dob}
                                    onChange={(event) =>
                                      setMemberDraft({ ...memberDraft, dob: event.target.value })
                                    }
                                    className="mono mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  />
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Jenis kelamin
                                  <select
                                    value={memberDraft.gender}
                                    onChange={(event) =>
                                      setMemberDraft({ ...memberDraft, gender: event.target.value })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {JENIS_KELAMIN_OPTIONS.map((g) => (
                                      <option key={g} value={g}>
                                        {g}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Hubungan dengan kepala keluarga
                                  <select
                                    value={memberDraft.status}
                                    onChange={(event) =>
                                      setMemberDraft({ ...memberDraft, status: event.target.value })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {HUBUNGAN_OPTIONS.map((h) => (
                                      <option key={h} value={h}>
                                        {h}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Status menikah
                                  <select
                                    value={memberDraft.menikah}
                                    onChange={(event) =>
                                      setMemberDraft({
                                        ...memberDraft,
                                        menikah: event.target.value,
                                      })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {STATUS_MENIKAH_OPTIONS.map((s) => (
                                      <option key={s} value={s}>
                                        {s}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Pendidikan terakhir
                                  <select
                                    value={memberDraft.pendidikan}
                                    onChange={(event) =>
                                      setMemberDraft({
                                        ...memberDraft,
                                        pendidikan: event.target.value,
                                      })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {PENDIDIKAN_OPTIONS.map((p) => (
                                      <option key={p} value={p}>
                                        {p}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Status disabilitas
                                  <select
                                    value={memberDraft.disability}
                                    onChange={(event) =>
                                      setMemberDraft({
                                        ...memberDraft,
                                        disability: event.target.value,
                                      })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {BACKEND_DISABILITAS_OPTIONS.map((opt) => (
                                      <option key={opt.value} value={opt.value}>
                                        {opt.label}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <label className="text-[11px] font-medium text-[#633C2C]">
                                  Pekerjaan
                                  <select
                                    value={memberDraft.pekerjaan}
                                    onChange={(event) =>
                                      setMemberDraft({
                                        ...memberDraft,
                                        pekerjaan: event.target.value,
                                      })
                                    }
                                    className="mt-1 block w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1.5 text-xs text-[#4A2516]"
                                  >
                                    {BACKEND_PEKERJAAN_OPTIONS.map((opt) => (
                                      <option key={opt.value} value={opt.value}>
                                        {opt.label}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <div className="flex gap-2 sm:col-span-2 lg:col-span-3">
                                  <button
                                    type="submit"
                                    disabled={mutationBusy}
                                    className="rounded-full bg-[#E85D24] px-4 py-1.5 text-xs font-semibold text-white hover:bg-[#D24B16] disabled:opacity-50 cursor-pointer"
                                  >
                                    {mutationBusy
                                      ? "Menyimpan..."
                                      : memberDraft.id
                                        ? "Simpan anggota"
                                        : "Tambah anggota"}
                                  </button>
                                  <button
                                    type="button"
                                    onClick={() => setMemberDraft(null)}
                                    className="rounded-full border border-[#E85D24]/25 bg-white px-4 py-1.5 text-xs font-medium text-[#633C2C] hover:bg-[#FFF4EA] cursor-pointer"
                                  >
                                    Batal
                                  </button>
                                </div>
                              </form>
                            )}
                          </div>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {/* Pagination Footer */}
      {activeResult && pages > 1 && (
        <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-xs text-[#633C2C]">
          <span className="tnum">
            Halaman {page} dari {pages} ({total.toLocaleString("id-ID")} {rowUnitLabel})
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={page <= 1 || loading}
              onClick={() => setPage((v) => Math.max(1, v - 1))}
              className="rounded-full border border-[#E85D24]/25 bg-white px-3.5 py-1.5 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
            >
              Sebelumnya
            </button>
            <button
              type="button"
              disabled={page >= pages || loading}
              onClick={() => setPage((v) => Math.min(pages, v + 1))}
              className="rounded-full border border-[#E85D24]/25 bg-white px-3.5 py-1.5 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
            >
              Berikutnya
            </button>
          </div>
        </div>
      )}

      {/* Native Modal Delete Confirmation */}
      <dialog
        ref={deleteDialogRef}
        aria-labelledby={deleteTitleId}
        onCancel={(event) => {
          event.preventDefault();
          if (!mutationBusy) setPendingDelete(null);
        }}
        className="m-auto w-[min(92vw,420px)] rounded-[24px] border border-[#E85D24]/20 bg-[#FFFBF7] p-6 text-[#4A2516] shadow-[0_28px_70px_rgba(74,37,22,0.22)]"
      >
        <h2 id={deleteTitleId} className="rdk-serif text-xl font-medium text-[#B53014]">
          {pendingDelete?.kind === "family" ? "Hapus seluruh keluarga?" : "Hapus anggota keluarga?"}
        </h2>
        <p className="mt-2 text-xs leading-relaxed text-[#633C2C]">
          {pendingDelete?.kind === "family"
            ? `Data ${pendingDelete.label} beserta seluruh anggotanya akan dihapus permanen dari database.`
            : `Data anggota ${pendingDelete?.label ?? ""} akan dihapus permanen dari database dan rekap keluarga akan dihitung ulang.`}
        </p>
        <div className="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            autoFocus
            disabled={mutationBusy}
            onClick={() => setPendingDelete(null)}
            className="h-9 rounded-full border border-[#E85D24]/25 bg-white px-4 text-xs font-medium text-[#633C2C] hover:bg-[#FFF4EA] cursor-pointer"
          >
            Batal
          </button>
          <button
            type="button"
            disabled={mutationBusy}
            onClick={() => void confirmDelete()}
            className="h-9 rounded-full bg-[#B53014] px-4 text-xs font-semibold text-white hover:bg-[#99250E] disabled:opacity-50 cursor-pointer"
          >
            {mutationBusy
              ? "Menghapus..."
              : pendingDelete?.kind === "family"
                ? "Hapus Keluarga"
                : "Hapus Anggota"}
          </button>
        </div>
      </dialog>
    </section>
  );
}
