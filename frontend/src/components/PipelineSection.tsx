import { useEffect, useRef, useState } from "react";
import type { ComponentType, RefObject } from "react";
import {
  BarChart3,
  Check,
  ClipboardList,
  Download,
  FilePlus2,
  FileSpreadsheet,
  FolderSearch,
  LogIn,
  ShieldCheck,
} from "lucide-react";

type NodeStatus = "idle" | "running" | "done";

interface PipelineMotionState {
  progress: number;
  isScrolling: boolean;
}

function clamp01(v: number): number {
  return Math.max(0, Math.min(1, v));
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * clamp01(t);
}

function shortestAngleDiff(from: number, to: number): number {
  return ((((to - from) % 360) + 540) % 360) - 180;
}

function useCometGlow(
  isRunning: boolean,
  stageStart: number,
  stageEnd: number,
  motionRef: RefObject<PipelineMotionState>,
) {
  const cometRef = useRef<HTMLDivElement | null>(null);
  const isHoveredRef = useRef<boolean>(false);
  const angleRef = useRef<number>(270);

  useEffect(() => {
    if (!isRunning) return;

    const span = Math.max(0.001, stageEnd - stageStart);
    const initialLocalP = clamp01((motionRef.current.progress - stageStart) / span);
    angleRef.current = 270 + initialLocalP * 180;

    if (cometRef.current) {
      cometRef.current.style.transform = `translate(-50%, -50%) rotate(${angleRef.current.toFixed(2)}deg)`;
    }

    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      return;
    }

    let rafId = 0;
    let lastTime = performance.now();

    const tick = (now: number) => {
      const dt = Math.min(0.05, (now - lastTime) / 1000);
      lastTime = now;

      if (!isHoveredRef.current) {
        if (motionRef.current.isScrolling) {
          const localP = clamp01((motionRef.current.progress - stageStart) / span);
          const targetAngle = 270 + localP * 180;
          const diff = shortestAngleDiff(angleRef.current, targetAngle);
          const ease = 1 - Math.exp(-16 * dt);
          angleRef.current += diff * ease;
        } else {
          angleRef.current = (angleRef.current + 145 * dt) % 360;
        }
      }

      if (cometRef.current) {
        cometRef.current.style.transform = `translate(-50%, -50%) rotate(${angleRef.current.toFixed(2)}deg)`;
      }

      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [isRunning, stageStart, stageEnd, motionRef]);

  const handleMouseEnter = () => {
    isHoveredRef.current = true;
  };

  const handleMouseLeave = () => {
    isHoveredRef.current = false;
  };

  return { cometRef, handleMouseEnter, handleMouseLeave };
}

interface PipelineCardProps {
  title: string;
  subtitle: string;
  icon: ComponentType<{ className?: string; strokeWidth?: number }>;
  status: NodeStatus;
  stageStart: number;
  stageEnd: number;
  motionRef: RefObject<PipelineMotionState>;
  onClick: () => void;
}

function PipelineCard({
  title,
  subtitle,
  icon: Icon,
  status,
  stageStart,
  stageEnd,
  motionRef,
  onClick,
}: PipelineCardProps) {
  const isRunning = status === "running";
  const isDone = status === "done";
  const { cometRef, handleMouseEnter, handleMouseLeave } = useCometGlow(
    isRunning,
    stageStart,
    stageEnd,
    motionRef,
  );

  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      className={`group relative w-[214px] h-[68px] shrink-0 rounded-[15px] p-[2px] overflow-hidden text-left transition-all duration-300 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-3 focus-visible:outline-[#FFFBF7] ${
        isRunning
          ? "shadow-[0_14px_34px_rgba(74,37,22,0.28),0_0_22px_rgba(255,244,234,0.34)] -translate-y-0.5"
          : isDone
            ? "shadow-[0_8px_22px_rgba(74,37,22,0.18)]"
            : "shadow-[0_4px_12px_rgba(74,37,22,0.12)] opacity-85 hover:opacity-100"
      }`}
    >
      <div
        className={`absolute inset-0 rounded-[15px] border transition-colors duration-300 ${
          isRunning
            ? "bg-[#B53014]/45 border-white/25"
            : isDone
              ? "border-[#FFF4EA]/85"
              : "border-white/25"
        }`}
      />

      {isRunning && (
        <div
          ref={cometRef}
          aria-hidden="true"
          className="pointer-events-none absolute left-1/2 top-1/2 w-[320px] h-[320px] pipeline-comet-spin"
        />
      )}

      <div className="relative z-10 w-full h-full flex items-center gap-3 rounded-[13px] bg-[#FFFBF7] px-3.5">
        <div
          className={`relative w-9 h-9 rounded-[10px] flex items-center justify-center shrink-0 transition-colors duration-300 ${
            isRunning
              ? "bg-[#E85D24]/14 text-[#E85D24]"
              : isDone
                ? "bg-[#E85D24]/10 text-[#B53014]"
                : "bg-[#4A2516]/[0.06] text-[#633C2C]/70"
          }`}
        >
          <Icon className="w-4 h-4" strokeWidth={1.85} />

          <span
            className={`absolute -bottom-1 -right-1 w-3.5 h-3.5 rounded-full bg-[#2B7A62] text-white flex items-center justify-center ring-2 ring-[#FFFBF7] transition-all duration-300 ${
              isDone ? "scale-100 opacity-100" : "scale-0 opacity-0"
            }`}
          >
            <Check className="w-2 h-2" strokeWidth={3.2} />
          </span>
        </div>

        <div className="min-w-0 flex-1">
          <div
            className={`text-[13px] font-semibold leading-tight truncate transition-colors duration-300 ${
              isRunning || isDone ? "text-[#4A2516]" : "text-[#633C2C]/80"
            }`}
          >
            {title}
          </div>
          <div
            className={`mt-1 text-[11px] leading-tight truncate transition-colors duration-300 ${
              isRunning ? "text-[#E85D24] font-medium" : "text-[#633C2C]/75"
            }`}
          >
            {subtitle}
          </div>
        </div>
      </div>
    </button>
  );
}

