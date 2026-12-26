import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Calendar, ChevronLeft, ChevronRight } from "lucide-react";

const DAY_LABELS = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
const MONTH_NAMES = [
  "Januari",
  "Februari",
  "Maret",
  "April",
  "Mei",
  "Juni",
  "Juli",
  "Agustus",
  "September",
  "Oktober",
  "November",
  "Desember",
];
const MONTH_SHORT = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "Mei",
  "Jun",
  "Jul",
  "Agu",
  "Sep",
  "Okt",
  "Nov",
  "Des",
];

function parseIsoDate(iso: string): Date {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return new Date();
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
}

function toIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function formatDisplayDate(iso: string): string {
  const d = parseIsoDate(iso);
  return `${d.getDate()} ${MONTH_SHORT[d.getMonth()]} ${d.getFullYear()}`;
}

interface DayCell {
  iso: string;
  day: number;
  inMonth: boolean;
}

function buildCalendarCells(year: number, month: number): DayCell[] {
  const first = new Date(year, month, 1);
  // Convert JS Sunday=0..Saturday=6 into Monday=0..Sunday=6
  const startOffset = (first.getDay() + 6) % 7;
  const cells: DayCell[] = [];
  for (let i = 0; i < 42; i++) {
    const d = new Date(year, month, 1 - startOffset + i);
    cells.push({
      iso: toIsoDate(d),
      day: d.getDate(),
      inMonth: d.getMonth() === month,
    });
  }
  return cells;
}

export interface WarmDatePickerProps {
  value: string;
  onChange: (value: string) => void;
  ariaLabel?: string;
  className?: string;
}

