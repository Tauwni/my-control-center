import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AlertTriangle, CheckCircle2, CircleDashed, FlaskConical, Info, Loader2, TriangleAlert, XCircle } from "lucide-react";
import { Area, AreaChart, ResponsiveContainer, Tooltip, YAxis } from "recharts";
import { NA } from "../lib/format";

export function Card({ title, icon, actions, children, className = "", pad = true }: { title?: ReactNode; icon?: ReactNode; actions?: ReactNode; children: ReactNode; className?: string; pad?: boolean }) {
  return (
    <section className={`card fade-in ${className}`}>
      {(title || actions) && (
        <header className="flex items-center justify-between gap-3 px-5 pt-4 pb-2">
          <h3 className="flex items-center gap-2 text-sm font-semibold tracking-wide text-fg/90">
            {icon && <span className="text-primary">{icon}</span>}
            {title}
          </h3>
          <div className="flex items-center gap-2">{actions}</div>
        </header>
      )}
      <div className={pad ? "px-5 pb-5 pt-2" : ""}>{children}</div>
    </section>
  );
}

export function PageHeader({ title, subtitle, icon, actions }: { title: string; subtitle?: string; icon?: ReactNode; actions?: ReactNode }) {
  return (
    <div className="mb-5 flex items-end justify-between gap-4">
      <div className="flex items-center gap-3">
        {icon && <div className="grid h-11 w-11 place-items-center rounded-2xl bg-primary/15 text-primary">{icon}</div>}
        <div>
          <h1 className="font-display text-2xl font-semibold tracking-tight">{title}</h1>
          {subtitle && <p className="text-sm text-muted">{subtitle}</p>}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">{actions}</div>
    </div>
  );
}

type BtnKind = "primary" | "ghost" | "danger" | "soft";
export function Button({ children, onClick, kind = "soft", busy, disabled, title, icon, small, submit }: { children?: ReactNode; onClick?: () => void; kind?: BtnKind; busy?: boolean; disabled?: boolean; title?: string; icon?: ReactNode; small?: boolean; submit?: boolean }) {
  const styles: Record<BtnKind, string> = {
    primary: "bg-primary text-white hover:brightness-110 shadow-[var(--glow)]",
    soft: "bg-panel2 hover:bg-white/10 border border-line",
    ghost: "hover:bg-white/5 text-muted hover:text-fg",
    danger: "bg-bad/15 text-badtext hover:bg-bad/25 border border-bad/30",
  };
  return (
    <button
      type={submit ? "submit" : "button"}
      title={title}
      disabled={disabled || busy}
      onClick={onClick}
      className={`inline-flex items-center justify-center gap-2 rounded-xl font-medium transition disabled:cursor-not-allowed disabled:opacity-40 ${small ? "px-2.5 py-1 text-xs" : "px-3.5 py-2 text-sm"} ${styles[kind]}`}
    >
      {busy ? <Loader2 size={small ? 13 : 16} className="animate-spin" /> : icon}
      {children}
    </button>
  );
}

