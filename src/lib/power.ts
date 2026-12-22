// Electricity: same estimate as src-tauri/src/energy.rs for the live display, and before / after comparison.
import type { GameSession, PowerCfg, Snapshot } from "./api";

/** Power right now. null = one of the two sensors is missing: no total is invented. */
export function liveWatts(s: Pick<Snapshot, "cpu" | "gpu">, c: PowerCfg): { cpu: number; gpu: number; other: number; total: number } | null {
  const cpu = s.cpu.power, gpu = s.gpu.power;
  if (cpu == null || gpu == null || cpu <= 0) return null;
  const total = (cpu + gpu + c.base_w) / (Math.min(100, Math.max(50, c.psu_efficiency)) / 100);
  return { cpu, gpu, other: total - cpu - gpu, total };
}

const HHMM = /^([01]?\d|2[0-3]):[0-5]\d$/;
export const validRange = (r: { from: string; to: string }) => HHMM.test(r.from) && HHMM.test(r.to) && r.from !== r.to;

/** The regulated price changes on 1 February 2027: remind it once the prices date from before. */
export const priceOutdated = (date: string, now = new Date()) => date < "2027-02-01" && now >= new Date(2027, 1, 1);

export interface Side { sessions: number; minutes: number; fps: number; low: number | null; temp: number | null; watts: number | null }
export type Comparison =
  | { state: "none" }
  | { state: "short"; changes: string[]; before: number; after: number }
  | { state: "ok"; changes: string[]; before: Side; after: Side; sure: boolean };

/** One FPS measurement every 3 s: 10 minutes on each side to compare, two sessions of each to conclude. */
const MIN_SAMPLES = 200;

type Sets = Record<string, number>;
const parse = (s: string | null): Sets | null => { try { return s ? (JSON.parse(s) as Sets) : null; } catch { return null; } };
const same = (a: Sets, b: Sets) => Object.keys({ ...a, ...b }).every((k) => a[k] === b[k]);

function side(l: GameSession[]): Side {
  const n = l.reduce((a, s) => a + s.fps_n, 0);
  const mean = (f: (s: GameSession) => number | null) => {
    const v = l.filter((s) => f(s) != null);
    const w = v.reduce((a, s) => a + s.fps_n, 0);
    return w ? v.reduce((a, s) => a + f(s)! * s.fps_n, 0) / w : null;
  };
  return { sessions: l.length, minutes: (n * 3) / 60, fps: mean((s) => s.avg_fps) ?? 0, low: mean((s) => s.low_fps), temp: mean((s) => s.avg_gpu_temp), watts: mean((s) => s.avg_w) };
}

/** Sessions since the last change of settings, against those just before it (history: most recent first). */
export function compareSettings(history: GameSession[]): Comparison {
  const l = history.filter((s) => s.end != null && s.fps_n > 0).map((s) => ({ s, sets: parse(s.amd) })).filter((x): x is { s: GameSession; sets: Sets } => !!x.sets);
  if (!l.length) return { state: "none" };
  const now = l[0].sets;
  const i = l.findIndex((x) => !same(x.sets, now));
  if (i < 0) return { state: "none" };
  const old = l[i].sets;
  const after = l.slice(0, i).map((x) => x.s);
  const rest = l.slice(i);
  const end = rest.findIndex((x) => !same(x.sets, old));
  const before = (end < 0 ? rest : rest.slice(0, end)).map((x) => x.s);
  const changes = Object.keys({ ...old, ...now }).filter((k) => old[k] !== now[k]);
  const a = side(before), b = side(after);
  if (a.minutes * 20 < MIN_SAMPLES || b.minutes * 20 < MIN_SAMPLES) return { state: "short", changes, before: a.minutes, after: b.minutes };
  return { state: "ok", changes, before: a, after: b, sure: a.sessions >= 2 && b.sessions >= 2 };
}
