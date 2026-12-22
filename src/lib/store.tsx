import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { alertColors } from "./colors";
import { rememberLook } from "./splash";
import { call, isTauri, type AppConfig, type MiniPoint, type Snapshot, type StaticInfo } from "./api";

// ---------------------------------------------------------------- toasts

export interface Toast { id: number; kind: "ok" | "error" | "info" | "warn"; text: string }
interface ToastCtx { push: (kind: Toast["kind"], text: string) => void; toasts: Toast[]; dismiss: (id: number) => void }
const ToastContext = createContext<ToastCtx>({ push: () => {}, toasts: [], dismiss: () => {} });
export const useToast = () => useContext(ToastContext);

// ---------------------------------------------------------------- config

interface ConfigCtx {
  cfg: AppConfig | null;
  /** Mutate a draft and persist it. */
  update: (fn: (draft: AppConfig) => void) => Promise<void>;
  replace: (c: AppConfig) => void;
}
const ConfigContext = createContext<ConfigCtx>({ cfg: null, update: async () => {}, replace: () => {} });
export const useConfig = () => useContext(ConfigContext);

// ---------------------------------------------------------------- live data

interface LiveCtx { snap: Snapshot | null; recent: MiniPoint[]; rpRunning: boolean }
const LiveContext = createContext<LiveCtx>({ snap: null, recent: [], rpRunning: false });
export const useLive = () => useContext(LiveContext);

export function applyAppearance(c: AppConfig["appearance"]) {
  const root = document.documentElement;
  const body = document.body;
  const alpha = Math.max(0.3, Math.min(1, c.transparency));
  const themes: Record<string, { bg: string; panel: string; panel2: string }> = {
    dark: { bg: "#0b0d12", panel: `rgba(20,23,32,${alpha})`, panel2: `rgba(30,34,46,${Math.min(1, alpha + 0.05)})` },
    amoled: { bg: "#000000", panel: `rgba(10,10,12,${alpha})`, panel2: `rgba(20,20,24,${Math.min(1, alpha + 0.05)})` },
    minimal: { bg: "#15171c", panel: `rgba(28,30,36,${alpha})`, panel2: `rgba(38,40,47,${Math.min(1, alpha + 0.05)})` },
  };
  const t = themes[c.theme] ?? {
    bg: c.background,
    panel: `color-mix(in srgb, ${c.background} 70%, rgba(255,255,255,${(1 - alpha) * 0.15 + 0.06}))`,
    panel2: `color-mix(in srgb, ${c.background} 60%, rgba(255,255,255,0.12))`,
  };
  rememberLook({ primary: c.primary, secondary: c.secondary, bg: t.bg, animations: c.animations });
  root.style.setProperty("--bg", t.bg);
  root.style.setProperty("--panel", t.panel);
  root.style.setProperty("--panel2", t.panel2);
  root.style.setProperty("--primary", c.primary);
  root.style.setProperty("--secondary", c.secondary);
  const alerts = alertColors(c.primary);
  root.style.setProperty("--danger", alerts.danger);
  root.style.setProperty("--warn", alerts.warn);
  root.style.setProperty("--gap", c.density === "compact" ? "0.6rem" : "1rem");
  root.style.fontSize = `${Math.round(16 * c.scale)}px`;
  body.className = [`theme-${c.theme}`, c.animations ? "" : "no-anim", c.density === "compact" ? "dense" : ""].join(" ");
}

