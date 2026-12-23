import { useEffect, useRef, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";

type ChartKey = "wilayah" | "usia" | "kb" | "remaja" | "prioritas";

interface ShowcaseItem {
  id: ChartKey;
  title: string;
  subtitle: string;
  metricLabel: string;
  metricTarget: number;
  metricUnit: string;
  summary: string;
}

const SHOWCASE_ITEMS: ShowcaseItem[] = [
  {
    id: "wilayah",
    title: "Sebaran Wilayah",
    subtitle: "4.820 KK · RW 01–12",
    metricLabel: "Total Kartu Keluarga",
    metricTarget: 4820,
    metricUnit: "KK",
    summary:
      "Sebaran 4.820 kartu keluarga di RW 01 sampai RW 12, tertinggi di RW 07 sebanyak 468 KK dan terendah di RW 06 sebanyak 342 KK.",
  },
  {
    id: "usia",
    title: "Kelompok Usia",
    subtitle: "17.640 Jiwa · 4 Rentang",
    metricLabel: "Total Penduduk Terdata",
    metricTarget: 17640,
    metricUnit: "jiwa",
    summary:
      "Distribusi penduduk menurut empat kelompok usia utama: Balita 1.034 jiwa, Remaja 1.240 jiwa, WUS/PUS 2.340 jiwa, dan Lansia 1.128 jiwa.",
  },
  {
    id: "kb",
    title: "Metode KB",
    subtitle: "3.410 KK · 8 Metode",
    metricLabel: "KK Peserta KB Aktif",
    metricTarget: 3410,
    metricUnit: "KK",
    summary:
      "Dari 4.820 KK, sebanyak 3.410 KK menggunakan salah satu dari 8 metode KB (70,7%) dan 1.410 KK tidak menggunakan KB (29,3%).",
  },
  {
    id: "remaja",
    title: "Profil Remaja",
    subtitle: "1.240 Jiwa · 10–24 th",
    metricLabel: "Remaja Belum Menikah",
    metricTarget: 1240,
    metricUnit: "jiwa",
    summary:
      "Sebaran 1.240 remaja usia 10–24 tahun belum menikah: remaja awal 471 jiwa, remaja tengah 508 jiwa, dan remaja akhir 261 jiwa.",
  },
  {
    id: "prioritas",
    title: "Prioritas Keluarga",
    subtitle: "279 KK · Pemantauan",
    metricLabel: "Total KK Terpantau",
    metricTarget: 279,
    metricUnit: "KK",
    summary:
      "Jumlah keluarga pada kategori pemantauan prioritas: Ibu Hamil 118 KK, Disabilitas 94 KK, dan Putus Sekolah 67 KK.",
  },
];

const RW_BARS = [
  { rw: "01", kk: 392, color: "#2B7A62" },
  { rw: "02", kk: 356, color: "#7B4272" },
  { rw: "03", kk: 428, color: "#E85D24" },
  { rw: "04", kk: 374, color: "#2B7A62" },
  { rw: "05", kk: 446, color: "#E85D24" },
  { rw: "06", kk: 342, color: "#7B4272" },
  { rw: "07", kk: 468, color: "#E85D24" },
  { rw: "08", kk: 412, color: "#2B7A62" },
  { rw: "09", kk: 451, color: "#E85D24" },
  { rw: "10", kk: 368, color: "#7B4272" },
  { rw: "11", kk: 398, color: "#2B7A62" },
  { rw: "12", kk: 385, color: "#2B7A62" },
];

const MAX_RW_KK = 500;

const AGE_ROWS = [
  { label: "WUS / PUS (15–49 th)", value: 2340, pct: 100, color: "#7B4272" },
  { label: "Remaja (10–24 th)", value: 1240, pct: 53, color: "#2B7A62" },
  { label: "Lansia (>= 60 th)", value: 1128, pct: 48, color: "#B53014" },
  { label: "Balita (< 5 th)", value: 1034, pct: 44, color: "#E85D24" },
];

const KB_SEGMENTS = [
  { label: "Suntik & Pil", kk: 1812, share: 0.531, color: "#E85D24" },
  { label: "IUD & Implan", kk: 1124, share: 0.33, color: "#2B7A62" },
  { label: "Kondom & lainnya", kk: 474, share: 0.139, color: "#7B4272" },
];

const REMAJA_CURVE_POINTS = [
  { age: "10", x: 16, y: 124 },
  { age: "12", x: 64, y: 98 },
  { age: "14", x: 112, y: 76 },
  { age: "16", x: 160, y: 42 },
  { age: "18", x: 208, y: 54 },
  { age: "20", x: 256, y: 86 },
  { age: "22", x: 304, y: 112 },
  { age: "24", x: 344, y: 132 },
];

const REMAJA_LINE_PATH =
  "M 16 124 C 36 116, 48 106, 64 98 C 84 88, 96 84, 112 76 C 132 66, 142 42, 160 42 C 178 42, 190 48, 208 54 C 228 62, 240 76, 256 86 C 276 98, 288 105, 304 112 C 320 119, 332 126, 344 132";
const REMAJA_AREA_PATH = `${REMAJA_LINE_PATH} L 344 164 L 16 164 Z`;

const REMAJA_BANDS = [
  { label: "10–14 th", count: 471, color: "#E85D24" },
  { label: "15–19 th", count: 508, color: "#2B7A62" },
  { label: "20–24 th", count: 261, color: "#7B4272" },
];

const PRIORITY_PILLARS = [
  { label: "Ibu Hamil", value: 118, color: "#E85D24" },
  { label: "Disabilitas", value: 94, color: "#7B4272" },
  { label: "Putus Sekolah", value: 67, color: "#B53014" },
];

function clamp01(v: number): number {
  return Math.max(0, Math.min(1, v));
}

function easeOutCubic(t: number): number {
  const c = clamp01(t);
  return 1 - (1 - c) ** 3;
}

function smoothstep(t: number): number {
  const c = clamp01(t);
  return c * c * (3 - 2 * c);
}

function ChartBody({ id, fill }: { id: ChartKey; fill: number }) {
  if (id === "wilayah") {
    return (
      <div className="flex flex-col h-full justify-end">
        <div className="relative h-[220px] sm:h-[250px] flex flex-col justify-end">
          {/* Baseline & horizontal faint reference gridlines */}
          <div aria-hidden="true" className="pointer-events-none absolute inset-0 flex flex-col justify-between pb-6">
            <div className="w-full border-t border-dashed border-[#4A2516]/12" />
            <div className="w-full border-t border-dashed border-[#4A2516]/12" />
            <div className="w-full border-t border-dashed border-[#4A2516]/12" />
            <div className="w-full border-t border-[#4A2516]/24" />
          </div>

          <div
            role="img"
            aria-label="Grafik batang sebaran kartu keluarga di RW 01 sampai RW 12"
            className="relative z-10 flex-1 grid grid-cols-12 gap-1.5 sm:gap-2 items-end pb-1"
          >
            {RW_BARS.map((bar, idx) => {
              const staggerStart = idx * 0.032;
              const localFill = easeOutCubic(clamp01((fill - staggerStart) / 0.56));
              const heightPct = (bar.kk / MAX_RW_KK) * 100;
              return (
                <div
                  key={bar.rw}
                  className="h-full flex items-end"
                >
                  <div
                    className="w-full rounded-t-[6px] origin-bottom will-change-transform"
                    style={{
                      height: `${heightPct}%`,
                      backgroundColor: bar.color,
                      opacity: 0.9,
                      transform: `scaleY(${localFill.toFixed(4)})`,
                    }}
                  />
                </div>
              );
            })}
          </div>

          <div className="grid grid-cols-12 gap-1.5 sm:gap-2 pt-2 text-center">
            {RW_BARS.map((bar) => (
              <span
                key={bar.rw}
                className="text-[10px] font-medium text-[#633C2C]/75 tabular-nums"
              >
                {bar.rw}
              </span>
            ))}
          </div>
        </div>

        <div className="mt-5 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11px] text-[#633C2C]">
          <span className="inline-flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-full bg-[#E85D24]" />
            &gt;420 KK
          </span>
          <span className="inline-flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-full bg-[#2B7A62]" />
            370–420 KK
          </span>
          <span className="inline-flex items-center gap-1.5">
            <span className="w-2 h-2 rounded-full bg-[#7B4272]" />
            &lt;370 KK
          </span>
        </div>
      </div>
    );
  }

  if (id === "usia") {
    return (
      <div
        role="img"
        aria-label="Grafik batang horizontal empat kelompok usia penduduk"
        className="flex flex-col justify-center gap-5 sm:gap-6 h-full"
      >
        {AGE_ROWS.map((row, idx) => {
          const staggerStart = idx * 0.08;
          const localFill = easeOutCubic(clamp01((fill - staggerStart) / 0.58));
          const displayVal = Math.round(row.value * localFill);
          return (
            <div key={row.label} className="space-y-2">
              <div className="flex items-baseline justify-between gap-2">
                <span className="text-[12.5px] font-medium text-[#4A2516]">
                  {row.label}
                </span>
                <span className="text-[12.5px] font-semibold text-[#4A2516] tabular-nums">
                  {displayVal.toLocaleString("id-ID")}
                </span>
              </div>
              <div className="h-3.5 w-full rounded-full bg-[#4A2516]/[0.09] overflow-hidden">
                <div
                  className="h-full rounded-full origin-left will-change-transform"
                  style={{
                    width: `${row.pct}%`,
                    backgroundColor: row.color,
                    transform: `scaleX(${localFill.toFixed(4)})`,
                  }}
                />
              </div>
            </div>
          );
        })}
      </div>
    );
  }

  if (id === "kb") {
    const r = 64;
    const circumference = 2 * Math.PI * r;
    const activeSharePct = 70.7 * fill;
    let cumulative = 0;

    return (
      <div className="flex flex-col items-center justify-center h-full gap-6">
        <div className="relative w-[176px] h-[176px] sm:w-[192px] sm:h-[192px] flex items-center justify-center">
          <svg
            viewBox="0 0 168 168"
            className="w-full h-full -rotate-90 block"
            role="img"
            aria-label="Grafik donat persentase peserta KB aktif berdasarkan metode"
          >
            <circle
              cx="84"
              cy="84"
              r={r}
              fill="none"
              stroke="rgba(74, 37, 22, 0.1)"
              strokeWidth="20"
            />
            {KB_SEGMENTS.map((seg) => {
              const segLen = seg.share * circumference;
              const drawnLen = segLen * fill;
              const dashOffset = -cumulative * circumference;
              cumulative += seg.share;

              return (
                <circle
                  key={seg.label}
                  cx="84"
                  cy="84"
                  r={r}
                  fill="none"
                  stroke={seg.color}
                  strokeWidth="20"
                  strokeDasharray={`${drawnLen.toFixed(2)} ${circumference.toFixed(2)}`}
                  strokeDashoffset={dashOffset.toFixed(2)}
                />
              );
            })}
          </svg>
          <div className="absolute inset-0 flex flex-col items-center justify-center">
            <span className="text-[28px] sm:text-[32px] font-semibold tracking-[-0.02em] text-[#4A2516] tabular-nums leading-none">
              {activeSharePct.toFixed(1).replace(".", ",")}%
            </span>
            <span className="mt-1.5 text-[11px] font-medium text-[#633C2C]/80">
              peserta aktif
            </span>
          </div>
        </div>

        <div className="w-full grid grid-cols-2 gap-x-4 gap-y-2.5 text-[11.5px]">
          {KB_SEGMENTS.map((seg) => (
            <div key={seg.label} className="flex items-center justify-between gap-2 min-w-0">
              <span className="inline-flex items-center gap-1.5 text-[#633C2C] min-w-0">
                <span
                  className="w-2 h-2 rounded-full shrink-0"
                  style={{ backgroundColor: seg.color }}
                />
                <span className="truncate">{seg.label}</span>
              </span>
              <span className="font-semibold text-[#4A2516] tabular-nums shrink-0">
                {Math.round(seg.kk * fill).toLocaleString("id-ID")}
              </span>
            </div>
          ))}
          <div className="flex items-center justify-between gap-2 min-w-0">
            <span className="inline-flex items-center gap-1.5 text-[#633C2C] min-w-0">
              <span className="w-2 h-2 rounded-full shrink-0 bg-[#4A2516]/25" />
              <span className="truncate">Non-KB</span>
            </span>
            <span className="font-semibold text-[#4A2516] tabular-nums shrink-0">
              {Math.round(1410 * fill).toLocaleString("id-ID")}
            </span>
          </div>
        </div>
      </div>
    );
  }

  if (id === "remaja") {
    const lineDraw = clamp01(fill);
    const clipWidth = 360 * lineDraw;

    return (
      <div className="flex flex-col h-full justify-end gap-5">
        <div className="w-full">
          <svg
            viewBox="0 0 360 184"
            className="w-full h-auto block overflow-visible"
            role="img"
            aria-label="Kurva distribusi usia remaja 10 sampai 24 tahun"
          >
            <defs>
              <linearGradient id="rdkRemajaArea" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#E85D24" stopOpacity="0.24" />
                <stop offset="100%" stopColor="#E85D24" stopOpacity="0" />
              </linearGradient>
              <clipPath id="rdkRemajaClip">
                <rect x="0" y="0" width={clipWidth.toFixed(1)} height="184" />
              </clipPath>
            </defs>

            {/* Horizontal baseline guides */}
            <line
              x1="16"
              y1="44"
              x2="344"
              y2="44"
              stroke="rgba(74, 37, 22, 0.12)"
              strokeDasharray="4 4"
            />
            <line
              x1="16"
              y1="104"
              x2="344"
              y2="104"
              stroke="rgba(74, 37, 22, 0.12)"
              strokeDasharray="4 4"
            />
            <line
              x1="16"
              y1="164"
              x2="344"
              y2="164"
              stroke="rgba(74, 37, 22, 0.24)"
            />

            <path
              d={REMAJA_AREA_PATH}
              fill="url(#rdkRemajaArea)"
              clipPath="url(#rdkRemajaClip)"
            />

            <path
              d={REMAJA_LINE_PATH}
              fill="none"
              stroke="#E85D24"
              strokeWidth="3"
              strokeLinecap="round"
              strokeOpacity={lineDraw > 0.02 ? 1 : 0}
              pathLength={100}
              strokeDasharray={100}
              strokeDashoffset={(100 * (1 - lineDraw)).toFixed(2)}
            />

            {REMAJA_CURVE_POINTS.map((pt, idx) => {
              const showAt = idx / Math.max(1, REMAJA_CURVE_POINTS.length - 1);
              const visible = lineDraw > 0.02 && lineDraw >= showAt * 0.94;
              return (
                <g key={pt.age}>
                  <circle
                    cx={pt.x}
                    cy={pt.y}
                    r="4"
                    fill="#FFF4EA"
                    stroke={pt.age === "16" ? "#2B7A62" : "#E85D24"}
                    strokeWidth="2.4"
                    style={{
                      opacity: visible ? 1 : 0,
                      transition: "opacity 0.2s ease-out",
                    }}
                  />
                  <text
                    x={pt.x}
                    y="180"
                    textAnchor="middle"
                    fill="#633C2C"
                    fillOpacity="0.78"
                    fontSize="10.5"
                    fontWeight="500"
                  >
                    {pt.age}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>

        <div className="grid grid-cols-3 gap-3 pt-1">
          {REMAJA_BANDS.map((band, idx) => {
            const localFill = easeOutCubic(clamp01((fill - idx * 0.12) / 0.55));
            return (
              <div key={band.label} className="border-t border-[#4A2516]/12 pt-2.5">
                <span className="flex items-center gap-1.5 text-[11px] text-[#633C2C]">
                  <span
                    className="w-2 h-2 rounded-full shrink-0"
                    style={{ backgroundColor: band.color }}
                  />
                  {band.label}
                </span>
                <span className="block mt-1 text-[17px] font-semibold text-[#4A2516] tabular-nums">
                  {Math.round(band.count * localFill)}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  const maxPriority = 135;
  return (
    <div
      role="img"
      aria-label="Grafik kolom tiga kategori keluarga prioritas"
      className="flex flex-col h-full justify-end"
    >
      <div className="relative h-[240px] sm:h-[268px] flex flex-col justify-end">
        <div aria-hidden="true" className="pointer-events-none absolute inset-0 flex flex-col justify-between pb-9">
          <div className="w-full border-t border-dashed border-[#4A2516]/12" />
          <div className="w-full border-t border-dashed border-[#4A2516]/12" />
          <div className="w-full border-t border-[#4A2516]/24" />
        </div>

        <div className="relative z-10 flex-1 grid grid-cols-3 gap-5 sm:gap-7 items-end px-2 sm:px-4">
          {PRIORITY_PILLARS.map((pillar, idx) => {
            const localFill = easeOutCubic(clamp01((fill - idx * 0.1) / 0.58));
            const heightPct = (pillar.value / maxPriority) * 100;
            return (
              <div key={pillar.label} className="h-full flex flex-col items-center justify-end gap-2">
                <span
                  className="text-[14px] sm:text-[15px] font-semibold text-[#4A2516] tabular-nums transition-opacity duration-200"
                  style={{ opacity: fill > 0.08 ? 1 : 0.35 }}
                >
                  {Math.round(pillar.value * localFill)}
                </span>
                <div className="w-full flex-1 flex items-end">
                  <div
                    className="w-full rounded-t-[12px] origin-bottom will-change-transform"
                    style={{
                      height: `${heightPct}%`,
                      backgroundColor: pillar.color,
                      transform: `scaleY(${localFill.toFixed(4)})`,
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>

        <div className="grid grid-cols-3 gap-5 sm:gap-7 pt-3 px-2 sm:px-4 text-center">
          {PRIORITY_PILLARS.map((pillar) => (
            <span
              key={pillar.label}
              className="text-[11.5px] font-medium text-[#633C2C] leading-tight"
            >
              {pillar.label}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}

export function AnalyticsPreviewSection() {
  const N = SHOWCASE_ITEMS.length;

  const runwayRef = useRef<HTMLElement | null>(null);
  const stickyFrameRef = useRef<HTMLDivElement | null>(null);

  const stageProgressRef = useRef<number>(0);
  const smoothRotaryRef = useRef<number>(0);
  const smoothFillRef = useRef<number>(0);
  const smoothFlipRef = useRef<number>(0);
  const isPeekingRef = useRef<boolean>(true);

  const [reducedMotion, setReducedMotion] = useState<boolean>(false);
  const [isPeeking, setIsPeeking] = useState<boolean>(true);
  const [isDesktop, setIsDesktop] = useState<boolean>(() =>
    typeof window !== "undefined" ? window.matchMedia("(min-width: 1024px)").matches : true,
  );

  const [activeIndex, setActiveIndex] = useState<number>(0);
  const [rotaryPos, setRotaryPos] = useState<number>(0);
  const [chartFill, setChartFill] = useState<number>(0);
  const [sideFlip, setSideFlip] = useState<number>(0);

  useEffect(() => {
    const mqMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const mqDesktop = window.matchMedia("(min-width: 1024px)");

    const syncMotion = () => {
      setReducedMotion(mqMotion.matches);
      if (mqMotion.matches) {
        isPeekingRef.current = false;
        setIsPeeking(false);
        setChartFill(1);
      }
    };

    const syncDesktop = () => {
      setIsDesktop(mqDesktop.matches);
    };

    syncMotion();
    syncDesktop();
    mqMotion.addEventListener("change", syncMotion);
    mqDesktop.addEventListener("change", syncDesktop);
    return () => {
      mqMotion.removeEventListener("change", syncMotion);
      mqDesktop.removeEventListener("change", syncDesktop);
    };
  }, []);

  // Vertical scroll listener: drives Page 2 -> Page 3 curtain fallback + 5-stage chart runway
  useEffect(() => {
    const clearFrameStyles = () => {
      const frame = stickyFrameRef.current;
      if (!frame) return;
      frame.style.transform = "";
      frame.style.borderTopLeftRadius = "";
      frame.style.borderTopRightRadius = "";
      frame.style.boxShadow = "";
    };

    if (reducedMotion) {
      clearFrameStyles();
      return;
    }

    const supportsNativeCurtain =
      typeof CSS !== "undefined" &&
      typeof CSS.supports === "function" &&
      CSS.supports(
        "(animation-timeline: view()) and (animation-range: contain) and (timeline-scope: --a)",
      );

    const onScroll = () => {
      const node = runwayRef.current;
      if (!node) return;
      const rect = node.getBoundingClientRect();
      const vh = Math.max(1, window.innerHeight);
      const pipelineSpan = vh * 2.8;
      const coverSpan = vh;
      const panStart = pipelineSpan + coverSpan;
      const scrolled = -rect.top;
      const peekProgress = clamp01(scrolled / Math.max(1, pipelineSpan));
      const cover = clamp01((scrolled - pipelineSpan) / Math.max(1, coverSpan));
      const panScrollable = Math.max(1, node.offsetHeight - vh - panStart);
      const runwayProgress = clamp01((scrolled - panStart) / panScrollable);

      stageProgressRef.current = runwayProgress * N;

      const nextPeeking = cover < 0.25;
      if (nextPeeking !== isPeekingRef.current) {
        isPeekingRef.current = nextPeeking;
        setIsPeeking(nextPeeking);
      }

      const frame = stickyFrameRef.current;
      if (!supportsNativeCurtain && frame) {
        const maxRadius = Math.min(56, Math.max(32, window.innerWidth * 0.05));
        const peekPx = 60 + peekProgress * 28;
        let scale = 1;
        let shiftY = 0;
        let radiusFactor = 0;
        let topShadow = 0;
        let bottomShadow = 0;
        let insetAlpha = 0;

        if (cover <= 0) {
          scale = 0.9;
          shiftY = vh - peekPx;
          radiusFactor = 1;
          topShadow = 0.28 + (0.3 - 0.28) * peekProgress;
          bottomShadow = 0.22 + (0.24 - 0.22) * peekProgress;
          insetAlpha = 0.72;
        } else if (cover <= 0.45) {
          const t = cover / 0.45;
          scale = 0.9 + (0.935 - 0.9) * t;
          shiftY = vh - 88 + (vh * 0.55 - 48 - (vh - 88)) * t;
          radiusFactor = 1 + (0.92 - 1) * t;
          topShadow = 0.3 + (0.24 - 0.3) * t;
          bottomShadow = 0.24 + (0.18 - 0.24) * t;
          insetAlpha = 0.72 + (0.62 - 0.72) * t;
        } else if (cover <= 0.78) {
          const t = (cover - 0.45) / 0.33;
          scale = 0.935 + (0.978 - 0.935) * t;
          shiftY = vh * 0.55 - 48 + (vh * 0.22 - 19 - (vh * 0.55 - 48)) * t;
          radiusFactor = 0.92 + (0.48 - 0.92) * t;
          topShadow = 0.24 + (0.12 - 0.24) * t;
          bottomShadow = 0.18 + (0.08 - 0.18) * t;
          insetAlpha = 0.62 + (0.35 - 0.62) * t;
        } else {
          const t = (cover - 0.78) / 0.22;
          scale = 0.978 + (1 - 0.978) * t;
          shiftY = (vh * 0.22 - 19) * (1 - t);
          radiusFactor = 0.48 * (1 - t);
          topShadow = 0.12 * (1 - t);
          bottomShadow = 0.08 * (1 - t);
          insetAlpha = 0.35 * (1 - t);
        }

        const radius = maxRadius * radiusFactor;
        frame.style.transform =
          cover >= 1
            ? "none"
            : `translate3d(0, ${shiftY.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`;
        frame.style.borderTopLeftRadius = `${radius.toFixed(1)}px`;
        frame.style.borderTopRightRadius = `${radius.toFixed(1)}px`;
        frame.style.boxShadow =
          cover >= 1
            ? "none"
            : `0 -24px 64px rgba(58, 27, 14, ${topShadow.toFixed(3)}), 0 16px 48px rgba(58, 27, 14, ${bottomShadow.toFixed(3)}), inset 0 1px 0 rgba(255, 255, 255, ${insetAlpha.toFixed(3)})`;
      }
    };

    window.addEventListener("scroll", onScroll, { passive: true });
    onScroll();
    return () => {
      window.removeEventListener("scroll", onScroll);
      clearFrameStyles();
    };
  }, [reducedMotion, N]);

  // 60fps inertial loop: snaps rotary dial cleanly & animates chart from empty -> full per slot
  useEffect(() => {
    if (reducedMotion) return;

    let rafId = 0;
    let lastTime = performance.now();
    let lastCommittedIdx = 0;
    let lastCommittedRotary = 0;
    let lastCommittedFill = 0;
    let lastCommittedFlip = 0;

    const tick = (now: number) => {
      const dt = Math.min(0.05, (now - lastTime) / 1000);
      lastTime = now;

      const rawStage = Math.max(0, Math.min(N - 0.0001, stageProgressRef.current));
      const idx = Math.min(N - 1, Math.floor(rawStage));
      const localT = rawStage - idx;

      // Keep item centered cleanly while its chart fills, spin smoothly into the next slot
      const targetRotary =
        idx === 0 ? 0 : idx - 1 + easeOutCubic(clamp01(localT / (idx === 3 ? 0.3 : 0.24)));

      // Single scroll-scrubbed Left -> Right swap only when entering item 3 (Profil Remaja & Prioritas)
      const targetFlip =
        idx < 3 ? 0 : idx === 3 ? smoothstep(clamp01(localT / 0.3)) : 1;

      // Chart starts empty (0) on arrival, draws to full real chart (1), then holds cleanly
      const targetFill =
        idx === 0
          ? easeOutCubic(clamp01((localT - 0.05) / 0.52))
          : idx === 3
            ? easeOutCubic(clamp01((localT - 0.24) / 0.48))
            : easeOutCubic(clamp01((localT - 0.14) / 0.52));

      const rotaryEase = 1 - Math.exp(-8.5 * dt);
      const fillEase = 1 - Math.exp(-7.2 * dt);
      const flipEase = 1 - Math.exp(-9.5 * dt);

      smoothRotaryRef.current += (targetRotary - smoothRotaryRef.current) * rotaryEase;
      if (Math.abs(targetRotary - smoothRotaryRef.current) < 0.002) {
        smoothRotaryRef.current = targetRotary;
      }

      smoothFlipRef.current += (targetFlip - smoothFlipRef.current) * flipEase;
      if (targetFlip >= 0.999 && smoothFlipRef.current > 0.996) {
        smoothFlipRef.current = 1;
      } else if (targetFlip <= 0.001 && smoothFlipRef.current < 0.004) {
        smoothFlipRef.current = 0;
      }

      if (Math.abs(targetFill - smoothFillRef.current) > 0.45 && targetFill < smoothFillRef.current) {
        // Reset cleanly toward empty when switching into a fresh chart slot
        smoothFillRef.current = targetFill;
      } else {
        smoothFillRef.current += (targetFill - smoothFillRef.current) * fillEase;
      }
      if (targetFill >= 0.999 && smoothFillRef.current > 0.995) {
        smoothFillRef.current = 1;
      } else if (targetFill <= 0.001 && smoothFillRef.current < 0.005) {
        smoothFillRef.current = 0;
      }

      if (idx !== lastCommittedIdx) {
        lastCommittedIdx = idx;
        setActiveIndex(idx);
      }

      if (Math.abs(smoothRotaryRef.current - lastCommittedRotary) > 0.0008) {
        lastCommittedRotary = smoothRotaryRef.current;
        setRotaryPos(smoothRotaryRef.current);
      }

      if (Math.abs(smoothFillRef.current - lastCommittedFill) > 0.002) {
        lastCommittedFill = smoothFillRef.current;
        setChartFill(clamp01(smoothFillRef.current));
      }

      if (Math.abs(smoothFlipRef.current - lastCommittedFlip) > 0.001) {
        lastCommittedFlip = smoothFlipRef.current;
        setSideFlip(clamp01(smoothFlipRef.current));
      }

      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [reducedMotion, N]);

  const jumpToItem = (idx: number) => {
    const clampedIdx = Math.max(0, Math.min(N - 1, idx));
    if (reducedMotion) {
      setActiveIndex(clampedIdx);
      setRotaryPos(clampedIdx);
      setChartFill(1);
      return;
    }

    const el = runwayRef.current;
    if (!el) return;
    const vh = Math.max(1, window.innerHeight);
    const panStart = vh * 3.8;
    const panScrollable = Math.max(1, el.offsetHeight - vh - panStart);
    const targetStage = clampedIdx + 0.72;
    const targetRatio = clamp01(targetStage / N);
    const docTop = el.getBoundingClientRect().top + window.scrollY;

    window.scrollTo({
      top: docTop + panStart + panScrollable * targetRatio,
      behavior: "smooth",
    });
  };

  const handleDialKeyDown = (e: React.KeyboardEvent, idx: number) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      jumpToItem((idx + 1) % N);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      jumpToItem((idx - 1 + N) % N);
    }
  };

  const activeItem = SHOWCASE_ITEMS[activeIndex] ?? SHOWCASE_ITEMS[0];
  const effectiveFlip = isDesktop ? (reducedMotion ? (activeIndex >= 3 ? 1 : 0) : sideFlip) : 0;
  const dialOnLeft = effectiveFlip >= 0.5;
  const dialOpacity =
    effectiveFlip < 0.5
      ? 1 - smoothstep(effectiveFlip / 0.42)
      : smoothstep((effectiveFlip - 0.58) / 0.42);
  const dialShiftX = effectiveFlip < 0.5 ? -effectiveFlip * 36 : (1 - effectiveFlip) * 36;
  const cardTranslatePct = effectiveFlip * 100;
  const cardTranslateGapRem = effectiveFlip * 3.5;

  const effectiveFill = reducedMotion ? 1 : chartFill;
  const effectiveRotary = reducedMotion ? activeIndex : rotaryPos;

  const displayedMetric = Math.round(activeItem.metricTarget * effectiveFill);

  const radius = isDesktop ? 360 : 280;
  const stepDeg = isDesktop ? 15.5 : 13.5;

  return (
    <section
      id="pratinjau-analitik"
      ref={runwayRef}
      aria-label="Pratinjau grafik kependudukan Rumah Data"
      className={
        reducedMotion
          ? "rdk-curtain-scope relative z-[10] -mt-[100dvh] min-h-dvh w-full bg-[var(--rdk-canvas)] py-16 text-[#4A2516] flex items-center"
          : "rdk-curtain-scope relative z-[10] -mt-[480dvh] h-[900dvh] w-full pointer-events-none text-[#4A2516]"
      }
    >
      {!reducedMotion && (
        <div
          aria-hidden="true"
          className="rdk-curtain-sentinel pointer-events-none absolute inset-x-0 top-0 h-[480dvh]"
        />
      )}

      <div
        ref={stickyFrameRef}
        onClick={() => {
          if (!reducedMotion && isPeeking) {
            jumpToItem(0);
          }
        }}
        className={
          reducedMotion
            ? "w-full flex items-center justify-center"
            : `rdk-curtain-frame pointer-events-auto sticky top-0 h-dvh w-full bg-[var(--rdk-canvas)] flex flex-col items-center justify-center overflow-hidden ${
                isPeeking ? "cursor-pointer" : ""
              }`
        }
      >
        {/* Minimal subtle handle mark visible while peeking over Page 2 */}
        {!reducedMotion && (
          <div
            aria-hidden="true"
            className="absolute top-3.5 left-1/2 -translate-x-1/2 w-11 h-1 rounded-full bg-[#B53014]/20 pointer-events-none transition-opacity duration-300"
            style={{ opacity: isPeeking ? 1 : 0 }}
          />
        )}

        {/* Open-canvas Rotary Chart Showcase (Scroll-scrubbed single Left -> Right transition) */}
        <div className="relative w-full max-w-[1080px] mx-auto px-6 sm:px-10 md:px-12 grid grid-cols-1 lg:grid-cols-2 gap-8 lg:gap-14 items-center">
          {/* CHART CARD (Stays Left for 0–2, glides smoothly via scroll into Right for 3–4) */}
          <div
            className="w-full flex justify-center lg:col-start-1 lg:row-start-1 z-20 will-change-transform"
            style={
              isDesktop
                ? {
                    transform: `translate3d(calc(${cardTranslatePct.toFixed(2)}% + ${cardTranslateGapRem.toFixed(3)}rem), 0, 0)`,
                  }
                : undefined
            }
          >
            <figure className="m-0 relative w-full max-w-[440px] h-[360px] sm:h-[400px] lg:h-[450px] p-2 sm:p-4 lg:p-2 flex flex-col justify-between">
              <div
                key={`header-${activeItem.id}`}
                className="rdk-card-inner-fade flex items-end justify-between gap-4 pb-4 border-b border-[#4A2516]/12"
              >
                <div className="min-w-0">
                  <span className="block text-[11.5px] font-medium text-[#633C2C]/80 tracking-[0.01em] truncate">
                    {activeItem.metricLabel}
                  </span>
                  <div className="mt-1 flex items-baseline gap-1.5">
                    <span className="rdk-serif text-[32px] sm:text-[38px] font-medium text-[#B53014] leading-none tracking-[-0.02em] lining-nums tabular-nums">
                      {displayedMetric.toLocaleString("id-ID")}
                    </span>
                    <span className="text-[13px] font-medium text-[#633C2C]">
                      {activeItem.metricUnit}
                    </span>
                  </div>
                </div>
              </div>

              <div
                key={`chart-${activeItem.id}`}
                className="rdk-card-inner-fade flex-1 pt-5 min-h-0"
              >
                <ChartBody id={activeItem.id} fill={effectiveFill} />
              </div>

              <figcaption className="visually-hidden">{activeItem.summary}</figcaption>
            </figure>
          </div>

          {/* CURVED ROTARY TEXT DIAL (Follows scroll-scrubbed cross-fade when card moves to Right) */}
          <div
            className={`relative w-full max-w-[440px] justify-self-center lg:justify-self-stretch lg:max-w-none h-[230px] sm:h-[260px] lg:h-[490px] lg:row-start-1 z-10 overflow-hidden select-none will-change-[transform,opacity] ${
              dialOnLeft ? "lg:col-start-1" : "lg:col-start-2"
            }`}
            style={
              isDesktop
                ? {
                    opacity: dialOpacity.toFixed(3),
                    transform: `translate3d(${dialShiftX.toFixed(2)}px, 0, 0)`,
                  }
                : undefined
            }
          >
            <div
              aria-hidden="true"
              className="rdk-rotary-fade-top pointer-events-none absolute inset-x-0 top-0 h-14 lg:h-20 z-20"
            />
            <div
              aria-hidden="true"
              className="rdk-rotary-fade-bottom pointer-events-none absolute inset-x-0 bottom-0 h-14 lg:h-20 z-20"
            />

            <div className="relative w-full h-full">
              {SHOWCASE_ITEMS.map((item, idx) => {
                let delta = (((idx - effectiveRotary) % N) + N) % N;
                if (delta > N / 2) delta -= N;

                const absDelta = Math.abs(delta);
                if (absDelta > 2.6) return null;

                const deg = delta * stepDeg;
                const rad = (deg * Math.PI) / 180;
                const rawArcX = radius * (Math.cos(rad) - 1);
                const arcX = dialOnLeft ? -rawArcX : rawArcX;
                const arcY = radius * Math.sin(rad);
                const rotDeg = dialOnLeft ? -deg : deg;

                const isCenter = idx === activeIndex && absDelta < 0.45;
                const opacity = Math.max(0.12, 1 - absDelta * 0.36);
                const scale = Math.max(0.84, 1 - absDelta * 0.06);

                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={isCenter}
                    onClick={(e) => {
                      e.stopPropagation();
                      jumpToItem(idx);
                    }}
                    onKeyDown={(e) => handleDialKeyDown(e, idx)}
                    className={`group absolute top-1/2 whitespace-nowrap cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[#E85D24] rounded-md will-change-transform ${
                      dialOnLeft ? "right-4 sm:right-6 text-right" : "left-6 sm:left-8 lg:left-6 text-left"
                    }`}
                    style={{
                      transformOrigin: dialOnLeft ? "right center" : "left center",
                      transform: `translate3d(${arcX.toFixed(2)}px, ${arcY.toFixed(
                        2,
                      )}px, 0) translateY(-50%) rotate(${rotDeg.toFixed(2)}deg) scale(${scale.toFixed(
                        3,
                      )})`,
                      opacity: opacity.toFixed(3),
                      zIndex: isCenter ? 15 : Math.round(10 - absDelta * 3),
                    }}
                  >
                    <div
                      className={`flex items-start gap-2.5 ${
                        dialOnLeft ? "flex-row-reverse" : "flex-row"
                      }`}
                    >
                      <span
                        className={`mt-1.5 transition-all duration-300 ${
                          isCenter
                            ? "opacity-100 translate-x-0 text-[#E85D24]"
                            : dialOnLeft
                              ? "opacity-0 translate-x-2 text-[#633C2C]"
                              : "opacity-0 -translate-x-2 text-[#633C2C]"
                        }`}
                      >
                        {dialOnLeft ? (
                          <ChevronLeft className="w-5 h-5" strokeWidth={2.2} />
                        ) : (
                          <ChevronRight className="w-5 h-5" strokeWidth={2.2} />
                        )}
                      </span>

                      <div>
                        <span
                          className={`rdk-serif block text-[25px] sm:text-[31px] lg:text-[34px] xl:text-[38px] font-medium leading-[1.12] tracking-[-0.015em] transition-colors duration-200 ${
                            isCenter
                              ? "text-[#B53014]"
                              : "text-[#633C2C]/65 group-hover:text-[#E85D24]"
                          }`}
                        >
                          {item.title}
                        </span>

                        <span
                          className={`block text-[12.5px] font-medium tracking-[0.005em] tabular-nums transition-all duration-300 overflow-hidden ${
                            isCenter
                              ? "max-h-7 opacity-100 mt-1 text-[#633C2C]"
                              : "max-h-0 opacity-0 mt-0"
                          }`}
                        >
                          {item.subtitle}
                        </span>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
