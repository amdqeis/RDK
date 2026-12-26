import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { DashboardNavbar } from "../components/DashboardNavbar";
import type { DashboardNavId } from "../components/DashboardNavbar";
import { BackendReportTable } from "../components/BackendReportTable";
import { DashboardInputView } from "../components/DashboardInputView";
import { useToast } from "../components/ToastProvider";
import {
  BACKEND_KB_OPTIONS,
  REPORT_SLUGS,
  REPORTS,
  RW_LIST,
  toBackendDisabilitas,
  toBackendKb,
  toBackendPekerjaan,
  utcTodayISO,
} from "../data/rdkTypes";
import type { Anggota, Keluarga } from "../data/rdkTypes";
import { api } from "../data/api";
import type { DashboardSummary, FamilyDetail, SessionProfile } from "../data/api";

function navFromPathname(pathname: string): DashboardNavId {
  if (pathname.startsWith("/dashboard/input")) return "input";
  if (pathname.startsWith("/dashboard/hasil")) return "hasil";
  if (pathname.startsWith("/dashboard/laporan")) return "laporan";
  return "beranda";
}

function pathForNav(id: DashboardNavId) {
  return id === "beranda" ? "/dashboard" : `/dashboard/${id}`;
}

function reportIdFromSearch(searchStr: string): number {
  const raw = new URLSearchParams(searchStr).get("report");
  const parsed = raw ? Number(raw) : 0;
  if (!Number.isInteger(parsed) || parsed < 0 || parsed >= REPORTS.length) return 0;
  return parsed;
}

function memberPayload(member: Anggota) {
  return {
    name: member.nama,
    nik: member.nik,
    dob: member.tanggalLahir,
    gender: member.jenisKelamin,
    disability: toBackendDisabilitas(member.disabilitas),
    pendidikan: member.pendidikan,
    status: member.hubungan,
    menikah: member.statusMenikah,
    pekerjaan: toBackendPekerjaan(member.pekerjaan),
  };
}

const REPORT_GROUPS = ["Utama", "Keluarga", "Individu", "KB"] as const;