export function WarmDatePicker({
  value,
  onChange,
  ariaLabel = "Pilih tanggal",
  className = "",
}: WarmDatePickerProps) {
  const dialogId = useId();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);

  const parsedValue = useMemo(() => parseIsoDate(value), [value]);
  const todayIso = useMemo(() => toIsoDate(new Date()), []);

  const [open, setOpen] = useState(false);
  const [pickerMode, setPickerMode] = useState<"days" | "months">("days");
  const [viewYear, setViewYear] = useState(() => parsedValue.getFullYear());
  const [viewMonth, setViewMonth] = useState(() => parsedValue.getMonth());
  const [placement, setPlacement] = useState<"bottom" | "top">("bottom");
  const [offsetX, setOffsetX] = useState<number>(0);

  const cells = useMemo(() => buildCalendarCells(viewYear, viewMonth), [viewYear, viewMonth]);

  const computePosition = () => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom - 16;
    const spaceAbove = rect.top - 16;
    setPlacement(spaceBelow < 340 && spaceAbove > spaceBelow ? "top" : "bottom");
    const panelWidth = 280;
    const viewportW = document.documentElement.clientWidth;
    const desiredLeft = Math.min(
      Math.max(12, rect.left),
      Math.max(12, viewportW - panelWidth - 12),
    );
    setOffsetX(Math.round(desiredLeft - rect.left));
  };

  const openPicker = () => {
    setViewYear(parsedValue.getFullYear());
    setViewMonth(parsedValue.getMonth());
    setPickerMode("days");
    computePosition();
    setOpen(true);
  };

  const closePicker = (restoreFocus = false) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  };

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (e: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        closePicker(false);
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closePicker(true);
      }
    };

    const handleResize = () => computePosition();

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown, true);
    window.addEventListener("resize", handleResize);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown, true);
      window.removeEventListener("resize", handleResize);
    };
  }, [open]);

  const stepMonth = (delta: number) => {
    const next = new Date(viewYear, viewMonth + delta, 1);
    setViewYear(next.getFullYear());
    setViewMonth(next.getMonth());
  };

  const handlePickDay = (iso: string) => {
    onChange(iso);
    closePicker(true);
  };

  const handlePickToday = () => {
    const now = new Date();
    const iso = toIsoDate(now);
    setViewYear(now.getFullYear());
    setViewMonth(now.getMonth());
    onChange(iso);
    closePicker(true);
  };

  return (
    <div ref={containerRef} className={`relative inline-block ${className}`}>
      <button
        ref={triggerRef}
        type="button"
        aria-label={ariaLabel}
        aria-expanded={open}
        aria-controls={dialogId}
        onClick={() => (open ? closePicker(false) : openPicker())}
        className={`inline-flex items-center gap-2 rounded-xl border bg-white px-3 py-1.5 text-xs font-medium text-[#4A2516] shadow-[0_2px_8px_rgba(74,37,22,0.04)] transition-all duration-150 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
          open
            ? "border-[#E85D24] bg-[#FFFBF7] ring-4 ring-[#E85D24]/10"
            : "border-[#E85D24]/25 hover:border-[#E85D24]/45 hover:bg-[#FFFBF7]"
        }`}
      >
        <Calendar className="h-3.5 w-3.5 shrink-0 text-[#E85D24]" strokeWidth={1.9} />
        <span className="whitespace-nowrap tabular-nums">{formatDisplayDate(value)}</span>
      </button>

      <div
        id={dialogId}
        role="dialog"
        aria-label={ariaLabel}
        style={{ left: `${offsetX}px` }}
        className={`absolute z-50 w-[280px] rounded-[20px] border border-[#E85D24]/20 bg-[#FFFBF7]/98 p-3 shadow-[0_24px_56px_rgba(74,37,22,0.16)] backdrop-blur-xl transition-all duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none ${
          placement === "top"
            ? "bottom-[calc(100%+6px)] origin-bottom"
            : "top-[calc(100%+6px)] origin-top"
        } ${
          open
            ? "visible translate-y-0 scale-100 opacity-100 pointer-events-auto"
            : placement === "top"
              ? "invisible translate-y-1.5 scale-[0.97] opacity-0 pointer-events-none"
              : "invisible -translate-y-1.5 scale-[0.97] opacity-0 pointer-events-none"
        }`}
      >
        {/* Header */}
        <div className="mb-2.5 flex items-center justify-between gap-1">
          <button
            type="button"
            aria-label={pickerMode === "days" ? "Bulan sebelumnya" : "Tahun sebelumnya"}
            onClick={() => (pickerMode === "days" ? stepMonth(-1) : setViewYear((y) => y - 1))}
            className="flex h-7 w-7 items-center justify-center rounded-full text-[#633C2C] transition hover:bg-[#E85D24]/10 hover:text-[#B53014] cursor-pointer"
          >
            <ChevronLeft className="h-4 w-4" strokeWidth={1.9} />
          </button>

          <button
            type="button"
            onClick={() => setPickerMode((m) => (m === "days" ? "months" : "days"))}
            className="rounded-full px-2.5 py-1 text-[13px] font-semibold text-[#4A2516] transition hover:bg-[#E85D24]/10 hover:text-[#B53014] cursor-pointer tabular-nums"
          >
            {pickerMode === "days" ? `${MONTH_NAMES[viewMonth]} ${viewYear}` : viewYear}
          </button>

          <button
            type="button"
            aria-label={pickerMode === "days" ? "Bulan berikutnya" : "Tahun berikutnya"}
            onClick={() => (pickerMode === "days" ? stepMonth(1) : setViewYear((y) => y + 1))}
            className="flex h-7 w-7 items-center justify-center rounded-full text-[#633C2C] transition hover:bg-[#E85D24]/10 hover:text-[#B53014] cursor-pointer"
          >
            <ChevronRight className="h-4 w-4" strokeWidth={1.9} />
          </button>
        </div>

        {pickerMode === "days" ? (
          <>
            <div className="mb-1 grid grid-cols-7 text-center">
              {DAY_LABELS.map((d) => (
                <span
                  key={d}
                  className="py-1 text-[10.5px] font-semibold uppercase tracking-wide text-[#633C2C]/75"
                >
                  {d}
                </span>
              ))}
            </div>

            <div className="grid grid-cols-7 gap-y-0.5 text-center">
              {cells.map((cell) => {
                const isSelected = cell.iso === value;
                const isToday = cell.iso === todayIso;
                return (
                  <button
                    key={cell.iso}
                    type="button"
                    onClick={() => handlePickDay(cell.iso)}
                    aria-pressed={isSelected}
                    className={`mx-auto flex h-8 w-8 items-center justify-center rounded-full text-xs tabular-nums transition-colors cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-[#E85D24] ${
                      isSelected
                        ? "bg-[#E85D24] font-semibold text-white shadow-[0_4px_12px_rgba(232,93,36,0.28)]"
                        : isToday
                          ? "border border-[#E85D24]/45 bg-[#E85D24]/[0.07] font-semibold text-[#B53014]"
                          : cell.inMonth
                            ? "font-medium text-[#4A2516] hover:bg-[#E85D24]/10 hover:text-[#B53014]"
                            : "font-normal text-[#633C2C]/40 hover:bg-[#E85D24]/[0.06] hover:text-[#633C2C]"
                    }`}
                  >
                    {cell.day}
                  </button>
                );
              })}
            </div>
          </>
        ) : (
          <div className="grid grid-cols-3 gap-1.5 py-1">
            {MONTH_SHORT.map((m, idx) => {
              const isCurrent =
                idx === parsedValue.getMonth() && viewYear === parsedValue.getFullYear();
              return (
                <button
                  key={m}
                  type="button"
                  onClick={() => {
                    setViewMonth(idx);
                    setPickerMode("days");
                  }}
                  className={`rounded-xl py-2 text-xs transition-colors cursor-pointer ${
                    isCurrent
                      ? "bg-[#E85D24] font-semibold text-white shadow-[0_4px_12px_rgba(232,93,36,0.24)]"
                      : "font-medium text-[#4A2516] hover:bg-[#E85D24]/10 hover:text-[#B53014]"
                  }`}
                >
                  {m}
                </button>
              );
            })}
          </div>
        )}

        {/* Footer */}
        <div className="mt-2.5 flex items-center justify-between border-t border-[#E85D24]/12 pt-2">
          <button
            type="button"
            onClick={handlePickToday}
            className="rounded-full px-2.5 py-1 text-[11px] font-semibold text-[#B53014] transition hover:bg-[#E85D24]/10 cursor-pointer"
          >
            Hari ini
          </button>
          <button
            type="button"
            onClick={() => closePicker(true)}
            className="rounded-full px-2.5 py-1 text-[11px] font-medium text-[#633C2C] transition hover:bg-[#4A2516]/[0.06] hover:text-[#4A2516] cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>
  );
}