export function Toggle({ checked, onChange, label, name, disabled }: { checked: boolean; name?: string; onChange: (v: boolean) => void; label?: ReactNode; disabled?: boolean }) {
  return (
    <label className={`flex items-center gap-3 ${disabled ? "opacity-40" : "cursor-pointer"}`}>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={name}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={`relative h-6 w-11 shrink-0 rounded-full transition ${checked ? "bg-primary" : "bg-white/15"}`}
      >
        <span className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${checked ? "left-[1.35rem]" : "left-0.5"}`} />
      </button>
      {label && <span className="text-sm">{label}</span>}
    </label>
  );
}

export function Slider({ value, onChange, min = 0, max = 100, step = 1, label, unit = "" }: { value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number; label?: string; unit?: string }) {
  return (
    <div>
      {label && (
        <div className="mb-1 flex justify-between text-xs text-muted">
          <span>{label}</span>
          <span className="text-fg">{value}{unit}</span>
        </div>
      )}
      <input type="range" aria-label={label} min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
    </div>
  );
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <label className="flex flex-col gap-1.5">
      <span className="text-xs font-medium text-muted">{label}</span>
      {children}
      {hint && <span className="text-[11px] text-muted/80">{hint}</span>}
    </label>
  );
}

export type Avail = "ok" | "partial" | "missing" | "error" | "experimental" | "off";
export function StatusBadge({ status, children }: { status: Avail; children?: ReactNode }) {
  const map: Record<Avail, [string, ReactNode, string]> = {
    ok: ["bg-ok/15 text-green-300 border-ok/30", <CheckCircle2 size={13} />, "Disponible"],
    partial: ["bg-warn/15 text-amber-300 border-warn/30", <AlertTriangle size={13} />, "Partiel"],
    missing: ["bg-white/5 text-muted border-line", <CircleDashed size={13} />, "Indisponible"],
    error: ["bg-bad/15 text-badtext border-bad/30", <XCircle size={13} />, "Erreur"],
    experimental: ["bg-secondary/15 text-violet-300 border-secondary/30", <FlaskConical size={13} />, "Expérimental"],
    off: ["bg-white/5 text-muted border-line", <CircleDashed size={13} />, "Arrêté"],
  };
  const [cls, icon, text] = map[status];
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-xs font-medium ${cls}`}>
      {icon}
      {children ?? text}
    </span>
  );
}

export function Notice({ kind = "info", children, title }: { kind?: "info" | "warn" | "error" | "experimental"; children: ReactNode; title?: string }) {
  const map = {
    info: ["border-sky-400/25 bg-sky-400/5 text-sky-200", <Info size={16} />],
    warn: ["border-warn/30 bg-warn/5 text-amber-200", <AlertTriangle size={16} />],
    error: ["border-bad/30 bg-bad/5 text-badtext", <XCircle size={16} />],
    experimental: ["border-secondary/30 bg-secondary/5 text-violet-200", <FlaskConical size={16} />],
  } as const;
  const [cls, icon] = map[kind];
  return (
    <div className={`flex gap-3 rounded-xl border px-4 py-3 text-sm ${cls}`}>
      <span className="mt-0.5 shrink-0">{icon}</span>
      <div className="space-y-1">
        {title && <div className="font-semibold">{title}</div>}
        <div className="text-fg/80">{children}</div>
      </div>
    </div>
  );
}

/** Circular gauge. value null => "indisponible". */
export function Gauge({ value, max = 100, label, unit = "%", color = "var(--primary)", size = 120, sub }: { value: number | null | undefined; max?: number; label: string; unit?: string; color?: string; size?: number; sub?: ReactNode }) {
  const r = 42;
  const c = 2 * Math.PI * r;
  const v = value === null || value === undefined ? null : Math.max(0, Math.min(max, value));
  const frac = v === null ? 0 : v / max;
  // The glow uses a filter with a fixed region covering the whole dial: the default region
  // follows the arc's bounding box and visibly cut the glow ("square" edges).
  const fid = `glow${useId().replace(/:/g, "")}`;
  return (
    <div className="flex flex-col items-center gap-1">
      <div className="relative" style={{ width: size, height: size }}>
        <svg width={size} height={size} viewBox="0 0 100 100" className="-rotate-90" overflow="visible">
          <defs>
            <filter id={fid} filterUnits="userSpaceOnUse" x="-10" y="-10" width="120" height="120">
              <feGaussianBlur in="SourceGraphic" stdDeviation="2.6" result="b" />
              <feMerge>
                <feMergeNode in="b" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
          </defs>
          <circle cx="50" cy="50" r={r} fill="none" stroke="rgba(255,255,255,0.07)" strokeWidth="8" />
          {frac > 0 && (
            <circle cx="50" cy="50" r={r} fill="none" stroke={color} strokeWidth="8" strokeLinecap="round" strokeDasharray={`${c * frac} ${c}`} filter={`url(#${fid})`} style={{ transition: "stroke-dasharray .35s ease" }} />
          )}
        </svg>
        <div className="absolute inset-0 grid place-items-center">
          <span className="font-display text-xl font-semibold tabular-nums">{v === null ? NA : `${Math.round(v)}`}<span className="text-xs text-muted">{v === null ? "" : unit}</span></span>
        </div>
      </div>
      <div className="text-center">
        <div className="text-xs font-medium text-muted">{label}</div>
        {sub && <div className="text-[11px] text-muted/80">{sub}</div>}
      </div>
    </div>
  );
}

