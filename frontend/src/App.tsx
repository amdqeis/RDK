import { useEffect, useState } from "react";
import { DashboardPage } from "./pages/DashboardPage";
import { LandingPage } from "./pages/LandingPage";
import { LoginPage } from "./pages/LoginPage";
import { ToastProvider } from "./components/ToastProvider";
import { api } from "./data/api";
import type { SessionProfile } from "./data/api";
import { applyPageSeo } from "./seo";

const DEFAULT_DESCRIPTION =
  "Platform pengelolaan data keluarga dan analitik kependudukan RW 01–12 Kelurahan Cipamokolan, Kota Bandung. Rekapitulasi KK, penduduk, dan program KB terintegrasi.";

function isDashboardRoute(pathname: string): boolean {
  return pathname === "/dashboard" || pathname.startsWith("/dashboard/");
}

function isLoginRoute(pathname: string): boolean {
  return pathname === "/login" || pathname.startsWith("/login/");
}

function resolveLegacyRedirect(pathname: string): string | null {
  const normalized = pathname !== "/" ? pathname.replace(/\/+$/, "") : "/";
  if (normalized === "/hasil-data" || normalized === "/page/0") return "/dashboard/hasil";
  if (normalized === "/input-data" || normalized === "/manual-input") return "/dashboard/input";
  if (normalized === "/excel-upload") return "/dashboard/input?tab=excel";
  if (normalized === "/logout") return "/login";
  const pageMatch = normalized.match(/^\/page\/([1-9]|1[0-2])$/);
  if (pageMatch) return `/dashboard/laporan?report=${pageMatch[1]}`;
  return null;
}

function normalizeLegacyPath(): string {
  const target = resolveLegacyRedirect(window.location.pathname);
  if (target) {
    window.history.replaceState({}, "", target);
    return window.location.pathname;
  }
  return window.location.pathname;
}

export function App() {
  const [pathname, setPathname] = useState<string>(() => normalizeLegacyPath());
  const [profile, setProfile] = useState<SessionProfile | null>(null);
  const [authReady, setAuthReady] = useState(false);
  const [authError, setAuthError] = useState<string | null>(null);

  useEffect(() => {
    const onPopState = () => setPathname(normalizeLegacyPath());
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  useEffect(() => {
    if (isLoginRoute(pathname)) {
      applyPageSeo({
        title: "Masuk — RumahData Cipamokolan",
        description: DEFAULT_DESCRIPTION,
        canonicalPath: "/login",
        robots: "noindex, follow",
      });
    } else if (isDashboardRoute(pathname)) {
      applyPageSeo({
        title: "Dashboard — RumahData Cipamokolan",
        description: DEFAULT_DESCRIPTION,
        canonicalPath: "/dashboard",
        robots: "noindex, nofollow",
      });
    } else {
      applyPageSeo({
        title: "RumahData — Rumah Data Keluarga Kelurahan Cipamokolan",
        description: DEFAULT_DESCRIPTION,
        canonicalPath: "/",
        robots: "index, follow",
      });
    }
  }, [pathname]);

  useEffect(() => {
    let active = true;
    if (!isDashboardRoute(pathname)) {
      setAuthReady(true);
      return () => { active = false; };
    }
    setAuthReady(false);
    setAuthError(null);
    void api.me().then((next) => {
      if (active) setProfile(next);
    }).catch((error: { status?: number }) => {
      api.clearSession();
      if (active) {
        setProfile(null);
        if (error.status === 401) window.location.replace("/login");
        else setAuthError("Sesi tidak dapat diperiksa. Periksa koneksi backend lalu muat ulang halaman.");
      }
    }).finally(() => { if (active) setAuthReady(true); });
    return () => { active = false; };
  }, [pathname]);

  return (
    <ToastProvider>
      {isLoginRoute(pathname) ? <LoginPage /> : isDashboardRoute(pathname) ? (authReady && profile ? <DashboardPage profile={profile} /> : <div className="min-h-screen bg-[#FFF4EA] p-8 text-[#4A2516]" role="status">{authError ?? "Memeriksa sesi…"}</div>) : <LandingPage />}
    </ToastProvider>
  );
}

export default App;
