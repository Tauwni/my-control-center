// Live measurements, outside React state: a component is only drawn again when the values it reads change.
import { useMemo, useRef, useSyncExternalStore } from "react";
import type { MiniPoint, Snapshot } from "./api";
import { buckets } from "./spark";

const SPAN = 600_000;
let snap: Snapshot | null = null;
let recent: MiniPoint[] = [];
let rpRunning = false;
let asleep = false;
/** changes every 5 s at most: the curves have one point per 5 s, drawing them more often shows nothing new */
let curve = 0;
const subs = new Set<() => void>();
const wake = new Set<() => void>();

const tell = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

export function pushSnapshot(s: Snapshot) {
  snap = s;
  recent.push({ ts: s.ts, cpu: s.cpu.load, gpu: s.gpu.load, cpu_temp: s.cpu.temp, gpu_temp: s.gpu.temp, ram: s.ram.percent, rx: s.net_rx_bps, tx: s.net_tx_bps, watts: s.cpu.power != null && s.gpu.power != null ? s.cpu.power + s.gpu.power : null });
  if (recent[0].ts < s.ts - SPAN - 60_000) recent = recent.filter((p) => p.ts >= s.ts - SPAN);
  curve = Math.floor(s.ts / 5000);
  tell();
}
export function setRecent(r: MiniPoint[]) { recent = r; curve = -Math.random(); tell(); }
export function setRpRunning(v: boolean) { rpRunning = v; tell(); }

/** Window minimized: nothing is drawn, nothing is asked to the app. */
export function setAsleep(v: boolean) {
  if (v === asleep) return;
  asleep = v;
  document.body.classList.toggle("asleep", v);
  if (!v) wake.forEach((f) => f());
}
export const isAsleep = () => asleep;
export const onWake = (f: () => void) => { wake.add(f); return () => { wake.delete(f); }; };

const equal = (a: unknown, b: unknown) => Object.is(a, b) || (typeof a === "object" && typeof b === "object" && JSON.stringify(a) === JSON.stringify(b));

/** Part of the live measurements. Give rounded values: the component is drawn again only when they change. */
export function useSnap<T>(sel: (s: Snapshot) => T): T | null {
  const last = useRef<T | null>(null);
  return useSyncExternalStore(subscribe, () => {
    const v = snap ? sel(snap) : null;
    if (!equal(v, last.current)) last.current = v;
    return last.current;
  });
}
export const useRpRunning = () => useSyncExternalStore(subscribe, () => rpRunning);

/** The last 10 minutes of one measurement, averaged every 5 s. */
export function useCurve(k: keyof MiniPoint) {
  const v = useSyncExternalStore(subscribe, () => curve);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => buckets(recent, k, SPAN, 120), [v, k]);
}