export function Stat({ label, value, sub, accent }: { label: string; value: ReactNode; sub?: ReactNode; accent?: string }) {
  return (
    <div className="rounded-xl border border-line bg-panel2/60 px-4 py-3">
      <div className="text-[11px] font-medium uppercase tracking-wider text-muted">{label}</div>
      <div className="mt-1 font-display text-lg font-semibold tabular-nums" style={accent ? { color: accent } : undefined}>{value}{(accent === "var(--danger)" || accent === "var(--warn)") && <TriangleAlert size={15} className="ml-2 inline -translate-y-px" aria-label={accent === "var(--danger)" ? "Trop élevé" : "Élevé"} />}</div>
      {sub && <div className="text-xs text-muted">{sub}</div>}
    </div>
  );
}

export function Bar({ value, max = 100, color = "var(--primary)" }: { value: number | null | undefined; max?: number; color?: string }) {
  const f = value === null || value === undefined ? 0 : Math.max(0, Math.min(1, value / max));
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/7">
      <div className="h-full w-full origin-left rounded-full transition-transform duration-300" style={{ transform: `scaleX(${f})`, background: color }} />
    </div>
  );
}

/** Default label + formatting for the live series (MiniPoint keys). */
const SERIES: Record<string, { label: string; fmt: (v: number) => string }> = {
  cpu: { label: "CPU", fmt: (v) => `${v.toFixed(0)} %` },
  gpu: { label: "GPU", fmt: (v) => `${v.toFixed(0)} %` },
  ram: { label: "RAM", fmt: (v) => `${v.toFixed(0)} %` },
  cpu_temp: { label: "Température CPU", fmt: (v) => `${v.toFixed(0)} °C` },
  gpu_temp: { label: "Température GPU", fmt: (v) => `${v.toFixed(0)} °C` },
  rx: { label: "Réception", fmt: (v) => (v >= 1e6 ? `${(v / 1e6).toFixed(1)} Mo/s` : `${(v / 1e3).toFixed(0)} Ko/s`) },
  tx: { label: "Envoi", fmt: (v) => (v >= 1e6 ? `${(v / 1e6).toFixed(1)} Mo/s` : `${(v / 1e3).toFixed(0)} Ko/s`) },
};

function SparkTip({ active, payload, k, label, fmt }: { active?: boolean; payload?: { value?: number; payload?: Record<string, unknown> }[]; k: string; label?: string; fmt?: (v: number) => string }) {
  if (!active || !payload?.length) return null;
  const v = payload[0].value;
  const ts = payload[0].payload?.ts as number | undefined;
  const meta = SERIES[k];
  const f = fmt ?? meta?.fmt ?? ((x: number) => x.toFixed(1));
  const ago = ts ? Math.max(0, Math.round((Date.now() - ts) / 1000)) : null;
  return (
    <div className="rounded-lg border border-white/10 bg-[#151821]/95 px-2.5 py-1.5 text-xs shadow-xl">
      <div className="font-semibold text-fg">{label ?? meta?.label ?? k} : {v == null ? "—" : f(v)}</div>
      {ts && <div className="text-muted">{new Date(ts).toLocaleTimeString("fr-FR")}{ago != null ? ` · il y a ${ago < 60 ? `${ago} s` : `${Math.round(ago / 60)} min`}` : ""}</div>}
    </div>
  );
}

export function Spark({ data, k, color = "var(--primary)", max, height = 50, label, fmt }: { data: Record<string, unknown>[]; k: string; color?: string; max?: number; height?: number; label?: string; fmt?: (v: number) => string }) {
  const id = `g-${k}-${color.replace(/[^a-z0-9]/gi, "")}`;
  return (
    <div style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 2, right: 0, bottom: 0, left: 0 }}>
          <defs>
            <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={color} stopOpacity={0.45} />
              <stop offset="100%" stopColor={color} stopOpacity={0} />
            </linearGradient>
          </defs>
          <YAxis hide domain={[0, max ?? "auto"]} />
          <Tooltip content={<SparkTip k={k} label={label} fmt={fmt} />} cursor={{ stroke: "rgba(255,255,255,.25)", strokeWidth: 1 }} isAnimationActive={false} wrapperStyle={{ outline: "none", zIndex: 30 }} />
          <Area type="monotone" dataKey={k} stroke={color} strokeWidth={1.6} fill={`url(#${id})`} isAnimationActive={false} connectNulls activeDot={{ r: 3.5, strokeWidth: 0, fill: color }} />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}

