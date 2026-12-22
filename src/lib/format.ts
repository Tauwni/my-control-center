import { locale, currentLang } from "./i18n";
export const NA = "—";

export function num(v: number | null | undefined, digits = 0, unit = ""): string {
  if (v === null || v === undefined || Number.isNaN(v)) return NA;
  return `${v.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits })}${unit ? " " + unit : ""}`;
}

export function bytes(b: number | null | undefined, digits = 1): string {
  if (b === null || b === undefined) return NA;
  const u = currentLang() === "fr" ? ["o", "Ko", "Mo", "Go", "To"] : ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = b;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toLocaleString(locale(), { maximumFractionDigits: i === 0 ? 0 : digits })} ${u[i]}`;
}

export function rate(bps: number | null | undefined): string {
  if (bps === null || bps === undefined) return NA;
  return `${bytes(bps)}/s`;
}

export function duration(ms: number): string {
  const s = Math.floor(ms / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h > 0) return `${h} h ${m.toString().padStart(2, "0")}`;
  if (m > 0) return `${m} min`;
  return `${s} s`;
}

export function dateTime(ts: number): string {
  return new Date(ts).toLocaleString(locale(), { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });
}

export function time(ts: number): string {
  return new Date(ts).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

/** Color for a temperature value. */
export function tempColor(t: number | null | undefined, warn = 75, hot = 85): string {
  if (t === null || t === undefined) return "var(--muted)";
  if (t >= hot) return "var(--danger)";
  if (t >= warn) return "var(--warn)";
  return "#22c55e";
}

export function clamp(v: number, a: number, b: number) {
  return Math.max(a, Math.min(b, v));
}