function ValidationHubPill({
  status,
  stageStart,
  stageEnd,
  motionRef,
  onClick,
}: {
  status: NodeStatus;
  stageStart: number;
  stageEnd: number;
  motionRef: RefObject<PipelineMotionState>;
  onClick: () => void;
}) {
  const isRunning = status === "running";
  const isDone = status === "done";
  const { cometRef, handleMouseEnter, handleMouseLeave } = useCometGlow(
    isRunning,
    stageStart,
    stageEnd,
    motionRef,
  );

  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      className={`relative w-[116px] h-[36px] shrink-0 rounded-full p-[2px] overflow-hidden transition-all duration-300 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-3 focus-visible:outline-[#FFFBF7] ${
        isRunning
          ? "shadow-[0_10px_26px_rgba(74,37,22,0.28),0_0_16px_rgba(255,244,234,0.3)]"
          : isDone
            ? "shadow-[0_6px_16px_rgba(74,37,22,0.16)]"
            : "opacity-85 hover:opacity-100"
      }`}
    >
      <div
        className={`absolute inset-0 rounded-full border transition-colors duration-300 ${
          isRunning
            ? "bg-[#B53014]/45 border-white/25"
            : isDone
              ? "border-[#FFF4EA]/85"
              : "border-white/25"
        }`}
      />
      {isRunning && (
        <div
          ref={cometRef}
          aria-hidden="true"
          className="pointer-events-none absolute left-1/2 top-1/2 w-[180px] h-[180px] pipeline-comet-spin"
        />
      )}
      <div className="relative z-10 w-full h-full rounded-full bg-[#FFFBF7] flex items-center justify-center gap-1.5 px-2.5">
        {isDone ? (
          <Check className="w-3.5 h-3.5 text-[#2B7A62] shrink-0" strokeWidth={2.6} />
        ) : (
          <ShieldCheck
            className={`w-3.5 h-3.5 shrink-0 ${
              isRunning ? "text-[#E85D24]" : "text-[#633C2C]/70"
            }`}
            strokeWidth={2}
          />
        )}
        <span
          className={`text-[11px] font-semibold whitespace-nowrap ${
            isDone
              ? "text-[#2B7A62]"
              : isRunning
                ? "text-[#E85D24]"
                : "text-[#633C2C]/80"
          }`}
        >
          Validasi Data
        </span>
      </div>
    </button>
  );
}

