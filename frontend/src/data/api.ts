export interface SessionProfile {
  uid: number;
  username: string;
  role: string;
  csrf_token: string;
  remember_me: boolean;
  expires_at: string | null;
}

export interface ApiError extends Error {
  status: number;
  code: string;
  retryAfter?: string | null;
}

export interface FamilyMemberSummary {
  id: number;
  name: string;
  status: string;
  dob: string;
  gender: string;
  disability: string;
  pendidikan: string;
  menikah: string;
  pekerjaan: string;
}

export interface FamilyReportItem {
  id: number;
  kk: string;
  head: string;
  rt: string;
  rw: string;
  kb: string;
  status_hamil: boolean;
  members?: FamilyMemberSummary[];
}

export interface PersonReportItem {
  id: number;
  name: string;
  dob: string;
  gender: string;
  disability: string;
  pendidikan: string;
  status: string;
  menikah: string;
  rw: string;
  rt: string;
}

export interface ReportResponse<T> {
  report: string;
  scope: string;
  reference_date?: string;
  page: number;
  page_size: number;
  filtered_total: number;
  summary: { unit: string; total: number; per_rw?: Record<string, number>; per_kb?: Record<string, number>; tanpa_kb?: number };
  data: T[];
}

export interface DashboardTotals {
  households_with_members: number;
  persons: number;
  pregnant_households: number;
  disability_households: number;
  dropout_households: number;
  toddlers: number;
  unmarried_youth: number;
  women_15_49: number;
  elderly: number;
}

export interface DashboardSummary {
  scope: string;
  reference_date: string;
  totals: DashboardTotals;
  per_rw?: Record<string, { households_with_members: number; persons: number }>;
}

export interface FamilyDetail {
  family: { id: number; kk: string; address: string; rt: string; rw: string; kb: string; status_hamil: boolean; disability: boolean; putus_sekolah: boolean; updated_at: string };
  members: Array<{ id: number; family_id: string; name: string; nik: string; dob: string; gender: string; disability: string; pendidikan: string; status: string; menikah: string; pekerjaan: string }>;
}

export interface ImportFamilyPreview {
  kk: string;
  rw: string;
  rt: string;
  address: string;
  kb: string;
  status_hamil: boolean;
  disability: boolean;
  putus_sekolah: boolean;
}

export interface ImportMemberPreview {
  family_id: string;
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

export interface ImportPreviewResponse {
  committed: boolean;
  member_count: number;
  family: ImportFamilyPreview;
  members: ImportMemberPreview[];
}

export class ApiClient {
  private profile: SessionProfile | null = null;

  async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const headers = new Headers(init.headers);
    if (init.body && !(init.body instanceof FormData) && !headers.has("content-type")) headers.set("content-type", "application/json");
    if (this.profile && init.method && !["GET", "HEAD", "OPTIONS"].includes(init.method.toUpperCase())) {
      headers.set("x-csrf-token", this.profile.csrf_token);
    }
    let response: Response;
    try {
      response = await fetch(`/api${path}`, { ...init, headers, credentials: "include" });
    } catch {
      throw Object.assign(new Error("Tidak dapat terhubung ke server."), { status: 0, code: "network_error" }) as ApiError;
    }
    if (response.status === 204) return undefined as T;
    if (!response.ok) {
      let payload: { error?: string; message?: string } = {};
      try { payload = await response.json() as typeof payload; } catch { /* non-JSON Axum extractor response */ }
      const error = Object.assign(new Error(payload.message ?? payload.error ?? `Permintaan gagal (${response.status}).`), {
        status: response.status,
        code: payload.error ?? "request_failed",
        retryAfter: response.headers.get("retry-after"),
      }) as ApiError;
      throw error;
    }
    return await response.json() as T;
  }

  async login(username: string, password: string, rememberMe = false): Promise<SessionProfile> {
    const profile = await this.request<SessionProfile>("/auth/login", { method: "POST", body: JSON.stringify({ username, password, remember_me: rememberMe }) });
    this.profile = profile;
    return profile;
  }

  async me(): Promise<SessionProfile> {
    const profile = await this.request<SessionProfile>("/auth/me");
    this.profile = profile;
    return profile;
  }

  async logout(): Promise<void> {
    await this.request<void>("/auth/logout", { method: "POST" });
    this.profile = null;
  }

  async download(path: string, signal?: AbortSignal): Promise<{ blob: Blob; filename: string }> {
    const response = await fetch(`/api${path}`, { credentials: "include", signal });
    if (!response.ok) {
      let payload: { error?: string; message?: string } = {};
      try { payload = await response.json() as typeof payload; } catch { /* non-JSON response */ }
      throw Object.assign(new Error(payload.message ?? payload.error ?? `Permintaan gagal (${response.status}).`), { status: response.status, code: payload.error ?? "request_failed" }) as ApiError;
    }
    const filename = response.headers.get("content-disposition")?.match(/filename="?([^";]+)"?/)?.[1] ?? "laporan.xlsx";
    return { blob: await response.blob(), filename };
  }

  clearSession() { this.profile = null; }
}

export const api = new ApiClient();

export const REPORT_SLUGS = ["all-data", "pus", "ibu-hamil", "balita", "remaja", "lansia", "kelompok-balita", "kelompok-remaja", "kelompok-usia-subur", "kelompok-usia-lansia", "kelompok-kb", "keluarga-disabilitas", "keluarga-putus-sekolah"] as const;
