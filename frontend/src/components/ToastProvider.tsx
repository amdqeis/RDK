import { createContext, useCallback, useContext, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { AlertCircle, CheckCircle2, TriangleAlert } from "lucide-react";
import { SwipeToast } from "./SwipeToast";

export type ToastKind = "success" | "warning" | "error";

interface ToastNotice {
  id: number;
  kind: ToastKind;
  title: string;
  description?: string;
  actionLabel?: string;
  onAction?: () => void;
}

interface ToastContextValue {
  showToast: (notice: Omit<ToastNotice, "id">) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

const TOAST_STYLE: Record<ToastKind, { color: string; icon: typeof CheckCircle2 }> = {
  success: { color: "#2B7A62", icon: CheckCircle2 },
  warning: { color: "#B86A16", icon: TriangleAlert },
  error: { color: "#B53014", icon: AlertCircle },
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const [notice, setNotice] = useState<ToastNotice | null>(null);
  const showToast = useCallback((next: Omit<ToastNotice, "id">) => {
    setNotice({ ...next, id: Date.now() + Math.random() });
  }, []);
  const value = useMemo(() => ({ showToast }), [showToast]);
  const style = notice ? TOAST_STYLE[notice.kind] : null;
  const Icon = style?.icon ?? CheckCircle2;

  return (
    <ToastContext.Provider value={value}>
      {children}
      {notice && style && (
        <SwipeToast
          key={notice.id}
          title={notice.title}
          description={notice.description}
          icon={<Icon className="h-[18px] w-[18px]" strokeWidth={1.9} style={{ color: style.color }} />}
          actionLabel={notice.actionLabel}
          onAction={notice.onAction}
          fuseColor={style.color}
          actionBg={style.color}
          borderColor={`${style.color}35`}
          duration={4500}
          fuse="bottom"
          pauseOnHover
          closeButton
          onClose={() => setNotice((current) => current?.id === notice.id ? null : current)}
        />
      )}
    </ToastContext.Provider>
  );
}

export function useToast() {
  const context = useContext(ToastContext);
  if (!context) throw new Error("useToast harus digunakan di dalam ToastProvider.");
  return context.showToast;
}