function TriBranchConnector({
  direction,
  progress,
}: {
  direction: "out" | "in";
  progress: number;
}) {
  const lenCurve = 136;
  const lenMid = 48;

  const topPath =
    direction === "out"
      ? "M 0 118 H 12 C 26 118 24 34 36 34 H 48"
      : "M 0 34 H 12 C 24 34 22 118 36 118 H 48";
  const midPath = "M 0 118 H 48";
  const botPath =
    direction === "out"
      ? "M 0 118 H 12 C 26 118 24 202 36 202 H 48"
      : "M 0 202 H 12 C 24 202 22 118 36 118 H 48";

  return (
    <svg
      viewBox="0 0 48 236"
      className="w-[46px] h-[236px] shrink-0 overflow-visible"
      fill="none"
      aria-hidden="true"
    >
      <path d={topPath} stroke="rgba(255, 244, 234, 0.28)" strokeWidth="1.6" />
      <path d={midPath} stroke="rgba(255, 244, 234, 0.28)" strokeWidth="1.6" />
      <path d={botPath} stroke="rgba(255, 244, 234, 0.28)" strokeWidth="1.6" />

      <path
        d={topPath}
        stroke="#FFFBF7"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeDasharray={lenCurve}
        strokeDashoffset={lenCurve * (1 - progress)}
      />
      <path
        d={midPath}
        stroke="#FFFBF7"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeDasharray={lenMid}
        strokeDashoffset={lenMid * (1 - progress)}
      />
      <path
        d={botPath}
        stroke="#FFFBF7"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeDasharray={lenCurve}
        strokeDashoffset={lenCurve * (1 - progress)}
      />
    </svg>
  );
}

function DualBranchConnector({
  direction,
  progress,
}: {
  direction: "out" | "in";
  progress: number;
}) {
  const lenCurve = 96;

  const topPath =
    direction === "out"
      ? "M 0 78 H 12 C 26 78 24 34 36 34 H 48"
      : "M 0 34 H 12 C 24 34 22 78 36 78 H 48";
  const botPath =
    direction === "out"
      ? "M 0 78 H 12 C 26 78 24 122 36 122 H 48"
      : "M 0 122 H 12 C 24 122 22 78 36 78 H 48";

  return (
    <svg
      viewBox="0 0 48 156"
      className="w-[46px] h-[156px] shrink-0 overflow-visible"
      fill="none"
      aria-hidden="true"
    >
      <path d={topPath} stroke="rgba(255, 244, 234, 0.28)" strokeWidth="1.6" />
      <path d={botPath} stroke="rgba(255, 244, 234, 0.28)" strokeWidth="1.6" />

      <path
        d={topPath}
        stroke="#FFFBF7"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeDasharray={lenCurve}
        strokeDashoffset={lenCurve * (1 - progress)}
      />
      <path
        d={botPath}
        stroke="#FFFBF7"
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeDasharray={lenCurve}
        strokeDashoffset={lenCurve * (1 - progress)}
      />
    </svg>
  );
}

const TRACK_WIDTH = 1156;
const STAGE_CENTER_X = {
  col1: 107,
  col2: 367,
  hub: 578,
  col3: 789,
  col4: 1049,
};

