import { useEffect, useRef, useState } from "react";
import type { PointerEvent, ReactNode } from "react";
import { X } from "lucide-react";

export interface SwipeToastProps {
  title: ReactNode;
  description?: ReactNode;
  icon?: ReactNode;
  actionLabel?: ReactNode;
  onAction?: () => void;
  onClose?: () => void;
  fuseColor: string;
  actionBg: string;
  borderColor: string;
  duration?: number;
  fuse?: "bottom" | "top" | "none";
  pauseOnHover?: boolean;
  closeButton?: boolean;
}

export function SwipeToast({
  title,
  description,
  icon,
  actionLabel,
  onAction,
  onClose,
  fuseColor,
  actionBg,
  borderColor,
  duration = 4000,
  fuse = "bottom",
  pauseOnHover = true,
  closeButton = false,
}: SwipeToastProps) {
  const [dragY, setDragY] = useState(0);
  const [isDragging, setIsDragging] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [progress, setProgress] = useState(1);
  const [reducedMotion, setReducedMotion] = useState(() =>
    window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  const [entered, setEntered] = useState(() => reducedMotion);
  const remaining = useRef(duration);
  const lastTick = useRef<number | null>(null);
  const startY = useRef(0);
  const lastY = useRef(0);
  const lastTime = useRef(0);
  const velocity = useRef(0);
  const closeTimer = useRef<number | null>(null);
  const enterFrame = useRef<number | null>(null);
  const [closing, setClosing] = useState(false);
  const closingRef = useRef(false);
  const reducedMotionRef = useRef(reducedMotion);
  const onCloseRef = useRef(onClose);
  reducedMotionRef.current = reducedMotion;
  onCloseRef.current = onClose;

  const close = () => {
    if (closingRef.current) return;
    closingRef.current = true;
    setClosing(true);
    if (reducedMotionRef.current) {
      onCloseRef.current?.();
      return;
    }
    closeTimer.current = window.setTimeout(() => onCloseRef.current?.(), 270);
  };

  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const syncMotionPreference = () => {
      reducedMotionRef.current = media.matches;
      setReducedMotion(media.matches);
      if (media.matches) setEntered(true);
    };
    syncMotionPreference();
    media.addEventListener("change", syncMotionPreference);
    remaining.current = duration;
    lastTick.current = null;
    setProgress(1);
    setClosing(false);
    closingRef.current = false;
    if (!media.matches) {
      enterFrame.current = window.requestAnimationFrame(() => {
        enterFrame.current = window.requestAnimationFrame(() => setEntered(true));
      });
    }
    return () => {
      media.removeEventListener("change", syncMotionPreference);
      if (enterFrame.current !== null) window.cancelAnimationFrame(enterFrame.current);
      if (closeTimer.current !== null) window.clearTimeout(closeTimer.current);
    };
  }, [duration]);

  useEffect(() => {
    if (isPaused || isDragging || closing || duration <= 0) {
      lastTick.current = null;
      return;
    }
    let frame = 0;
    const tick = (now: number) => {
      if (lastTick.current === null) lastTick.current = now;
      remaining.current = Math.max(0, remaining.current - (now - lastTick.current));
      lastTick.current = now;
      setProgress(remaining.current / duration);
      if (remaining.current <= 0) close();
      else frame = window.requestAnimationFrame(tick);
    };
    frame = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frame);
  }, [isPaused, isDragging, closing, duration]);

  const pointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (closing || (event.target as HTMLElement).closest("button")) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setIsDragging(true);
    startY.current = event.clientY;
    lastY.current = event.clientY;
    lastTime.current = performance.now();
    velocity.current = 0;
  };

  const pointerMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!isDragging) return;
    const now = performance.now();
    const dy = event.clientY - startY.current;
    velocity.current = (event.clientY - lastY.current) / Math.max(1, now - lastTime.current);
    lastY.current = event.clientY;
    lastTime.current = now;
    setDragY(dy < 0 ? dy * 0.22 : dy);
  };

  const pointerEnd = () => {
    if (!isDragging) return;
    setIsDragging(false);
    if (dragY >= 40 || velocity.current > 0.45) close();
    else setDragY(0);
  };

  return (
    <div
      className="fixed bottom-24 right-4 z-[100] w-[356px] max-w-[calc(100vw-2rem)] sm:bottom-5 sm:right-5 sm:max-w-[calc(100vw-2.5rem)]"
      onMouseEnter={() => pauseOnHover && setIsPaused(true)}
      onMouseLeave={() => pauseOnHover && setIsPaused(false)}
    >
      <div
        role="status"
        aria-live="polite"
        onPointerDown={pointerDown}
        onPointerMove={pointerMove}
        onPointerUp={pointerEnd}
        onPointerCancel={pointerEnd}
        className="relative select-none overflow-hidden"
        style={{
          backgroundColor: "#FFFBF7",
          color: "#4A2516",
          borderRadius: 14,
          border: `1px solid ${borderColor}`,
          boxShadow: "0 18px 46px rgba(74,37,22,0.14)",
          touchAction: "none",
          opacity: closing ? 0 : !entered ? 0 : isDragging && dragY > 0 ? Math.max(0.35, 1 - dragY / 160) : 1,
          transform: `translate3d(0, ${closing ? (reducedMotion ? dragY : Math.max(96, dragY + 80)) : isDragging ? dragY : entered ? 0 : 28}px, 0)`,
          transition: isDragging || reducedMotion ? "none" : "transform 270ms cubic-bezier(0.34,1.48,0.64,1), opacity 210ms ease",
        }}
      >
        {fuse === "top" && duration > 0 && <Fuse color={fuseColor} progress={progress} reducedMotion={reducedMotion} />}
        <div className="flex items-center gap-3 px-4 py-3.5">
          {icon && <span className="flex h-[18px] w-[18px] shrink-0 items-center justify-center">{icon}</span>}
          <div className="min-w-0 flex-1">
            <p className="whitespace-normal break-words text-[13.5px] font-semibold leading-snug">{title}</p>
            {description && <p className="mt-0.5 whitespace-normal break-words text-[12px] leading-snug opacity-65">{description}</p>}
          </div>
          {actionLabel && (
            <button type="button" onClick={() => { onAction?.(); close(); }} className="shrink-0 rounded-lg px-2.5 py-1.5 text-[12px] font-semibold text-white transition hover:opacity-90 active:scale-[0.96] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24]" style={{ backgroundColor: actionBg }}>
              {actionLabel}
            </button>
          )}
          {closeButton && <button type="button" onClick={close} aria-label="Tutup notifikasi" className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-[#633C2C] hover:bg-[#E85D24]/10 focus-visible:outline-2 focus-visible:outline-[#E85D24]"><X className="h-3.5 w-3.5" /></button>}
        </div>
        {fuse === "bottom" && duration > 0 && <Fuse color={fuseColor} progress={progress} reducedMotion={reducedMotion} />}
      </div>
    </div>
  );
}

function Fuse({ color, progress, reducedMotion }: { color: string; progress: number; reducedMotion: boolean }) {
  return <div aria-hidden="true" className="absolute inset-x-0 bottom-0 h-[2.5px] origin-left" style={{ backgroundColor: color, transform: `scaleX(${reducedMotion ? 1 : progress})` }} />;
}