export function Tabs<T extends string>({ tabs, value, onChange }: { tabs: { id: T; label: string; icon?: ReactNode }[]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="mb-4 inline-flex gap-1 rounded-xl border border-line bg-panel p-1">
      {tabs.map((t) => (
        <button key={t.id} aria-pressed={value === t.id} onClick={() => onChange(t.id)} className={`flex items-center gap-2 rounded-lg px-3.5 py-1.5 text-sm transition ${value === t.id ? "bg-primary/20 text-fg" : "text-muted hover:text-fg"}`}>
          {t.icon}
          {t.label}
        </button>
      ))}
    </div>
  );
}

/** Window above the page: Escape closes it, Tab stays inside, focus goes back where it was. */
function Dialog({ label, width, onClose, children }: { label: string; width: number; onClose: () => void; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const items = () => [...(box.current?.querySelectorAll<HTMLElement>("button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href]") ?? [])];
    if (!box.current?.contains(document.activeElement)) (items()[0] ?? box.current)?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.stopPropagation(); close.current(); }
      if (e.key !== "Tab") return;
      const l = items();
      if (!l.length) return e.preventDefault();
      const i = l.indexOf(document.activeElement as HTMLElement);
      if (e.shiftKey ? i <= 0 : i === l.length - 1 || i < 0) { e.preventDefault(); l[e.shiftKey ? l.length - 1 : 0].focus(); }
    };
    document.addEventListener("keydown", key);
    return () => { document.removeEventListener("keydown", key); before?.focus(); };
  }, []);
  return createPortal(
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/60 backdrop-blur-sm" onClick={(e) => { e.stopPropagation(); onClose(); }}>
      <div ref={box} role="dialog" aria-modal="true" aria-label={label} tabIndex={-1} className="card max-h-[85vh] max-w-[92vw] overflow-auto p-6 fade-in" style={{ width }} onClick={(e) => e.stopPropagation()}>{children}</div>
    </div>,
    document.body,
  );
}

export function Confirm({ text, onConfirm, children, kind = "danger" }: { text: string; onConfirm: () => void; children: (open: () => void) => ReactNode; kind?: BtnKind }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      {children(() => setOpen(true))}
      {open && (
        <Dialog label="Confirmation" width={420} onClose={() => setOpen(false)}>
            <div className="mb-5 flex gap-3 text-sm">{kind === "danger" && <TriangleAlert size={20} className="mt-0.5 shrink-0 text-bad" aria-label="Attention" />}<p>{text}</p></div>
            <div className="flex justify-end gap-2">
              <Button kind="ghost" onClick={() => setOpen(false)}>Annuler</Button>
              <Button kind={kind} onClick={() => { setOpen(false); onConfirm(); }}>Confirmer</Button>
            </div>
        </Dialog>
      )}
    </>
  );
}

export function Modal({ open, onClose, title, children, width = 560 }: { open: boolean; onClose: () => void; title: string; children: ReactNode; width?: number }) {
  if (!open) return null;
  return (
    <Dialog label={title} width={width} onClose={onClose}>
        <h3 className="mb-4 font-display text-lg font-semibold">{title}</h3>
        {children}
    </Dialog>
  );
}

export function Empty({ icon, title, children }: { icon?: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 py-10 text-center text-muted">
      {icon && <div className="mb-1 opacity-60">{icon}</div>}
      <div className="font-medium text-fg/80">{title}</div>
      {children && <div className="max-w-md text-sm">{children}</div>}
    </div>
  );
}

export function KV({ rows }: { rows: [ReactNode, ReactNode][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
      {rows.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt className="text-muted">{k}</dt>
          <dd className="selectable text-right tabular-nums">{v}</dd>
        </div>
      ))}
    </dl>
  );
}