export function PipelineSection() {
  const runwayRef = useRef<HTMLElement | null>(null);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const trackRef = useRef<HTMLDivElement | null>(null);
  const spotlightRef = useRef<HTMLDivElement | null>(null);
  const headingRef = useRef<HTMLDivElement | null>(null);
  const backdropDimRef = useRef<HTMLDivElement | null>(null);
  const page2CardRef = useRef<HTMLDivElement | null>(null);
  const cardVeilRef = useRef<HTMLDivElement | null>(null);

  const targetProgressRef = useRef<number>(0.04);
  const targetCoverRef = useRef<number>(0);
  const smoothProgressRef = useRef<number>(0.04);
  const smoothCameraXRef = useRef<number>(STAGE_CENTER_X.col1);
  const lastScrollTimeRef = useRef<number>(0);
  const motionRef = useRef<PipelineMotionState>({
    progress: 0.04,
    isScrolling: false,
  });

  const [progress, setProgress] = useState<number>(0.04);
  const [headingVisible, setHeadingVisible] = useState<boolean>(false);
  const [viewportWidth, setViewportWidth] = useState<number>(1280);
  const viewportWidthRef = useRef<number>(1280);

  useEffect(() => {
    const el = headingRef.current;
    if (!el || typeof IntersectionObserver === "undefined") {
      setHeadingVisible(true);
      return;
    }
    const io = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) {
          setHeadingVisible(true);
        }
      },
      { threshold: 0.15 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);

  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const updateWidth = () => {
      const w = el.clientWidth;
      viewportWidthRef.current = w;
      setViewportWidth(w);
    };
    updateWidth();

    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(updateWidth);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener("resize", updateWidth);
    return () => window.removeEventListener("resize", updateWidth);
  }, []);

  useEffect(() => {
    const handleScroll = () => {
      const el = runwayRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const pipelineScrollable = el.offsetHeight - window.innerHeight * 2;
      if (pipelineScrollable <= 0) return;
      const scrolled = -rect.top;
      const nextTarget = clamp01(scrolled / pipelineScrollable);
      targetCoverRef.current = clamp01(
        (scrolled - pipelineScrollable) / Math.max(1, window.innerHeight),
      );
      if (Math.abs(nextTarget - targetProgressRef.current) > 0.0002) {
        lastScrollTimeRef.current = performance.now();
      }
      targetProgressRef.current = nextTarget;
    };

    window.addEventListener("scroll", handleScroll, { passive: true });
    handleScroll();
    return () => window.removeEventListener("scroll", handleScroll);
  }, []);

  useEffect(() => {
    const reducedMotionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    let rafId = 0;
    let lastTime = performance.now();
    let lastStateP = smoothProgressRef.current;

    const tick = (now: number) => {
      const dt = Math.min(0.05, (now - lastTime) / 1000);
      lastTime = now;

      const clampedTarget = clamp01(targetProgressRef.current);
      if (reducedMotionQuery.matches) {
        smoothProgressRef.current = clampedTarget;
      } else {
        const progressEase = 1 - Math.exp(-5.2 * dt);
        smoothProgressRef.current +=
          (clampedTarget - smoothProgressRef.current) * progressEase;
      }

      const sp = clamp01(smoothProgressRef.current);
      const delta = Math.abs(clampedTarget - sp);
      const isScrolling = delta > 0.0008 || now - lastScrollTimeRef.current < 180;

      motionRef.current.progress = sp;
      motionRef.current.isScrolling = isScrolling;

      const targetFocusX = lerp(STAGE_CENTER_X.col1, STAGE_CENTER_X.col4, sp);
      if (reducedMotionQuery.matches) {
        smoothCameraXRef.current = targetFocusX;
      } else {
        const cameraEase = 1 - Math.exp(-4.6 * dt);
        smoothCameraXRef.current += (targetFocusX - smoothCameraXRef.current) * cameraEase;
      }

      if (trackRef.current) {
        const vw = viewportWidthRef.current;
        if (vw < TRACK_WIDTH + 24) {
          const tx = vw / 2 - smoothCameraXRef.current;
          trackRef.current.style.transform = `translate3d(${tx.toFixed(2)}px, 0, 0)`;
        } else {
          trackRef.current.style.transform = "none";
        }
      }

      if (spotlightRef.current && !reducedMotionQuery.matches) {
        const spotOffset = (sp - 0.5) * 460;
        spotlightRef.current.style.transform = `translate3d(${spotOffset.toFixed(1)}px, 0, 0)`;
      }

      const cover = reducedMotionQuery.matches ? 0 : targetCoverRef.current;
      const easedCover = cover * cover * (3 - 2 * cover);

      if (backdropDimRef.current) {
        backdropDimRef.current.style.opacity = (easedCover * 0.92).toFixed(3);
      }

      if (page2CardRef.current) {
        if (easedCover > 0.001) {
          const scale = 1 - easedCover * 0.095;
          const shiftY = -easedCover * 16;
          const radius = easedCover * 28;
          page2CardRef.current.style.transform = `translate3d(0, ${shiftY.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`;
          page2CardRef.current.style.borderRadius = `${radius.toFixed(1)}px`;
        } else {
          page2CardRef.current.style.transform = "none";
          page2CardRef.current.style.borderRadius = "0px";
        }
      }

      if (cardVeilRef.current) {
        cardVeilRef.current.style.opacity = (easedCover * 0.36).toFixed(3);
      }

      if (Math.abs(sp - lastStateP) > 0.0004) {
        lastStateP = sp;
        setProgress(sp);
      }

      rafId = window.requestAnimationFrame(tick);
    };

    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, []);

  const p = clamp01(progress);

  const line12 = clamp01((p - 0.14) / 0.14);
  const line2Hub = clamp01((p - 0.42) / 0.14);
  const lineHub3 = clamp01((p - 0.66) / 0.12);
  const line34 = clamp01((p - 0.88) / 0.07);

  const status1: NodeStatus = p >= 0.14 ? "done" : "running";
  const status2: NodeStatus = p >= 0.42 ? "done" : p >= 0.28 ? "running" : "idle";
  const statusHub: NodeStatus = p >= 0.66 ? "done" : p >= 0.56 ? "running" : "idle";
  const status3: NodeStatus = p >= 0.88 ? "done" : p >= 0.78 ? "running" : "idle";
  const status4: NodeStatus = p >= 0.995 ? "done" : p >= 0.95 ? "running" : "idle";

  const isCompactViewport = viewportWidth < TRACK_WIDTH + 24;

  const jumpTo = (target: number) => {
    lastScrollTimeRef.current = performance.now();
    const el = runwayRef.current;
    if (!el) {
      targetProgressRef.current = target;
      return;
    }
    const docTop = el.getBoundingClientRect().top + window.scrollY;
    const scrollable = el.offsetHeight - window.innerHeight * 2;
    if (scrollable > 0) {
      const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      window.scrollTo({
        top: docTop + scrollable * target,
        behavior: reducedMotion ? "auto" : "smooth",
      });
    } else {
      targetProgressRef.current = target;
    }
  };

  return (
    <section
      id="halaman-kedua"
      ref={runwayRef}
      aria-labelledby="rdk-pipeline-heading"
      className="relative z-[1] -mt-px h-[480dvh] w-full bg-[var(--rdk-primary)] text-white"
    >
      <div className="sticky top-0 h-dvh w-full overflow-hidden bg-[var(--rdk-primary)]">
        <div
          ref={backdropDimRef}
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-[#4A1708] opacity-0 will-change-[opacity]"
        />
        <div
          ref={page2CardRef}
          className="relative w-full h-full flex flex-col items-center justify-center overflow-hidden bg-[var(--rdk-primary)] origin-center will-change-transform pb-14 sm:pb-16"
        >
        {/* Architectural Blueprint Dot-Grid & Moving Sunlit Spotlight */}
        <div
          aria-hidden="true"
          className="pipeline-blueprint-grid pointer-events-none absolute inset-0 z-0"
        />

        <div
          ref={spotlightRef}
          aria-hidden="true"
          className="pointer-events-none absolute left-1/2 top-1/2 -ml-[340px] -mt-[220px] w-[680px] h-[440px] rounded-full z-0 will-change-transform"
          style={{
            background:
              "radial-gradient(ellipse at center, rgba(255, 238, 212, 0.26) 0%, rgba(255, 244, 234, 0.08) 52%, transparent 76%)",
          }}
        />

        {/* Top Editorial Heading */}
        <div
          ref={headingRef}
          className="relative z-10 w-full max-w-[1160px] px-6 sm:px-10 lg:px-0 mb-10 sm:mb-12 text-left"
        >
          <h2
            id="rdk-pipeline-heading"
            className="rdk-serif text-[32px] sm:text-[42px] md:text-[48px] font-bold leading-[1.12] tracking-[-0.02em]"
          >
            <span className="block overflow-hidden pb-1">
              <span
                className={`block text-white title-mask-line ${
                  headingVisible ? "is-visible" : ""
                }`}
              >
                Alur Rumah Data
              </span>
            </span>
            <span className="block overflow-hidden pb-1">
              <span
                className={`block text-[#FFF4EA] title-mask-line ${
                  headingVisible ? "is-visible" : ""
                }`}
                style={{ transitionDelay: "140ms" }}
              >
                Kependudukan Cipamokolan
              </span>
            </span>
          </h2>
        </div>

        {/* Center Pipeline Track */}
        <div
          ref={viewportRef}
          className="relative z-10 w-full max-w-[1200px] overflow-hidden py-5"
        >
          {isCompactViewport && (
            <>
              <div
                aria-hidden="true"
                className="pipeline-edge-fade-left pointer-events-none absolute inset-y-0 left-0 w-14 sm:w-24 z-20"
              />
              <div
                aria-hidden="true"
                className="pipeline-edge-fade-right pointer-events-none absolute inset-y-0 right-0 w-14 sm:w-24 z-20"
              />
            </>
          )}

          <div
            ref={trackRef}
            className={`flex items-center will-change-transform ${
              isCompactViewport ? "justify-start" : "justify-center mx-auto"
            }`}
            style={{ width: `${TRACK_WIDTH}px` }}
          >
            <PipelineCard
              title="Login Akun"
              subtitle="RW & Admin"
              icon={LogIn}
              status={status1}
              stageStart={0}
              stageEnd={0.14}
              motionRef={motionRef}
              onClick={() => jumpTo(0.06)}
            />

            <TriBranchConnector direction="out" progress={line12} />

            <div className="flex flex-col gap-4 shrink-0">
              <PipelineCard
                title="Input Manual KK"
                subtitle="Formulir KK"
                icon={FilePlus2}
                status={status2}
                stageStart={0.28}
                stageEnd={0.42}
                motionRef={motionRef}
                onClick={() => jumpTo(0.35)}
              />
              <PipelineCard
                title="Import Excel"
                subtitle="Templat .xlsx"
                icon={FileSpreadsheet}
                status={status2}
                stageStart={0.28}
                stageEnd={0.42}
                motionRef={motionRef}
                onClick={() => jumpTo(0.35)}
              />
              <PipelineCard
                title="Lihat Daftar KK"
                subtitle="Kelola Data"
                icon={FolderSearch}
                status={status2}
                stageStart={0.28}
                stageEnd={0.42}
                motionRef={motionRef}
                onClick={() => jumpTo(0.35)}
              />
            </div>

            <TriBranchConnector direction="in" progress={line2Hub} />

            <ValidationHubPill
              status={statusHub}
              stageStart={0.56}
              stageEnd={0.66}
              motionRef={motionRef}
              onClick={() => jumpTo(0.61)}
            />

            <DualBranchConnector direction="out" progress={lineHub3} />

            <div className="flex flex-col gap-5 shrink-0">
              <PipelineCard
                title="13 Laporan Data"
                subtitle="Filter Usia"
                icon={ClipboardList}
                status={status3}
                stageStart={0.78}
                stageEnd={0.88}
                motionRef={motionRef}
                onClick={() => jumpTo(0.83)}
              />
              <PipelineCard
                title="Chart Distribusi"
                subtitle="Grafik Wilayah"
                icon={BarChart3}
                status={status3}
                stageStart={0.78}
                stageEnd={0.88}
                motionRef={motionRef}
                onClick={() => jumpTo(0.83)}
              />
            </div>

            <DualBranchConnector direction="in" progress={line34} />

            <PipelineCard
              title="Export Excel"
              subtitle="Unduh .xlsx"
              icon={Download}
              status={status4}
              stageStart={0.95}
              stageEnd={0.995}
              motionRef={motionRef}
              onClick={() => jumpTo(0.975)}
            />
          </div>
        </div>
        <div
          ref={cardVeilRef}
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 z-30 bg-[#2A0E05] opacity-0 will-change-[opacity]"
        />
        </div>
      </div>
    </section>
  );
}
