import { useEffect, useRef, useState } from "react";
import { ChevronUp, Home } from "lucide-react";

export type MobileNavSectionId =
  | "beranda"
  | "alur"
  | "statistik"
  | "usia"
  | "kb"
  | "remaja"
  | "prioritas";

type DropdownKey = "grafik";

interface SubMenuItem {
  id: MobileNavSectionId;
  label: string;
}

const GRAFIK_ITEMS: SubMenuItem[] = [
  { id: "statistik", label: "Sebaran Wilayah" },
  { id: "usia", label: "Kelompok Usia" },
  { id: "kb", label: "Metode KB" },
  { id: "remaja", label: "Profil Remaja" },
  { id: "prioritas", label: "Prioritas Keluarga" },
];

export interface MobileNavbarProps {
  activeSection: MobileNavSectionId;
  onSelectSection: (section: MobileNavSectionId) => void;
}

export function MobileNavbar({
  activeSection,
  onSelectSection,
}: MobileNavbarProps) {
  const [openMenu, setOpenMenu] = useState<DropdownKey | null>(null);
  const [activeIndex, setActiveIndex] = useState<number>(0);
  const navRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpenMenu(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (!openMenu) return;
    const onPointerDown = (e: PointerEvent) => {
      if (navRef.current && !navRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [openMenu]);

  const handleToggleGrafik = () => {
    if (openMenu === "grafik") {
      setOpenMenu(null);
      return;
    }
    const currentIdx = GRAFIK_ITEMS.findIndex((item) => item.id === activeSection);
    setActiveIndex(currentIdx >= 0 ? currentIdx : 0);
    setOpenMenu("grafik");
  };

  const handleSelectDirect = (section: MobileNavSectionId) => {
    onSelectSection(section);
    setOpenMenu(null);
  };

  const isGrafikActive = GRAFIK_ITEMS.some((item) => item.id === activeSection);

  return (
    <div className="md:hidden">
      {/* Subtle Page Backdrop Blur When Drop-Up Menu Is Open */}
      <div
        aria-hidden="true"
        onClick={() => setOpenMenu(null)}
        className={`fixed inset-0 z-40 bg-[#1F0F09]/35 backdrop-blur-[6px] transition-all duration-300 motion-reduce:transition-none ${
          openMenu
            ? "opacity-100 pointer-events-auto"
            : "opacity-0 pointer-events-none"
        }`}
      />

      {/* Fixed Floating Bottom Pill Container */}
      <div className="fixed bottom-[calc(1.25rem+env(safe-area-inset-bottom))] left-1/2 -translate-x-1/2 z-50 px-4 w-full max-w-[360px] flex justify-center pointer-events-none">
        <div
          ref={navRef}
          className="pointer-events-auto w-fit min-w-[296px] max-w-full rounded-[28px] bg-[#24110A]/90 backdrop-blur-xl border border-[#FFF4EA]/14 shadow-[0_18px_48px_rgba(31,15,9,0.52),inset_0_1px_0_rgba(255,244,234,0.08)] overflow-hidden transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none"
        >
          {/* Expandable Drop-Up Panel (Inside Unified Pill) */}
          <div
            className={`grid transition-[grid-template-rows,opacity] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none ${
              openMenu
                ? "grid-rows-[1fr] opacity-100"
                : "grid-rows-[0fr] opacity-0 pointer-events-none"
            }`}
          >
            <div className="overflow-hidden">
              {openMenu === "grafik" && (
                <div className="p-3 pb-2 border-b border-[#FFF4EA]/10">
                  <div className="relative flex flex-col w-full">
                    <span
                      aria-hidden="true"
                      className="pointer-events-none absolute left-0 top-0 w-full h-10 rounded-[12px] bg-[#3E2014] border border-[#FFF4EA]/8 transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none"
                      style={{
                        transform: `translate3d(0, ${activeIndex * 44}px, 0)`,
                      }}
                    />

                    {GRAFIK_ITEMS.map((item, idx) => {
                      const isHighlighted = idx === activeIndex;
                      const isCurrent = activeSection === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onMouseEnter={() => setActiveIndex(idx)}
                          onFocus={() => setActiveIndex(idx)}
                          onClick={() => handleSelectDirect(item.id)}
                          aria-current={isCurrent ? "page" : undefined}
                          className={`relative z-10 h-10 px-3.5 mb-1 last:mb-0 rounded-[12px] flex items-center justify-between gap-4 text-left text-[13.5px] font-medium transition-colors duration-200 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                            isHighlighted || isCurrent
                              ? "text-[#FFFBF7]"
                              : "text-[#E6CFC0]/72 hover:text-[#FFF4EA]"
                          }`}
                        >
                          <span>{item.label}</span>
                          {isCurrent && (
                            <span className="w-1.5 h-1.5 rounded-full bg-[#E85D24] shrink-0" />
                          )}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Main Bottom Navigation Row */}
          <nav
            aria-label="Navigasi utama mobile"
            className="flex items-center justify-between gap-2 p-2 select-none"
          >
            {/* Circular Home Button */}
            <button
              type="button"
              onClick={() => handleSelectDirect("beranda")}
              aria-label="Beranda"
              aria-current={activeSection === "beranda" && !openMenu ? "page" : undefined}
              className={`w-10 h-10 rounded-full flex items-center justify-center shrink-0 transition-all duration-200 active:scale-95 motion-reduce:transition-none cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                activeSection === "beranda" && !openMenu
                  ? "bg-[#E85D24] text-[#FFFBF7]"
                  : "bg-[#FFF4EA]/10 text-[#E6CFC0] hover:bg-[#FFF4EA]/16 hover:text-[#FFF4EA]"
              }`}
            >
              <Home className="w-[18px] h-[18px]" strokeWidth={1.85} />
            </button>

            <div className="flex items-center gap-1">
              {/* Direct Alur Button */}
              <button
                type="button"
                onClick={() => handleSelectDirect("alur")}
                aria-current={activeSection === "alur" && !openMenu ? "page" : undefined}
                className={`h-10 px-3 rounded-full inline-flex items-center text-[13.5px] font-medium whitespace-nowrap transition-colors duration-200 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                  openMenu !== null
                    ? "text-[#E6CFC0]/45 hover:text-[#E6CFC0]/85"
                    : activeSection === "alur"
                      ? "bg-[#FFF4EA]/12 text-[#FFFBF7]"
                      : "text-[#E6CFC0]/82 hover:text-[#FFFBF7]"
                }`}
              >
                Alur
              </button>

              {/* Drop-Up Trigger: Grafik */}
              <button
                type="button"
                aria-expanded={openMenu === "grafik"}
                onClick={handleToggleGrafik}
                className={`h-10 px-3 rounded-full inline-flex items-center gap-1.5 text-[13.5px] font-medium whitespace-nowrap transition-colors duration-200 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                  openMenu === "grafik" || isGrafikActive
                    ? "text-[#FFFBF7] bg-[#FFF4EA]/12"
                    : "text-[#E6CFC0]/82 hover:text-[#FFFBF7]"
                }`}
              >
                <span>Grafik</span>
                <ChevronUp
                  className={`w-3.5 h-3.5 transition-transform duration-200 ease-[cubic-bezier(0.4,0,0.2,1)] motion-reduce:transition-none ${
                    openMenu === "grafik"
                      ? "rotate-180 text-[#FFFBF7]"
                      : "rotate-0 text-[#E6CFC0]/65"
                  }`}
                  strokeWidth={2}
                />
              </button>

              {/* Direct Login Link */}
              <a
                href="/login"
                className={`h-10 px-3.5 rounded-full inline-flex items-center text-[13px] font-semibold whitespace-nowrap transition-all duration-200 active:scale-95 motion-reduce:transition-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
                  openMenu !== null
                    ? "bg-[#FFF4EA]/55 text-[#24110A]"
                    : "bg-[#FFF4EA] hover:bg-[#FFFBF7] text-[#24110A]"
                }`}
              >
                Login
              </a>
            </div>
          </nav>
        </div>
      </div>
    </div>
  );
}