export function DashboardPage({ profile }: { profile: SessionProfile }) {
  const showToast = useToast();
  const onUnauthorized = useCallback(() => {
    api.clearSession();
    window.location.replace("/login");
  }, []);
  const lockedRw = /^\d{2}$/.test(profile.role) ? profile.role : null;
  const [activeNav, setActiveNav] = useState<DashboardNavId>(() => navFromPathname(window.location.pathname));
  const [reportId, setReportId] = useState<number>(() => reportIdFromSearch(window.location.search));
  const [rw, setRw] = useState(lockedRw ?? "ALL");
  const [rt, setRt] = useState("");
  const [kb, setKb] = useState("ALL");
  const [search, setSearch] = useState("");
  const [referenceDate, setReferenceDate] = useState(utcTodayISO);
  const [refresh, setRefresh] = useState(0);
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [summaryLoading, setSummaryLoading] = useState(false);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [summaryRetry, setSummaryRetry] = useState(0);
  const summaryGeneration = useRef(0);
  const createPending = useRef(false);

  useEffect(() => {
    if (activeNav !== "beranda") return;
    const controller = new AbortController();
    const generation = ++summaryGeneration.current;
    setSummaryLoading(true);
    setSummaryError(null);
    setSummary(null);
    void api
      .request<DashboardSummary>(
        `/dashboard/summary?${new URLSearchParams({ reference_date: referenceDate })}`,
        { signal: controller.signal },
      )
      .then((data) => {
        if (!controller.signal.aborted && generation === summaryGeneration.current) setSummary(data);
      })
      .catch((error: { status?: number; message?: string }) => {
        if (controller.signal.aborted || generation !== summaryGeneration.current) return;
        if (error.status === 401) {
          onUnauthorized();
          return;
        }
        setSummaryError(error.message || "Ringkasan dashboard gagal dimuat.");
      })
      .finally(() => {
        if (!controller.signal.aborted && generation === summaryGeneration.current) setSummaryLoading(false);
      });
    return () => {
      controller.abort();
      if (summaryGeneration.current === generation) summaryGeneration.current++;
    };
  }, [activeNav, profile.uid, profile.role, referenceDate, refresh, summaryRetry, onUnauthorized]);

  useEffect(() => {
    const onPopState = () => {
      const nextNav = navFromPathname(window.location.pathname);
      setActiveNav(nextNav);
      if (nextNav === "hasil") setReportId(0);
      else if (nextNav === "laporan") setReportId(reportIdFromSearch(window.location.search));
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  useEffect(() => {
    if (activeNav !== "laporan") return;
    const expected = `/dashboard/laporan?report=${reportId}`;
    const current = `${window.location.pathname}${window.location.search}`;
    if (current !== expected) {
      window.history.replaceState({}, "", expected);
    }
  }, [activeNav, reportId]);

  const effectiveReportId = activeNav === "hasil" ? 0 : reportId;
  const report = REPORTS[effectiveReportId] ?? REPORTS[0];
  const slug = REPORT_SLUGS[effectiveReportId] ?? "all-data";
  const title = `${report.id}. ${report.title}`;

  const nav = (id: DashboardNavId) => {
    setActiveNav(id);
    if (id === "hasil") {
      setReportId(0);
    }
    const path = id === "laporan" ? `/dashboard/laporan?report=${reportId}` : pathForNav(id);
    const current = `${window.location.pathname}${window.location.search}`;
    if (current !== path) window.history.pushState({}, "", path);
  };

  const handleCreateFamily = async (family: Keluarga) => {
    if (createPending.current) return;
    createPending.current = true;
    const [head, ...members] = family.anggota;
    if (!head) {
      createPending.current = false;
      return;
    }
    const wife = members.find((item) => item.hubungan === "Istri");
    try {
      const saved = await api.request<FamilyDetail>("/families", {
        method: "POST",
        body: JSON.stringify({
          kk: family.kk,
          rw: family.rw,
          rt: family.rt,
          address: family.alamat,
          kb: toBackendKb(family.metodeKB),
          status_hamil: family.hamil,
          kepala: memberPayload(head),
          istri: wife ? memberPayload(wife) : undefined,
          members: members.filter((item) => item !== wife).map(memberPayload),
        }),
      });
      setRefresh((value) => value + 1);
      showToast({
        kind: "success",
        title: `KK ${saved.family.kk} berhasil disimpan`,
        description: `${saved.members.length} anggota tersimpan`,
        actionLabel: "Lihat hasil",
        onAction: () => {
          setReportId(0);
          setRw(lockedRw ?? "ALL");
          setRt("");
          setKb("ALL");
          setSearch(saved.family.kk);
          nav("hasil");
        },
      });
    } catch (error) {
      if ((error as { status?: number }).status === 401) onUnauthorized();
      showToast({
        kind: "error",
        title: error instanceof Error ? error.message : "Gagal menyimpan keluarga",
      });
      throw error;
    } finally {
      createPending.current = false;
    }
  };

  const groupedReports = useMemo(
    () =>
      REPORT_GROUPS.map((group) => ({
        group,
        items: REPORTS.filter((item) => item.group === group),
      })),
    [],
  );

  const heading =
    activeNav === "input"
      ? "Input Data Keluarga"
      : activeNav === "laporan"
        ? "Laporan Kependudukan"
        : activeNav === "hasil"
          ? "Hasil Data Keluarga"
          : "Dashboard Kependudukan";

  const openSummaryReport = (id: number, selectedRw?: string) => {
    setReportId(id);
    setRw(selectedRw ?? lockedRw ?? "ALL");
    setRt("");
    setKb("ALL");
    setSearch("");
    if (summary) setReferenceDate(summary.reference_date);
    const targetNav: DashboardNavId = id === 0 ? "hasil" : "laporan";
    setActiveNav(targetNav);
    const path = targetNav === "laporan" ? `/dashboard/laporan?report=${id}` : pathForNav(targetNav);
    const current = `${window.location.pathname}${window.location.search}`;
    if (current !== path) window.history.pushState({}, "", path);
  };

  return (
    <div className="rdk-dashboard min-h-screen w-full overflow-x-clip antialiased">
      <DashboardNavbar
        activeId={activeNav}
        username={profile.username}
        onSelect={nav}
        onLogout={() => {
          void api
            .logout()
            .then(() => window.location.assign("/login"))
            .catch((error) => {
              if ((error as { status?: number }).status === 401) onUnauthorized();
              else
                showToast({
                  kind: "error",
                  title: error instanceof Error ? error.message : "Logout gagal",
                });
            });
        }}
      />
      <main className="mx-auto w-full max-w-[1680px] px-3 pb-28 pt-5 sm:px-5 lg:px-6">
        <header className="mb-4 flex flex-wrap items-end justify-between gap-3">
          <div>
            <h1 className="rdk-serif text-2xl font-medium text-[#B53014]">{heading}</h1>
            <p className="mt-1 text-xs text-[#633C2C]">
              {lockedRw
                ? `Cakupan akun: RW ${lockedRw}`
                : `Akun ${profile.username} · seluruh RW sesuai otorisasi server`}
            </p>
          </div>
          {activeNav !== "input" && (
            <button
              type="button"
              onClick={() => nav("input")}
              className="rounded-full bg-[#E85D24] px-4 py-2 text-xs font-semibold text-white transition hover:bg-[#D24B16] active:scale-[0.98] cursor-pointer"
            >
              Input Data KK
            </button>
          )}
        </header>

        {activeNav === "beranda" && (
          <section
            aria-label="Ringkasan dashboard"
            className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:p-5"
          >
            <div className="mb-4 flex flex-wrap items-end justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-[#4A2516]">Ringkasan penduduk</h2>
                <p className="mt-1 text-xs text-[#633C2C]">
                  Tanggal acuan {summary?.reference_date ?? referenceDate} · cakupan{" "}
                  {summary?.scope === "all"
                    ? "semua RW"
                    : summary?.scope
                      ? `RW ${summary.scope}`
                      : lockedRw
                        ? `RW ${lockedRw}`
                        : "akun"}
                </p>
              </div>
              <label className="text-[11px] font-semibold text-[#633C2C]">
                Tanggal acuan
                <input
                  type="date"
                  value={referenceDate}
                  onChange={(event) => setReferenceDate(event.target.value)}
                  className="ml-2 rounded-lg border border-[#E85D24]/25 bg-white px-2.5 py-1 text-xs text-[#4A2516]"
                />
              </label>
            </div>
            {summaryLoading && (
              <p role="status" className="rounded-xl bg-[#FFF4EA] p-4 text-sm text-[#633C2C]">
                Memuat ringkasan dari server...
              </p>
            )}
            {summaryError && (
              <div role="alert" className="rounded-xl bg-red-50 p-4 text-sm text-red-800">
                <p>Ringkasan gagal dimuat: {summaryError}</p>
                <button
                  type="button"
                  onClick={() => setSummaryRetry((value) => value + 1)}
                  className="mt-2 underline cursor-pointer"
                >
                  Coba lagi
                </button>
              </div>
            )}
            {summary && !summaryLoading && (
              <>
                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5">
                  {([
                    ["KK beranggota", summary.totals.households_with_members, 0],
                    ["Jiwa", summary.totals.persons, 0],
                    ["KK hamil", summary.totals.pregnant_households, 2],
                    ["KK disabilitas", summary.totals.disability_households, 11],
                    ["KK putus sekolah", summary.totals.dropout_households, 12],
                    ["Balita", summary.totals.toddlers, 6],
                    ["Remaja belum menikah", summary.totals.unmarried_youth, 7],
                    ["WUS 15-49", summary.totals.women_15_49, 8],
                    ["Lansia 60+", summary.totals.elderly, 9],
                  ] as const).map(([label, value, id]) => (
                    <button
                      key={label}
                      type="button"
                      onClick={() => openSummaryReport(id)}
                      className="rounded-xl border border-[#E85D24]/15 bg-white p-3 text-left transition hover:border-[#E85D24] hover:bg-[#FFF4EA] cursor-pointer"
                    >
                      <span className="block text-[11px] text-[#633C2C]">{label}</span>
                      <span className="tnum mt-1 block text-xl font-semibold text-[#B53014]">
                        {value.toLocaleString("id-ID")}
                      </span>
                      <span className="mt-1 block text-[10px] text-[#633C2C]">
                        Buka {id === 0 ? "data" : "laporan"}
                      </span>
                    </button>
                  ))}
                </div>
                {summary.per_rw && (
                  <div className="mt-5">
                    <h3 className="mb-2 text-xs font-semibold text-[#4A2516]">
                      KK beranggota dan jiwa per RW
                    </h3>
                    <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                      {Object.entries(summary.per_rw)
                        .sort(([a], [b]) => a.localeCompare(b))
                        .map(([rwKey, counts]) => {
                        const max = Math.max(
                          1,
                          ...Object.values(summary.per_rw ?? {}).flatMap((item) => [
                            item.households_with_members,
                            item.persons,
                          ]),
                        );
                        return (
                          <button
                            key={rwKey}
                            type="button"
                            onClick={() => openSummaryReport(0, rwKey)}
                            className="rounded-xl border border-[#E85D24]/15 bg-white p-3 text-left transition hover:border-[#E85D24] cursor-pointer"
                          >
                            <span className="mb-2 block text-xs font-semibold text-[#4A2516]">
                              RW {rwKey}
                            </span>
                            <span className="tnum mb-1 block text-[10px] text-[#633C2C]">
                              KK beranggota · {counts.households_with_members.toLocaleString("id-ID")}
                            </span>
                            <span className="mb-2 block h-1.5 rounded bg-[#FCE2D3]">
                              <span
                                className="block h-full rounded bg-[#E85D24]"
                                style={{
                                  width: `${Math.max(
                                    counts.households_with_members ? 2 : 0,
                                    (counts.households_with_members / max) * 100,
                                  )}%`,
                                }}
                              />
                            </span>
                            <span className="tnum mb-1 block text-[10px] text-[#633C2C]">
                              Jiwa · {counts.persons.toLocaleString("id-ID")}
                            </span>
                            <span className="block h-1.5 rounded bg-[#FCE2D3]">
                              <span
                                className="block h-full rounded bg-[#B53014]"
                                style={{
                                  width: `${Math.max(
                                    counts.persons ? 2 : 0,
                                    (counts.persons / max) * 100,
                                  )}%`,
                                }}
                              />
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}
                <p className="mt-3 text-[10px] text-[#633C2C]">
                  Kategori usia dihitung terpisah sesuai definisi laporan dan dapat tumpang tindih.
                </p>
              </>
            )}
          </section>
        )}

        {activeNav === "input" && (
          <DashboardInputView
            lockedRw={lockedRw}
            existingFamilies={[]}
            onCreateFamily={handleCreateFamily}
            onImportCommitted={() => setRefresh((value) => value + 1)}
            onUnauthorized={onUnauthorized}
          />
        )}

        {(activeNav === "hasil" || activeNav === "laporan") && (
          <div className="space-y-4">
            {activeNav === "laporan" && (
              <section
                aria-label="Pilih laporan kependudukan"
                className="rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 space-y-4"
              >
                <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
                  {groupedReports.map(({ group, items }) => (
                    <div key={group} className="space-y-2">
                      <h2 className="text-[11px] font-semibold uppercase tracking-wider text-[#633C2C]">
                        {group}
                      </h2>
                      <div className="flex flex-wrap gap-1.5">
                        {items.map((item) => {
                          const isSelected = item.id === reportId;
                          return (
                            <button
                              key={item.id}
                              type="button"
                              aria-pressed={isSelected}
                              onClick={() => setReportId(item.id)}
                              className={`rounded-full border px-3 py-1.5 text-xs transition cursor-pointer ${
                                isSelected
                                  ? "border-[#E85D24] bg-[#E85D24] font-semibold text-white"
                                  : "border-[#E85D24]/20 bg-white font-medium text-[#4A2516] hover:border-[#E85D24]/50 hover:bg-[#FFF4EA]"
                              }`}
                            >
                              {item.id}. {item.shortTitle}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  ))}
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[#E85D24]/12 pt-3">
                  <div>
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-sm font-semibold text-[#4A2516]">{title}</h3>
                      <span className="rounded-full bg-[#E85D24]/10 px-2.5 py-0.5 text-[10.5px] font-semibold text-[#B53014]">
                        Satuan baris: {report.unit}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-[#633C2C]">{report.criteria}</p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={reportId <= 0}
                      onClick={() => setReportId((v) => Math.max(0, v - 1))}
                      className="inline-flex h-8 items-center gap-1 rounded-full border border-[#E85D24]/25 bg-white px-3 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
                    >
                      <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>Laporan Sebelumnya</span>
                    </button>
                    <button
                      type="button"
                      disabled={reportId >= REPORTS.length - 1}
                      onClick={() => setReportId((v) => Math.min(REPORTS.length - 1, v + 1))}
                      className="inline-flex h-8 items-center gap-1 rounded-full border border-[#E85D24]/25 bg-white px-3 text-xs font-medium text-[#4A2516] hover:bg-[#FFF4EA] disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
                    >
                      <span>Laporan Berikutnya</span>
                      <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
              </section>
            )}

            <search>
              <section
                aria-label="Filter laporan server"
                className="grid gap-3 rounded-2xl border border-[#E85D24]/15 bg-[#FFFBF7] p-4 sm:grid-cols-2 lg:grid-cols-5"
              >
                <label className="text-[11px] font-semibold text-[#633C2C]">
                  RW
                  <select
                    value={rw}
                    disabled={Boolean(lockedRw)}
                    onChange={(event) => setRw(event.target.value)}
                    className="mt-1 block h-9 w-full rounded-lg border border-[#E85D24]/25 bg-white px-2 text-xs text-[#4A2516] disabled:bg-[#FFF4EA]"
                  >
                    <option value="ALL">Semua RW</option>
                    {RW_LIST.map((value) => (
                      <option key={value} value={value}>
                        RW {value}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="text-[11px] font-semibold text-[#633C2C]">
                  RT
                  <input
                    inputMode="numeric"
                    value={rt}
                    onChange={(event) => setRt(event.target.value.replace(/\D/g, "").slice(0, 5))}
                    placeholder="Semua RT"
                    className="mt-1 block h-9 w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 text-xs text-[#4A2516]"
                  />
                </label>
                <label className="text-[11px] font-semibold text-[#633C2C]">
                  Metode KB
                  <select
                    value={kb}
                    onChange={(event) => setKb(event.target.value)}
                    className="mt-1 block h-9 w-full rounded-lg border border-[#E85D24]/25 bg-white px-2 text-xs text-[#4A2516]"
                  >
                    <option value="ALL">Semua metode</option>
                    {BACKEND_KB_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="text-[11px] font-semibold text-[#633C2C]">
                  Cari
                  <input
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder="No. KK, nama, RT, RW, atau atribut"
                    className="mt-1 block h-9 w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 text-xs text-[#4A2516]"
                  />
                </label>
                {report.usesDate && (
                  <label className="text-[11px] font-semibold text-[#633C2C]">
                    Tanggal acuan
                    <input
                      type="date"
                      value={referenceDate}
                      onChange={(event) => setReferenceDate(event.target.value)}
                      className="mt-1 block h-9 w-full rounded-lg border border-[#E85D24]/25 bg-white px-2.5 text-xs text-[#4A2516]"
                    />
                  </label>
                )}
              </section>
            </search>

            <BackendReportTable
              refreshKey={refresh}
              slug={slug}
              title={title}
              criteria={report.criteria}
              referenceDate={referenceDate}
              usesDate={report.usesDate}
              search={search}
              rw={rw === "ALL" ? "" : rw}
              rt={rt}
              kb={kb === "ALL" ? "" : kb}
              onMutated={() => setRefresh((value) => value + 1)}
              onUnauthorized={onUnauthorized}
            />
          </div>
        )}
      </main>
    </div>
  );
}
