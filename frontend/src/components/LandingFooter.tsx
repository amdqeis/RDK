import { ArrowUpRight } from "lucide-react";

import logoRdkSrc from "../assets/logo-rdk.png";

export type FooterTarget = "beranda" | "alur" | "statistik" | "usia" | "tentang";

interface LandingFooterProps {
  onNavigate: (target: FooterTarget) => void;
}

export function LandingFooter({ onNavigate }: LandingFooterProps) {
  return (
    <footer className="relative z-[10] w-full bg-[#1F0F09] text-[#FFF4EA] overflow-x-clip pb-[calc(5.25rem+env(safe-area-inset-bottom))] md:pb-0">
      <div className="max-w-[1440px] mx-auto px-6 sm:px-10 md:px-12 lg:px-16 pt-16 sm:pt-20">
        {/* Top Row: Brand Identity Left + Bordered 3-Column Grid Right */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-12 lg:gap-10 items-stretch">
          <div className="lg:col-span-4 flex flex-col justify-between gap-10 lg:gap-0">
            <div>
              <button
                type="button"
                onClick={() => onNavigate("beranda")}
                className="inline-flex items-center gap-3 group focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[#E85D24] rounded-xl cursor-pointer"
              >
                <span className="w-10 h-10 rounded-[11px] bg-[#FFF4EA] flex items-center justify-center p-1 shadow-[0_6px_18px_rgba(18,8,4,0.35)] transition-transform duration-200 group-hover:scale-105">
                  <img
                    src={logoRdkSrc}
                    alt=""
                    width={760}
                    height={497}
                    loading="lazy"
                    decoding="async"
                    className="w-full h-full object-contain"
                  />
                </span>
                <span className="text-[16px] font-semibold tracking-[-0.015em] text-[#FFF4EA]">
                  Rumah DataKu
                </span>
              </button>

              <p className="mt-7 text-[20px] sm:text-[22px] font-medium leading-[1.3] tracking-[-0.015em] text-[#FFF4EA] max-w-[300px]">
                Pendataan keluarga yang rapi untuk RW 01–12
              </p>
            </div>

            <p className="text-[12.5px] text-[#E6CFC0]/72">
              Kelurahan Cipamokolan · Kota Bandung
            </p>
          </div>

          <div className="lg:col-span-8">
            <nav
              aria-label="Navigasi footer"
              className="border border-[#FFF4EA]/14 grid grid-cols-1 sm:grid-cols-3 divide-y sm:divide-y-0 sm:divide-x divide-[#FFF4EA]/14"
            >
              {/* Column 1 */}
              <div className="px-7 py-8 sm:px-8 sm:py-9">
                <h2 className="text-[13.5px] font-semibold text-[#FFF4EA] tracking-[-0.005em]">
                  Data &amp; Fitur
                </h2>
                <ul className="mt-5 space-y-2.5 text-[13.5px]">
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("alur")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Alur pendataan
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("statistik")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      13 laporan data
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("usia")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Distribusi usia
                    </button>
                  </li>
                </ul>
              </div>

              {/* Column 2 */}
              <div className="px-7 py-8 sm:px-8 sm:py-9">
                <h2 className="text-[13.5px] font-semibold text-[#FFF4EA] tracking-[-0.005em]">
                  Navigasi
                </h2>
                <ul className="mt-5 space-y-2.5 text-[13.5px]">
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("beranda")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Beranda
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("statistik")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Statistik grafik
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("tentang")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Tentang RDK
                    </button>
                  </li>
                </ul>
              </div>

              {/* Column 3 */}
              <div className="px-7 py-8 sm:px-8 sm:py-9">
                <h2 className="text-[13.5px] font-semibold text-[#FFF4EA] tracking-[-0.005em]">
                  Layanan
                </h2>
                <ul className="mt-5 space-y-2.5 text-[13.5px]">
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("alur")}
                      className="min-h-[28px] inline-flex items-center gap-1 text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      <span>Validasi &amp; Excel</span>
                      <ArrowUpRight className="w-3.5 h-3.5 opacity-75" strokeWidth={1.8} />
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("statistik")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Rekap RW 01–12
                    </button>
                  </li>
                  <li>
                    <button
                      type="button"
                      onClick={() => onNavigate("tentang")}
                      className="min-h-[28px] inline-flex items-center text-[#E6CFC0]/80 hover:text-[#F07336] transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] rounded-sm"
                    >
                      Privasi data
                    </button>
                  </li>
                </ul>
              </div>
            </nav>
          </div>
        </div>

        {/* Bottom Architectural Wordmark (Edge-to-edge subtle watermark) */}
        <div
          aria-hidden="true"
          className="mt-16 sm:mt-20 pb-5 sm:pb-7 select-none pointer-events-none flex justify-center overflow-hidden"
        >
          <span className="font-extrabold uppercase leading-[0.82] tracking-[-0.04em] text-[#FFF4EA]/[0.06] whitespace-nowrap text-[clamp(2.85rem,14.4vw,13.2rem)]">
            RUMAHDATA
          </span>
        </div>
      </div>
    </footer>
  );
}
