import { useEffect, useRef, useState } from "react";
import { ArrowRight, Play } from "lucide-react";

import bgImageSrc from "../assets/landing-piknik.jpg";
import logoRdkSrc from "../assets/logo-rdk.png";
import { AnalyticsPreviewSection } from "../components/AnalyticsPreviewSection";
import { LandingFooter } from "../components/LandingFooter";
import type { FooterTarget } from "../components/LandingFooter";
import { LandingSections } from "../components/LandingSections";
import { MobileNavbar } from "../components/MobileNavbar";
import type { MobileNavTabId } from "../components/MobileNavbar";
import { PipelineSection } from "../components/PipelineSection";

type NavItem = "Beranda" | "Alur" | "Statistik" | "Tentang";

const NAV_ITEMS: NavItem[] = ["Beranda", "Alur", "Statistik", "Tentang"];

function RumahDataLogoMark({ className = "h-9 sm:h-11 w-auto" }: { className?: string }) {
  return (
    <img
      src={logoRdkSrc}
      alt=""
      width={760}
      height={497}
      decoding="async"
      className={`${className} object-contain shrink-0`}
    />
  );
}

export function LandingPage() {
  const [activeNav, setActiveNav] = useState<NavItem>("Beranda");
  const [activeMobileTab, setActiveMobileTab] = useState<MobileNavTabId>("beranda");
  const [tentangActive, setTentangActive] = useState(false);
  const [isLoaded, setIsLoaded] = useState(false);

  const parallaxTarget = useRef({ x: 0, y: 0 });
  const parallaxCurrent = useRef({ x: 0, y: 0 });
  const bgLayerRef = useRef<HTMLDivElement | null>(null);
  const sunLayerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const heroSectionRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const t = window.setTimeout(() => setIsLoaded(true), 60);
    return () => window.clearTimeout(t);
  }, []);

  useEffect(() => {
    const mediaQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    if (mediaQuery.matches) {
      return;
    }

    let rafId = 0;
    const canvas = canvasRef.current;
    const ctx = canvas ? canvas.getContext("2d") : null;

    const motes = Array.from({ length: 24 }, (_, i) => ({
      x: 0.35 + Math.random() * 0.62,
      y: 0.12 + Math.random() * 0.78,
      r: 1.1 + Math.random() * 2.1,
      vx: -0.00005 - Math.random() * 0.00008,
      vy: -0.00003 - Math.random() * 0.00006,
      alpha: 0.18 + Math.random() * 0.34,
      phase: i * 0.9,
      tint:
        i % 3 === 0
          ? "232, 93, 36"
          : i % 3 === 1
            ? "255, 226, 178"
            : "255, 255, 255",
    }));

    const resize = () => {
      if (!canvas) return;
      const hero = heroSectionRef.current;
      canvas.width = hero ? hero.clientWidth : window.innerWidth;
      canvas.height = hero ? hero.clientHeight : window.innerHeight;
    };
    resize();
    window.addEventListener("resize", resize);

    const handlePointerMove = (e: PointerEvent) => {
      const nx = (e.clientX / window.innerWidth - 0.5) * 2;
      const ny = (e.clientY / window.innerHeight - 0.5) * 2;
      parallaxTarget.current = { x: nx, y: ny };
    };
    window.addEventListener("pointermove", handlePointerMove, { passive: true });

    let time = 0;
    const animate = () => {
      time += 0.016;
      parallaxCurrent.current.x +=
        (parallaxTarget.current.x - parallaxCurrent.current.x) * 0.05;
      parallaxCurrent.current.y +=
        (parallaxTarget.current.y - parallaxCurrent.current.y) * 0.05;

      const px = parallaxCurrent.current.x;
      const py = parallaxCurrent.current.y;

      if (bgLayerRef.current) {
        bgLayerRef.current.style.transform = `translate3d(${(-px * 7).toFixed(2)}px, ${(-py * 4.5).toFixed(2)}px, 0) scale(1.03)`;
      }
      if (sunLayerRef.current) {
        sunLayerRef.current.style.transform = `translate3d(${(-px * 12).toFixed(2)}px, ${(-py * 7).toFixed(2)}px, 0)`;
      }

      if (ctx && canvas) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        for (const m of motes) {
          m.x += m.vx + Math.sin(time * 0.65 + m.phase) * 0.00004;
          m.y += m.vy;
          if (m.x < 0.05 || m.y < 0.08) {
            m.x = 0.42 + Math.random() * 0.56;
            m.y = 0.85 + Math.random() * 0.12;
          }
          const pulse = 0.6 + 0.4 * Math.sin(time * 1.4 + m.phase);
          ctx.beginPath();
          ctx.arc(m.x * canvas.width, m.y * canvas.height, m.r, 0, Math.PI * 2);
          ctx.fillStyle = `rgba(${m.tint}, ${(m.alpha * pulse).toFixed(3)})`;
          ctx.fill();
        }
      }

      rafId = window.requestAnimationFrame(animate);
    };
    rafId = window.requestAnimationFrame(animate);

    return () => {
      window.cancelAnimationFrame(rafId);
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", handlePointerMove);
    };
  }, []);

  // Keep desktop underline & mobile dock active pill aligned with visible section while scrolling
  useEffect(() => {
    const syncActiveOnScroll = () => {
      const y = window.scrollY;
      const vh = Math.max(1, window.innerHeight);

      const tentangEl = document.getElementById("tentang");
      const alurEl = document.getElementById("halaman-kedua");
      const analyticsEl = document.getElementById("pratinjau-analitik");

      const topOf = (el: HTMLElement | null) =>
        el ? el.getBoundingClientRect().top + y : Number.POSITIVE_INFINITY;

      const probe = y + vh * 0.35;
      const analyticsOpenTop = analyticsEl ? topOf(analyticsEl) + vh * 3.8 : Number.POSITIVE_INFINITY;

      if (probe >= topOf(tentangEl)) {
        setActiveNav("Tentang");
        setTentangActive(true);
      } else if (probe >= analyticsOpenTop) {
        setActiveNav("Statistik");
        setActiveMobileTab("statistik");
        setTentangActive(false);
      } else if (probe >= topOf(alurEl)) {
        setActiveNav("Alur");
        setActiveMobileTab("alur");
        setTentangActive(false);
      } else {
        setActiveNav("Beranda");
        setActiveMobileTab("beranda");
        setTentangActive(false);
      }
    };

    window.addEventListener("scroll", syncActiveOnScroll, { passive: true });
    syncActiveOnScroll();
    return () => window.removeEventListener("scroll", syncActiveOnScroll);
  }, []);

  const scrollToTarget = (target: FooterTarget) => {
    const rm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const behavior: ScrollBehavior = rm ? "auto" : "smooth";

    if (target === "beranda") {
      setActiveNav("Beranda");
      setActiveMobileTab("beranda");
      setTentangActive(false);
      window.scrollTo({ top: 0, behavior });
      return;
    }

    if (target === "alur") {
      setActiveNav("Alur");
      setActiveMobileTab("alur");
      setTentangActive(false);
      document.getElementById("halaman-kedua")?.scrollIntoView({ behavior, block: "start" });
      return;
    }

    if (target === "statistik" || target === "usia") {
      setActiveNav("Statistik");
      setActiveMobileTab("statistik");
      setTentangActive(false);
      const section = document.getElementById("pratinjau-analitik");
      if (!section) return;
      const vh = Math.max(1, window.innerHeight);
      const panStart = vh * 3.8;
      const panScrollable = Math.max(1, section.offsetHeight - vh - panStart);
      const docTop = section.getBoundingClientRect().top + window.scrollY;
      const slotCenter = target === "usia" ? 1.72 : 0.72;
      window.scrollTo({
        top: rm ? docTop : docTop + panStart + panScrollable * (slotCenter / 5),
        behavior,
      });
      return;
    }

    if (target === "tentang") {
      setActiveNav("Tentang");
      setTentangActive(true);
      document.getElementById("tentang")?.scrollIntoView({ behavior, block: "start" });
    }
  };

  const handleNavClick = (item: NavItem) => {
    if (item === "Beranda") scrollToTarget("beranda");
    else if (item === "Alur") scrollToTarget("alur");
    else if (item === "Statistik") scrollToTarget("statistik");
    else if (item === "Tentang") scrollToTarget("tentang");
  };

  return (
    <div className="rdk-root relative w-full overflow-x-clip text-[#4A2516]">
      <header className="absolute top-0 inset-x-0 z-30">
        <div
          className={`w-full max-w-[1440px] mx-auto px-6 sm:px-10 md:px-12 lg:px-16 pt-5 md:pt-7 flex items-center justify-between rdk-nav-reveal ${
            isLoaded ? "is-visible" : ""
          }`}
        >
          <button
            type="button"
            onClick={() => scrollToTarget("beranda")}
            className="flex items-center group focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[#E85D24] rounded-lg cursor-pointer"
            aria-label="Beranda Rumah DataKu Kelurahan Cipamokolan"
          >
            <RumahDataLogoMark className="h-9 sm:h-11 w-auto transition-transform duration-300 group-hover:scale-105" />
          </button>

          <nav
            className="hidden md:flex items-center gap-7 lg:gap-10"
            aria-label="Navigasi Utama"
          >
            {NAV_ITEMS.map((item) => {
              const isActive = activeNav === item;
              return (
                <button
                  key={item}
                  type="button"
                  onClick={() => handleNavClick(item)}
                  className={`group relative py-1 text-[13px] tracking-[0.005em] transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[#E85D24] rounded-sm cursor-pointer ${
                    isActive
                      ? "text-[#B53014] font-medium"
                      : "text-[#6A3D2B] hover:text-[#B53014] font-normal"
                  }`}
                >
                  {item}
                  <span
                    className={`absolute left-0 right-0 -bottom-1.5 h-[1.5px] rounded-full transition-all duration-300 ease-out origin-left ${
                      isActive
                        ? "bg-[#B53014] opacity-100 scale-x-100"
                        : "bg-[#E85D24] opacity-0 scale-x-0 group-hover:opacity-100 group-hover:scale-x-100"
                    }`}
                  />
                </button>
              );
            })}
          </nav>

          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => scrollToTarget("statistik")}
              className="group inline-flex items-center gap-2 bg-[#E85D24] hover:bg-[#D24B16] text-white text-[12.5px] font-medium px-4 sm:px-5 py-2.5 rounded-full border border-[#B53014]/15 shadow-[0_8px_24px_rgba(232,93,36,0.28)] transition-all duration-200 hover:-translate-y-[1px] active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#B53014] cursor-pointer"
            >
              <span>Lihat Grafik</span>
              <ArrowRight
                className="w-3.5 h-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                strokeWidth={1.9}
              />
            </button>
          </div>
        </div>
      </header>

      <main>
        <section
          id="beranda"
          ref={heroSectionRef}
          aria-label="Beranda RumahData"
          className="relative isolate w-full min-h-dvh overflow-hidden flex flex-col justify-between pt-14 md:pt-16 select-none"
        >
          <div className="absolute inset-0 z-0 overflow-hidden pointer-events-none">
            <div
              ref={bgLayerRef}
              className="absolute inset-0 will-change-transform transition-opacity duration-900"
              style={{ transform: "scale(1.03)", opacity: isLoaded ? 1 : 0.9 }}
            >
              <img
                src={bgImageSrc}
                alt="Ilustrasi gouache tiga remaja berpiknik hangat di taman menjelang senja"
                width={1344}
                height={756}
                fetchPriority="high"
                className="w-full h-full object-cover object-[68%_center] sm:object-center"
              />
            </div>

            <div
              ref={sunLayerRef}
              className="absolute inset-0 will-change-transform mix-blend-soft-light animate-sun-breathe"
              style={{
                background:
                  "radial-gradient(ellipse 46% 38% at 24% 26%, rgba(255, 225, 185, 0.65), transparent 72%), radial-gradient(ellipse 40% 35% at 74% 48%, rgba(232, 93, 36, 0.25), transparent 70%)",
              }}
            />

            <div
              className="absolute inset-y-0 left-0 w-full md:w-[46%] lg:w-[40%]"
              style={{
                background:
                  "linear-gradient(90deg, rgba(255, 244, 234, 0.68) 0%, rgba(255, 244, 234, 0.28) 60%, rgba(255, 244, 234, 0) 100%)",
              }}
            />

            <canvas
              ref={canvasRef}
              className="absolute inset-0 w-full h-full"
              aria-hidden="true"
            />

            <div className="rdk-hero-bottom-fade absolute inset-x-0 bottom-0" aria-hidden="true" />
          </div>

          <div className="relative z-10 flex-1 w-full max-w-[1440px] mx-auto px-6 sm:px-10 md:px-12 lg:px-16 flex flex-col justify-center py-6 md:py-8">
            <div className="max-w-[440px] md:ml-[5%] lg:ml-[6.5%] -mt-6">
              <h1
                className={`rdk-serif text-[42px] sm:text-[52px] md:text-[58px] lg:text-[64px] font-medium leading-[1.07] tracking-[-0.015em] rdk-reveal ${
                  isLoaded ? "is-visible" : ""
                }`}
                style={{ transitionDelay: "130ms" }}
              >
                <span className="block text-[#B53014]">Rumah Data</span>
                <span className="block rdk-orange-text">Keluarga</span>
                <span className="block text-[#B53014]">Cipamokolan</span>
              </h1>

              <div
                className={`mt-7 sm:mt-8 flex flex-wrap items-center gap-4 rdk-reveal ${
                  isLoaded ? "is-visible" : ""
                }`}
                style={{ transitionDelay: "250ms" }}
              >
                <button
                  type="button"
                  onClick={() => scrollToTarget("alur")}
                  className="group inline-flex items-center gap-2.5 bg-[#E85D24] hover:bg-[#D24B16] text-white text-[12.5px] sm:text-[13px] font-medium px-5 sm:px-6 py-3 rounded-full border border-[#B53014]/15 shadow-[0_10px_28px_rgba(232,93,36,0.28)] transition-all duration-200 hover:-translate-y-[1.5px] active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#B53014] cursor-pointer"
                >
                  <Play className="w-3 h-3 fill-white text-white" />
                  <span>Lihat Alur</span>
                </button>

                <button
                  type="button"
                  onClick={() => scrollToTarget("statistik")}
                  className="group inline-flex items-center gap-2 bg-[#FFFBF7]/82 hover:bg-[#FFFBF7] backdrop-blur-md border border-[#E85D24]/25 py-2.5 px-4 rounded-full text-[#B53014] hover:text-[#E85D24] shadow-[0_6px_18px_rgba(181,48,20,0.1)] transition-all active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] cursor-pointer"
                >
                  <span className="text-[12.5px] sm:text-[13px] font-medium tracking-[0.005em]">
                    Pratinjau Grafik
                  </span>
                  <ArrowRight
                    className="w-3.5 h-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                    strokeWidth={1.9}
                  />
                </button>
              </div>
            </div>
          </div>

          <div className="relative z-10 h-6" aria-hidden="true" />
        </section>

        <PipelineSection />

        <AnalyticsPreviewSection />

        <LandingSections />
      </main>

      <LandingFooter onNavigate={scrollToTarget} />

      <MobileNavbar
        activeTab={activeMobileTab}
        onChangeTab={(tab) => scrollToTarget(tab)}
        onTentangClick={() => scrollToTarget("tentang")}
        tentangActive={tentangActive}
      />
    </div>
  );
}
