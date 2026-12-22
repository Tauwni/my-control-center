// Small live curve, drawn as one light SVG (about 120 points, redrawn every 5 s).
import { useId, useRef, useState } from "react";
import type { MiniPoint } from "../lib/api";
import { useCurve } from "../lib/live";
import { locale, t } from "../lib/i18n";

/** Default label + formatting for the live series (MiniPoint keys). */
const pct = (v: number) => `${v.toFixed(0)} %`, deg = (v: number) => `${v.toFixed(0)} °C`, net = (v: number) => (v >= 1e6 ? `${(v / 1e6).toFixed(1)} Mo/s` : `${(v / 1e3).toFixed(0)} Ko/s`);
const SERIES: Partial<Record<keyof MiniPoint, { label: string; fmt: (v: number) => string }>> = {
  cpu: { label: "CPU", fmt: pct }, gpu: { label: "GPU", fmt: pct }, ram: { label: "RAM", fmt: pct },
  cpu_temp: { label: t("Température CPU"), fmt: deg }, gpu_temp: { label: t("Température GPU"), fmt: deg },
  rx: { label: t("Réception"), fmt: net }, tx: { label: t("Envoi"), fmt: net }, watts: { label: t("Puissance mesurée"), fmt: (v) => `${v.toFixed(0)} W` },
};

export function Spark({ k, color = "var(--primary)", max, height = 50 }: { k: keyof MiniPoint; color?: string; max?: number; height?: number }) {
  const d = useCurve(k);
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<number | null>(null);
  if (d.length < 2) return <div style={{ height }} />;
  const t0 = d[0].ts, span = d[d.length - 1].ts - t0;
  const top = Math.max(max ?? Math.max(...d.map((p) => p.v)) * 1.08, 1e-6);
  const x = (ts: number) => ((ts - t0) / span) * 1000;
  const y = (v: number) => 98 - (Math.min(v, top) / top) * 96;
  const line = d.map((p, i) => `${i ? "L" : "M"}${x(p.ts).toFixed(1)} ${y(p.v).toFixed(2)}`).join("");
  const p = at == null ? null : d.reduce((a, b) => (Math.abs(b.ts - at) < Math.abs(a.ts - at) ? b : a));
  const s = SERIES[k]!;
  const ago = p ? Math.max(0, Math.round((Date.now() - p.ts) / 1000)) : 0;
  return (
    <div ref={box} className="relative" style={{ height }} onPointerLeave={() => setAt(null)}
      onPointerMove={(e) => { const r = box.current!.getBoundingClientRect(); setAt(t0 + ((e.clientX - r.left) / r.width) * span); }}>
      <svg width="100%" height="100%" viewBox="0 0 1000 100" preserveAspectRatio="none" aria-hidden className="block">
        <defs><linearGradient id={id} x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor={color} stopOpacity={0.45} /><stop offset="100%" stopColor={color} stopOpacity={0} /></linearGradient></defs>
        <path d={`${line}L1000 100L0 100Z`} fill={`url(#${id})`} />
        <path d={line} fill="none" stroke={color} strokeWidth={1.6} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
      </svg>
      {p && (
        <>
          <div className="pointer-events-none absolute inset-y-0 w-px bg-white/25" style={{ left: `${x(p.ts) / 10}%` }} />
          <div className="pointer-events-none absolute h-[7px] w-[7px] -translate-x-1/2 -translate-y-1/2 rounded-full" style={{ left: `${x(p.ts) / 10}%`, top: `${y(p.v)}%`, background: color }} />
          <div className={`pointer-events-none absolute top-0 z-30 whitespace-nowrap rounded-lg border border-white/10 bg-[#151821]/95 px-2.5 py-1.5 text-xs shadow-xl ${x(p.ts) > 500 ? "-translate-x-[calc(100%+10px)]" : "translate-x-2.5"}`} style={{ left: `${x(p.ts) / 10}%` }}>
            <div className="font-semibold text-fg">{s.label} : {s.fmt(p.v)}</div>
            <div className="text-muted">{t("{0} · il y a {1}", new Date(p.ts).toLocaleTimeString(locale()), ago < 60 ? `${ago} s` : `${Math.round(ago / 60)} min`)}</div>
          </div>
        </>
      )}
    </div>
  );
}
