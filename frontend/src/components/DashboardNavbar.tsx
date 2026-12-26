import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Home, LogOut } from "lucide-react";

import logoRdkSrc from "../assets/logo-rdk.png";

export type DashboardNavId = "beranda" | "input" | "hasil" | "laporan";

interface NavItem {
  id: DashboardNavId;
  label: string;
  mobileLabel: string;
}

const NAV_ITEMS: NavItem[] = [
  { id: "beranda", label: "Dashboard", mobileLabel: "Dashboard" },
  { id: "input", label: "Input Data", mobileLabel: "Input" },
  { id: "hasil", label: "Hasil Data", mobileLabel: "Data" },
  { id: "laporan", label: "Laporan", mobileLabel: "Laporan" },
];

export interface DashboardNavbarProps {
  activeId: DashboardNavId;
  username: string;
  onSelect: (id: DashboardNavId) => void;
  onLogout: () => void;
}

export function DashboardNavbar({
  activeId,
  username,
  onSelect,
  onLogout,
}: DashboardNavbarProps) {
  const [logoutModalOpen, setLogoutModalOpen] = useState(false);

  const navListRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Record<DashboardNavId, HTMLButtonElement | null>>({
    beranda: null,
    input: null,
    hasil: null,
    laporan: null,
  });
  const [pillStyle, setPillStyle] = useState<{ left: number; width: number; ready: boolean }>({
    left: 0,
    width: 0,
    ready: false,
  });

  const updatePillPosition = () => {
    const activeEl = itemRefs.current[activeId];
    if (!activeEl) return;
    setPillStyle({
      left: activeEl.offsetLeft,
      width: activeEl.offsetWidth,
      ready: true,
    });
  };

  useLayoutEffect(() => {
    updatePillPosition();
  }, [activeId]);

  useEffect(() => {
    const handleResize = () => updatePillPosition();
    window.addEventListener("resize", handleResize);
    const t = window.setTimeout(updatePillPosition, 120);
    let cancelled = false;
    document.fonts?.ready.then(() => {
      if (!cancelled) updatePillPosition();
    });
    return () => {
      cancelled = true;
      window.removeEventListener("resize", handleResize);
      window.clearTimeout(t);
    };
  }, [activeId]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setLogoutModalOpen(false);
      }
    };
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, []);

  const handleConfirmLogout = () => {
    setLogoutModalOpen(false);
    onLogout();
  };

  return (
    <>
      {/* TOP BAR: Open canvas header — Logo | Center Nav Pill | Username -> Keluar Morph Pill */}
      <header className="relative z-40 w-full max-w-[1680px] mx-auto px-3 sm:px-5 lg:px-6 pt-4 pb-1 md:pt-5 md:pb-2">
        <nav
          aria-label="Navigasi utama RumahData"
          className="grid grid-cols-[1fr_auto] items-center gap-3 md:grid-cols-[1fr_auto_1fr]"
        >
          {/* LEFT: Official RDK Logo */}
          <div className="flex items-center justify-self-start">
            <button
              type="button"
              onClick={() => onSelect("beranda")}
              aria-label="Dashboard Rumah DataKu Kelurahan Cipamokolan"
              className="flex shrink-0 items-center rounded-lg transition hover:opacity-85 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[#E85D24]"
            >
              <img
                src={logoRdkSrc}
                alt=""
                width={760}
                height={497}
                decoding="async"
                className="h-9 md:h-10 w-auto object-contain"
              />
            </button>
          </div>

          {/* CENTER: Contained Nav Pill (Desktop & Tablet) */}
          <div
            className="hidden items-center justify-self-center rounded-full bg-[#F3E4D6]/90 p-1 ring-1 ring-inset ring-[#4A2516]/[0.06] md:flex"
          >
            <div
              ref={navListRef}
              className="relative flex items-center gap-0.5"
              role="tablist"
              aria-label="Menu halaman"
              onKeyDown={(event) => {
                if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
                event.preventDefault();
                const tabs = Array.from(navListRef.current?.querySelectorAll<HTMLButtonElement>('[role="tab"]') ?? []);
                const activeIndex = tabs.indexOf(document.activeElement as HTMLButtonElement);
                const nextIndex = (activeIndex + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length;
                tabs[nextIndex]?.focus();
              }}
            >
              <span
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 h-9 -translate-y-1/2 rounded-full bg-[#FFFBF7] shadow-[0_1px_4px_rgba(74,37,22,0.09)] ring-1 ring-inset ring-[#E85D24]/12 transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none"
                style={{
                  left: pillStyle.left,
                  width: pillStyle.width,
                  opacity: pillStyle.ready ? 1 : 0,
                }}
              />

              {NAV_ITEMS.map((item) => {
                const isActive = item.id === activeId;
                return (
                  <button
                    key={item.id}
                    ref={(el) => {
                      itemRefs.current[item.id] = el;
                    }}
                    type="button"
                    role="tab"
                    aria-selected={isActive}
                    onClick={() => onSelect(item.id)}
                    className={`relative z-10 flex h-9 items-center whitespace-nowrap rounded-full px-4 text-[13px] transition-colors duration-200 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                      isActive
                        ? "font-semibold text-[#B53014]"
                        : "font-medium text-[#6A3D2B] hover:text-[#4A2516]"
                    }`}
                  >
                    {item.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* RIGHT: Solid high-contrast pill showing username directly (morphs into Keluar on hover/focus) */}
          <div className="flex items-center justify-self-end">
            <button
              type="button"
              onClick={() => setLogoutModalOpen(true)}
              aria-label={`Masuk sebagai ${username}. Klik untuk keluar`}
              title="Keluar dari akun"
              className="rdk-account-button group relative inline-grid h-10 min-w-[136px] max-w-[calc(100vw-1.5rem)] place-items-center overflow-hidden rounded-full bg-[#4A2516] text-[#FFFBF7] shadow-[0_4px_14px_rgba(74,37,22,0.14)] transition-[background-color,box-shadow,transform] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] hover:-translate-y-[1px] hover:shadow-[0_8px_22px_rgba(232,93,36,0.28)] focus-visible:shadow-[0_8px_22px_rgba(232,93,36,0.28)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] active:scale-[0.97] motion-reduce:transition-none motion-reduce:translate-y-0 motion-reduce:scale-100 cursor-pointer"
            >
              <span
                aria-hidden="true"
                style={{
                  background: "linear-gradient(95deg, #F06D2F 0%, #E85D24 55%, #D14716 100%)",
                }}
                className="pointer-events-none absolute inset-0 rounded-full opacity-0 transition-opacity duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:opacity-100 group-focus-visible:opacity-100 motion-reduce:transition-none"
              />

              <span
                aria-hidden="true"
                className="rdk-account-username relative z-10 col-start-1 row-start-1 inline-flex max-w-[calc(100vw-3rem)] items-center gap-2 truncate px-3 text-[13px] font-medium text-[#FFFBF7] transition-[opacity,translate] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:translate-x-2 group-hover:opacity-0 group-focus-visible:translate-x-2 group-focus-visible:opacity-0 motion-reduce:transition-none motion-reduce:translate-x-0 sm:max-w-[196px]"
              >
                <span className="truncate">{username}</span>
                <LogOut className="h-3.5 w-3.5 shrink-0" strokeWidth={1.9} />
              </span>

              <span
                aria-hidden="true"
                className="rdk-account-label relative z-10 col-start-1 row-start-1 inline-flex -translate-x-2 items-center justify-center gap-1.5 px-5 text-[13px] font-medium text-white opacity-0 transition-[opacity,translate] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] group-hover:translate-x-0 group-hover:opacity-100 group-focus-visible:translate-x-0 group-focus-visible:opacity-100 motion-reduce:transition-none motion-reduce:translate-x-0"
              >
                <span>Keluar</span>
                <LogOut
                  className="h-3.5 w-3.5"
                  strokeWidth={1.9}
                />
              </span>
            </button>
          </div>
        </nav>
      </header>

      {/* MOBILE FLOATING BLURRED BOTTOM DOCK */}
      <div className="pointer-events-none fixed bottom-[calc(1.25rem+env(safe-area-inset-bottom))] left-1/2 z-50 flex w-full max-w-[340px] -translate-x-1/2 justify-center px-3 md:hidden">
        <nav
          aria-label="Navigasi dashboard mobile"
          className="pointer-events-auto flex w-fit max-w-full select-none items-center justify-between gap-1.5 rounded-[28px] border border-[#FFF4EA]/14 bg-[#24110A]/90 p-2 shadow-[0_18px_48px_rgba(31,15,9,0.52),inset_0_1px_0_rgba(255,244,234,0.08)] backdrop-blur-xl"
        >
          <button
            type="button"
            onClick={() => onSelect("beranda")}
            aria-label="Dashboard"
            aria-current={activeId === "beranda" ? "page" : undefined}
            className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-full transition-all duration-200 active:scale-95 motion-reduce:transition-none cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
              activeId === "beranda"
                ? "bg-[#E85D24] text-[#FFFBF7]"
                : "bg-[#FFF4EA]/10 text-[#E6CFC0] hover:bg-[#FFF4EA]/16 hover:text-[#FFF4EA]"
            }`}
          >
            <Home className="h-[18px] w-[18px]" strokeWidth={1.85} />
          </button>

          <div className="flex items-center gap-0.5">
            {NAV_ITEMS.filter((item) => item.id !== "beranda").map((item) => {
              const isActive = activeId === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelect(item.id)}
                  aria-current={isActive ? "page" : undefined}
                  className={`inline-flex h-10 items-center whitespace-nowrap rounded-full px-3.5 text-[13px] font-medium transition-colors duration-200 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                    isActive
                      ? "bg-[#FFF4EA]/14 text-[#FFFBF7]"
                      : "text-[#E6CFC0]/82 hover:text-[#FFFBF7]"
                  }`}
                >
                  {item.mobileLabel}
                </button>
              );
            })}
          </div>
        </nav>
      </div>

      {/* CONFIRM LOGOUT MODAL */}
      {logoutModalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-[#3A1B0E]/40 p-4 backdrop-blur-sm"
          onClick={(e) => {
            if (e.target === e.currentTarget) setLogoutModalOpen(false);
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="logout-title"
            className="w-full max-w-sm rounded-[24px] border border-[#E85D24]/20 bg-[#FFFBF7] p-6 shadow-[0_28px_70px_rgba(74,37,22,0.22)]"
          >
            <h2
              id="logout-title"
              className="rdk-serif text-[23px] font-medium leading-snug tracking-[-0.01em] text-[#B53014]"
            >
              Keluar dari RumahData?
            </h2>
            <p className="mt-2 text-[13.5px] leading-relaxed text-[#633C2C]">
              Sesi akun <span className="font-semibold text-[#4A2516]">{username}</span> akan
              diakhiri dan Anda akan diarahkan kembali ke halaman masuk.
            </p>

            <div className="mt-6 flex items-center justify-end gap-2.5">
              <button
                type="button"
                onClick={() => setLogoutModalOpen(false)}
                className="h-10 rounded-full border border-[#E85D24]/25 bg-white px-4 text-[12.5px] font-medium text-[#633C2C] transition hover:text-[#4A2516] cursor-pointer"
              >
                Batal
              </button>
              <button
                type="button"
                onClick={handleConfirmLogout}
                className="inline-flex h-10 items-center gap-1.5 rounded-full bg-[#E85D24] px-5 text-[12.5px] font-medium text-white shadow-[0_10px_24px_rgba(232,93,36,0.26)] transition hover:bg-[#D24B16] active:scale-[0.97] cursor-pointer"
              >
                <LogOut className="h-3.5 w-3.5" strokeWidth={1.85} />
                <span>Ya, Keluar</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
