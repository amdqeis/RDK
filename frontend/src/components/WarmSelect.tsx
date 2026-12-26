import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";

export interface WarmSelectOption {
  value: string;
  label: string;
  displayLabel?: string;
  group?: string;
}

export interface WarmSelectProps {
  value: string;
  onChange: (value: string) => void;
  options: WarmSelectOption[];
  ariaLabel?: string;
  id?: string;
  fullWidth?: boolean;
  menuMinWidth?: number;
  className?: string;
}

export function WarmSelect({
  value,
  onChange,
  options,
  ariaLabel,
  id,
  fullWidth = false,
  menuMinWidth = 200,
  className = "",
}: WarmSelectProps) {
  const autoId = useId();
  const listboxId = `${autoId}-listbox`;
  const containerRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const optionRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const [open, setOpen] = useState(false);
  const [placement, setPlacement] = useState<"bottom" | "top">("bottom");
  const [align, setAlign] = useState<"left" | "right">("left");
  const [activeIndex, setActiveIndex] = useState<number>(() =>
    Math.max(
      0,
      options.findIndex((o) => o.value === value),
    ),
  );

  const selectedOption = useMemo(
    () => options.find((o) => o.value === value) ?? options[0],
    [options, value],
  );

  const groupedRows = useMemo(() => {
    const rows: Array<
      | { kind: "header"; label: string; key: string }
      | { kind: "option"; option: WarmSelectOption; index: number; key: string }
    > = [];
    let lastGroup: string | undefined;
    options.forEach((option, index) => {
      if (option.group && option.group !== lastGroup) {
        rows.push({ kind: "header", label: option.group, key: `g-${option.group}` });
        lastGroup = option.group;
      }
      rows.push({ kind: "option", option, index, key: option.value });
    });
    return rows;
  }, [options]);

  const computePosition = () => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom - 16;
    const spaceAbove = rect.top - 16;
    setPlacement(spaceBelow < 260 && spaceAbove > spaceBelow ? "top" : "bottom");
    const estWidth = Math.max(rect.width, menuMinWidth);
    setAlign(rect.left + estWidth > window.innerWidth - 16 ? "right" : "left");
  };

  const openMenu = () => {
    computePosition();
    const selectedIdx = options.findIndex((o) => o.value === value);
    setActiveIndex(selectedIdx >= 0 ? selectedIdx : 0);
    setOpen(true);
  };

  const closeMenu = (restoreFocus = false) => {
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  };

  const handleSelect = (opt: WarmSelectOption) => {
    onChange(opt.value);
    closeMenu(true);
  };

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (e: PointerEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        closeMenu(false);
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeMenu(true);
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((idx) => (idx + 1) % options.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((idx) => (idx - 1 + options.length) % options.length);
        return;
      }
      if (e.key === "Home") {
        e.preventDefault();
        setActiveIndex(0);
        return;
      }
      if (e.key === "End") {
        e.preventDefault();
        setActiveIndex(options.length - 1);
        return;
      }
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        const opt = options[activeIndex];
        if (opt) handleSelect(opt);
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
  }, [open, activeIndex, options]);

  useEffect(() => {
    if (!open) return;
    optionRefs.current[activeIndex]?.scrollIntoView({ block: "nearest" });
  }, [open, activeIndex]);

  const handleTriggerKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (open) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      openMenu();
    }
  };

  return (
    <div
      ref={containerRef}
      className={`relative ${fullWidth ? "w-full" : "inline-block"} ${className}`}
    >
      <button
        ref={triggerRef}
        id={id}
        type="button"
        role="combobox"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listboxId}
        aria-activedescendant={open ? `${autoId}-opt-${activeIndex}` : undefined}
        onClick={() => (open ? closeMenu(false) : openMenu())}
        onKeyDown={handleTriggerKeyDown}
        className={`flex items-center justify-between gap-2 rounded-xl border bg-white px-3 py-1.5 text-left text-xs font-medium text-[#4A2516] shadow-[0_2px_8px_rgba(74,37,22,0.04)] transition-all duration-150 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#E85D24] ${
          fullWidth ? "w-full py-2" : "whitespace-nowrap"
        } ${
          open
            ? "border-[#E85D24] bg-[#FFFBF7] ring-4 ring-[#E85D24]/10"
            : "border-[#E85D24]/25 hover:border-[#E85D24]/45 hover:bg-[#FFFBF7]"
        }`}
      >
        <span className="truncate">
          {selectedOption?.displayLabel ?? selectedOption?.label ?? ""}
        </span>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-[#633C2C] transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none ${
            open ? "rotate-180 text-[#E85D24]" : "rotate-0"
          }`}
          strokeWidth={1.9}
        />
      </button>

      <div
        style={{ minWidth: fullWidth ? "100%" : `${menuMinWidth}px` }}
        className={`absolute z-50 overflow-hidden rounded-[18px] border border-[#E85D24]/20 bg-[#FFFBF7]/98 shadow-[0_20px_50px_rgba(74,37,22,0.16)] backdrop-blur-xl transition-all duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] motion-reduce:transition-none ${
          align === "right" ? "right-0" : "left-0"
        } ${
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
        <div
          id={listboxId}
          role="listbox"
          aria-label={ariaLabel}
          className="max-h-[320px] overflow-y-auto p-1.5"
        >
          {groupedRows.map((row) => {
            if (row.kind === "header") {
              return (
                <div
                  key={row.key}
                  role="presentation"
                  className="px-2.5 pb-1 pt-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#633C2C]/80 first:pt-1"
                >
                  {row.label}
                </div>
              );
            }

            const { option, index } = row;
            const isSelected = option.value === value;
            const isActive = index === activeIndex;

            return (
              <button
                key={row.key}
                ref={(el) => {
                  optionRefs.current[index] = el;
                }}
                id={`${autoId}-opt-${index}`}
                type="button"
                role="option"
                tabIndex={-1}
                aria-selected={isSelected}
                onMouseEnter={() => setActiveIndex(index)}
                onClick={() => handleSelect(option)}
                className={`flex w-full items-center justify-between gap-2.5 rounded-xl px-2.5 py-1.5 text-left text-xs transition-colors cursor-pointer ${
                  isSelected
                    ? "bg-[#E85D24]/[0.11] font-semibold text-[#B53014]"
                    : isActive
                      ? "bg-[#E85D24]/[0.06] font-medium text-[#4A2516]"
                      : "font-normal text-[#4A2516]"
                }`}
              >
                <span className="truncate">{option.label}</span>
                {isSelected && (
                  <Check className="h-3.5 w-3.5 shrink-0 text-[#E85D24]" strokeWidth={2.2} />
                )}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
