// Points of the small curves.
export interface Dot { ts: number; v: number }

/** Average per slice of time, over the `span` before the last measure. Slices without measure are left out. */
export function buckets<P extends { ts: number }>(list: P[], k: keyof P, span: number, n: number): Dot[] {
  if (!list.length) return [];
  const step = span / n;
  const from = Math.floor((list[list.length - 1].ts - span) / step) * step;
  const sum = new Map<number, [number, number]>();
  for (const p of list) {
    const v = p[k];
    if (p.ts < from || typeof v !== "number") continue;
    const i = Math.floor((p.ts - from) / step);
    const s = sum.get(i);
    if (s) { s[0] += v; s[1]++; } else sum.set(i, [v, 1]);
  }
  return [...sum].sort((a, b) => a[0] - b[0]).map(([i, [t, c]]) => ({ ts: from + (i + 0.5) * step, v: t / c }));
}
