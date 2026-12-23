import type { ComponentType } from "react";
import { BarChart3, Home, Info, Layers } from "lucide-react";

export type MobileNavTabId = "beranda" | "alur" | "statistik";

interface MobileNavItem {
  id: MobileNavTabId;
  label: string;
  icon: ComponentType<{ className?: string; strokeWidth?: number }>;
}

const MOBILE_NAV_ITEMS: MobileNavItem[] = [
  { id: "beranda", label: "Beranda", icon: Home },
  { id: "alur", label: "Alur", icon: Layers },
  { id: "statistik", label: "Statistik", icon: BarChart3 },
];

export interface MobileNavbarProps {
  activeTab: MobileNavTabId;
  onChangeTab: (tab: MobileNavTabId) => void;
  onTentangClick: () => void;
  tentangActive?: boolean;
}

export function MobileNavbar({
  activeTab,
  onChangeTab,
  onTentangClick,
  tentangActive = false,
}: MobileNavbarProps) {
  const activeIndex = Math.max(
    0,
    MOBILE_NAV_ITEMS.findIndex((item) => item.id === activeTab),
  );

  return (
    <div className="md:hidden fixed bottom-4 inset-x-0 z-40 flex flex-col items-center px-4 pb-[env(safe-area-inset-bottom)] pointer-events-none">
      <nav
        aria-label="Navigasi utama mobile"
        className="pointer-events-auto inline-flex items-center p-[6px] rounded-[18px] bg-[#24110A]/94 backdrop-blur-md border border-[#FFF4EA]/14 shadow-[0_14px_36px_rgba(31,15,9,0.45),inset_0_1px_0_rgba(255,244,234,0.08)] select-none"
      >
        <div className="relative grid grid-cols-3 items-center">
          {/* Sliding Active Background Pill */}
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-0 left-0 w-[56px] h-[52px] rounded-[12px] bg-[#E85D24] border border-[#FFF4EA]/15 shadow-[inset_0_1px_0_rgba(255,255,255,0.22)] transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none"
            style={{
              transform: `translate3d(${activeIndex * 100}%, 0, 0)`,
              opacity: tentangActive ? 0.35 : 1,
            }}
          />

          {MOBILE_NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = item.id === activeTab && !tentangActive;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onChangeTab(item.id)}
                aria-label={item.label}
                aria-current={isActive ? "page" : undefined}
                className="group relative z-10 w-[56px] h-[52px] rounded-[12px] flex items-center justify-center transition-transform duration-150 active:scale-90 motion-reduce:transition-none cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#FFF4EA]"
              >
                <span
                  role="tooltip"
                  className="pointer-events-none absolute bottom-full left-1/2 -translate-x-1/2 mb-3 px-2.5 py-1 rounded-[8px] bg-[#1F0F09] border border-[#FFF4EA]/16 text-[11px] font-medium text-[#FFF4EA] whitespace-nowrap shadow-[0_8px_20px_rgba(31,15,9,0.5)] opacity-0 translate-y-1.5 scale-95 transition-all duration-150 group-hover:opacity-100 group-hover:translate-y-0 group-hover:scale-100 group-focus-visible:opacity-100 group-focus-visible:translate-y-0 group-focus-visible:scale-100"
                >
                  {item.label}
                  <span
                    aria-hidden="true"
                    className="absolute top-full left-1/2 -translate-x-1/2 -mt-[4.5px] w-2 h-2 rotate-45 bg-[#1F0F09] border-r border-b border-[#FFF4EA]/16"
                  />
                </span>
                <Icon
                  className={`w-[21px] h-[21px] transition-colors duration-200 ${
                    isActive
                      ? "text-[#FFFBF7]"
                      : "text-[#E6CFC0]/72 group-hover:text-[#FFF4EA]"
                  }`}
                  strokeWidth={1.85}
                />
              </button>
            );
          })}
        </div>

        <div
          aria-hidden="true"
          className="w-px h-7 bg-[#FFF4EA]/14 mx-1.5 shrink-0"
        />

        <button
          type="button"
          onClick={onTentangClick}
          aria-label="Tentang"
          aria-current={tentangActive ? "page" : undefined}
          className={`group relative w-[56px] h-[52px] rounded-[12px] flex items-center justify-center transition-all duration-200 active:scale-90 motion-reduce:transition-none cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#FFF4EA] ${
            tentangActive
              ? "bg-[#E85D24] text-[#FFFBF7] border border-[#FFF4EA]/15"
              : "text-[#E6CFC0]/72 hover:text-[#FFF4EA]"
          }`}
        >
          <span
            role="tooltip"
            className="pointer-events-none absolute bottom-full left-1/2 -translate-x-1/2 mb-3 px-2.5 py-1 rounded-[8px] bg-[#1F0F09] border border-[#FFF4EA]/16 text-[11px] font-medium text-[#FFF4EA] whitespace-nowrap shadow-[0_8px_20px_rgba(31,15,9,0.5)] opacity-0 translate-y-1.5 scale-95 transition-all duration-150 group-hover:opacity-100 group-hover:translate-y-0 group-hover:scale-100 group-focus-visible:opacity-100 group-focus-visible:translate-y-0 group-focus-visible:scale-100"
          >
            Tentang
            <span
              aria-hidden="true"
              className="absolute top-full left-1/2 -translate-x-1/2 -mt-[4.5px] w-2 h-2 rotate-45 bg-[#1F0F09] border-r border-b border-[#FFF4EA]/16"
            />
          </span>
          <Info className="w-[21px] h-[21px]" strokeWidth={1.85} />
        </button>
      </nav>
    </div>
  );
}