export function AppProviders({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextId = useRef(1);
  const push = useCallback((kind: Toast["kind"], text: string) => {
    const id = nextId.current++;
    setToasts((t) => [...t.slice(-4), { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "error" ? 7000 : 4000);
  }, []);
  const dismiss = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);

  const [cfg, setCfg] = useState<AppConfig | null>(null);
  const cfgRef = useRef<AppConfig | null>(null);
  useEffect(() => {
    if (!isTauri) return;
    call<AppConfig>("get_config").then((c) => {
      cfgRef.current = c;
      setCfg(c);
      applyAppearance(c.appearance);
    });
  }, []);
  const update = useCallback(async (fn: (d: AppConfig) => void) => {
    if (!cfgRef.current) return;
    const draft: AppConfig = structuredClone(cfgRef.current);
    fn(draft);
    cfgRef.current = draft;
    setCfg(draft);
    applyAppearance(draft.appearance);
    try {
      await call("save_config", { cfg: draft });
    } catch (e) {
      push("error", `Sauvegarde impossible : ${e}`);
    }
  }, [push]);
  // Keep backend-owned runtime fields (active profiles) in sync.
  useEffect(() => {
    if (!isTauri) return;
    const t = setInterval(() => {
      call<AppConfig>("get_config").then((c) => {
        const cur = cfgRef.current;
        if (!cur) return;
        if (cur.rgb.active_profile === c.rgb.active_profile && cur.cooling.active_profile === c.cooling.active_profile && cur.amd.active_profile === c.amd.active_profile && cur.remote_play.active_profile === c.remote_play.active_profile) return;
        const next = structuredClone(cur);
        next.rgb.active_profile = c.rgb.active_profile;
        next.cooling.active_profile = c.cooling.active_profile;
        next.amd.active_profile = c.amd.active_profile;
        next.remote_play.active_profile = c.remote_play.active_profile;
        cfgRef.current = next;
        setCfg(next);
      }).catch(() => {});
    }, 3000);
    return () => clearInterval(t);
  }, []);
  const replace = useCallback((c: AppConfig) => {
    cfgRef.current = c;
    setCfg(c);
    applyAppearance(c.appearance);
  }, []);

  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [recent, setRecent] = useState<MiniPoint[]>([]);
  const [rpRunning, setRpRunning] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    call<MiniPoint[]>("get_recent").then(setRecent);
    call<Snapshot>("get_snapshot").then((s) => s.ts && setSnap(s));
    const un: Promise<() => void>[] = [
      listen<Snapshot>("snapshot", (e) => {
        const s = e.payload;
        setSnap(s);
        setRecent((r) => {
          const p: MiniPoint = { ts: s.ts, cpu: s.cpu.load, gpu: s.gpu.load, cpu_temp: s.cpu.temp, gpu_temp: s.gpu.temp, ram: s.ram.percent, rx: s.net_rx_bps, tx: s.net_tx_bps, watts: s.cpu.power != null && s.gpu.power != null ? s.cpu.power + s.gpu.power : null };
          const next = r.length >= 600 ? r.slice(r.length - 599) : r.slice();
          next.push(p);
          return next;
        });
      }),
      listen<string>("alert", (e) => push("warn", e.payload)),
      listen<string>("toast", (e) => push("info", e.payload)),
      listen<boolean>("remoteplay", (e) => setRpRunning(e.payload)),
      listen<{ rule: string; results: string[]; simulated: boolean }>("automation", (e) => {
        if (cfgRef.current?.notifications.automation_toasts) push("info", `${e.payload.rule} : ${e.payload.results.join(", ")}`);
      }),
      listen<{ event: string; name?: string }>("game", (e) => {
        if (e.payload.event === "start" && e.payload.name) push("info", `Jeu détecté : ${e.payload.name}`);
      }),
      listen<{ game_id: string; name: string }>("crash", (e) =>
        push("warn", `${e.payload.name} s'est fermé sur un crash. Mes jeux > ${e.payload.name} > « Analyser les crashs » pour voir quoi régler.`),
      ),
    ];
    return () => { un.forEach((p) => p.then((f) => f())); };
  }, [push]);

  return (
    <ToastContext.Provider value={{ push, toasts, dismiss }}>
      <ConfigContext.Provider value={{ cfg, update, replace }}>
        <LiveContext.Provider value={{ snap, recent, rpRunning }}>{children}</LiveContext.Provider>
      </ConfigContext.Provider>
    </ToastContext.Provider>
  );
}

/** Run an async loader; returns [data, loading, error, reload]. */
export function useLoad<T>(fn: () => Promise<T>, deps: unknown[] = [], intervalMs = 0): [T | null, boolean, string, () => void] {
  const [data, setData] = useState<T | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const fnRef = useRef(fn);
  fnRef.current = fn;
  const reload = useCallback(() => {
    setLoading(true);
    fnRef.current()
      .then((d) => { setData(d); setError(""); })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);
  useEffect(() => {
    reload();
    if (intervalMs > 0) {
      const t = setInterval(() => fnRef.current().then(setData).catch(() => {}), intervalMs);
      return () => clearInterval(t);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return [data, loading, error, reload];
}

/** Wrap an action: shows a toast with the result or the error. */
export function useAction() {
  const { push } = useToast();
  const [busy, setBusy] = useState<string>("");
  const run = useCallback(async <T,>(key: string, fn: () => Promise<T>, okText?: (r: T) => string | undefined) => {
    setBusy(key);
    try {
      const r = await fn();
      const t = okText ? okText(r) : typeof r === "string" ? r : Array.isArray(r) ? r.join(" · ") : undefined;
      if (t) push(String(t).startsWith("[simulation]") ? "info" : "ok", t);
      return r;
    } catch (e) {
      push("error", String(e));
      return undefined;
    } finally {
      setBusy("");
    }
  }, [push]);
  return { run, busy };
}

/** GPU maker of this PC ("" while the system info is still loading). */
let vendorCache = "";
export function useGpuVendor(): string {
  const [v, setV] = useState(vendorCache);
  useEffect(() => {
    if (vendorCache) return;
    let stop = false;
    const tick = () => call<StaticInfo>("get_static_info").then((si) => {
      if (stop) return;
      if (si?.gpu_vendor) { vendorCache = si.gpu_vendor; setV(si.gpu_vendor); } else setTimeout(tick, 2000);
    });
    tick();
    return () => { stop = true; };
  }, []);
  return v;
}
