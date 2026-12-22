import { useEffect, useState, type ReactNode } from "react";
import {
  Activity, Bot, Copy, Cpu, Fan, FlaskConical, Gamepad2, Gauge, House, Image, LayoutDashboard, Minus, Monitor, Palette, Settings as SettingsIcon, Square, X, Zap,
  Code2,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useConfig, useGpuVendor, useLive, useToast } from "./lib/store";
import NvidiaCenter from "./pages/NvidiaCenter";
import { isTauri } from "./lib/api";
import Home from "./pages/Home";
import Dashboard from "./pages/Dashboard";
import Hardware from "./pages/Hardware";
import Cooling from "./pages/Cooling";
import RgbStudio from "./pages/RgbStudio";
import GamingHub from "./pages/GamingHub";
import AmdCenter from "./pages/AmdCenter";
import WallpaperStudio from "./pages/WallpaperStudio";
import WindowsManager from "./pages/WindowsManager";
import PlayStation from "./pages/PlayStation";
import Automation from "./pages/Automation";
import Statistics from "./pages/Statistics";
import Settings from "./pages/Settings";
import StorageAnalyzer from "./pages/StorageAnalyzer";
import Developer from "./pages/Developer";
import { call } from "./lib/api";
import { FirstRun } from "./components/Setup";
import { UpdateBanner } from "./components/Updates";

export type PageId = "home" | "dashboard" | "hardware" | "cooling" | "rgb" | "gaming" | "amd" | "wallpaper" | "windows" | "playstation" | "automation" | "stats" | "settings" | "developer";

const NAV: { id: PageId; label: string; icon: ReactNode }[] = [
  { id: "home", label: "Accueil", icon: <House size={18} /> },
  { id: "dashboard", label: "Dashboard", icon: <LayoutDashboard size={18} /> },
  { id: "hardware", label: "Hardware", icon: <Cpu size={18} /> },
  { id: "cooling", label: "Cooling", icon: <Fan size={18} /> },
  { id: "rgb", label: "RGB Studio", icon: <Palette size={18} /> },
  { id: "gaming", label: "Gaming Hub", icon: <Gamepad2 size={18} /> },
  { id: "amd", label: "AMD Center", icon: <Zap size={18} /> },
  { id: "wallpaper", label: "Wallpaper Studio", icon: <Image size={18} /> },
  { id: "windows", label: "Windows Manager", icon: <Monitor size={18} /> },
  { id: "playstation", label: "PlayStation Center", icon: <PsIcon /> },
  { id: "automation", label: "Automation Center", icon: <Bot size={18} /> },
  { id: "stats", label: "Statistics", icon: <Activity size={18} /> },
  { id: "settings", label: "Settings", icon: <SettingsIcon size={18} /> },
];

function PsIcon() {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden>
      <path d="M9.5 4.2v14.6l3.3 1.05V7.6c0-.6.27-1 .7-.86.56.16.67.7.67 1.3v4.9c2.06 1 3.68 0 3.68-2.66 0-2.73-.95-3.94-3.75-4.9-1.1-.37-3.15-1-4.6-1.18zM13.2 17.6l5.3-1.9c.6-.22.69-.52.2-.68-.48-.16-1.36-.12-1.96.1l-3.54 1.26v-2.03l.2-.07s1.03-.36 2.47-.52c1.44-.16 3.2.02 4.59.55 1.56.5 1.73 1.23 1.34 1.73-.4.5-1.37.86-1.37.86l-7.23 2.6zM3.2 17.4c-1.6-.45-1.87-1.39-1.14-1.93.67-.5 1.82-.87 1.82-.87l4.73-1.69v1.92l-3.4 1.22c-.6.22-.7.52-.21.68.48.16 1.36.12 1.96-.1l1.65-.6v1.72l-.33.06c-1.66.27-3.43.16-5.08-.41z" />
    </svg>
  );
}

/** Window title bar drawn by the app (the Windows one is hidden): drag zone + minimize / maximize / close. */
function TitleBar({ title }: { title: string }) {
  const [max, setMax] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    const w = getCurrentWindow();
    const sync = () => w.isMaximized().then(setMax).catch(() => undefined);
    sync();
    const un = w.onResized(sync);
    return () => { un.then((f) => f()); };
  }, []);
  const act = (fn: (w: ReturnType<typeof getCurrentWindow>) => Promise<void>) => () => { if (isTauri) fn(getCurrentWindow()).catch(() => undefined); };
  const btn = "grid h-full w-12 place-items-center text-muted transition hover:bg-white/10 hover:text-fg";
  return (
    <div className="flex h-9 shrink-0 select-none items-stretch border-b border-line bg-black/30" data-tauri-drag-region>
      <div className="pointer-events-none flex items-center px-4 text-xs text-muted" data-tauri-drag-region>{title}</div>
      <div className="flex-1" data-tauri-drag-region />
      <button className={btn} title="Réduire" onClick={act((w) => w.minimize())}><Minus size={15} /></button>
      <button className={btn} title={max ? "Restaurer" : "Agrandir"} onClick={act((w) => w.toggleMaximize())}>{max ? <Copy size={13} className="-scale-x-100" /> : <Square size={13} />}</button>
      <button className={`${btn} hover:!bg-red-600 hover:!text-white`} title="Fermer" onClick={act((w) => w.close())}><X size={16} /></button>
    </div>
  );
}

export default function App() {
  const [page, setPageRaw] = useState<PageId>("home");
  const [gameId, setGameId] = useState<string | null>(null);
  const [storageRoot, setStorageRoot] = useState<string | null>(null);
  const setPage = (p: PageId) => { setStorageRoot(null); setGameId(null); setPageRaw(p); };
  const openGame = (id: string) => { setPage("gaming"); setGameId(id); };
  const { cfg } = useConfig();
  // any page can open the storage analysis: window.dispatchEvent(new CustomEvent("mcc:storage", { detail: "C:\\" }))
  useEffect(() => {
    const h = (e: Event) => setStorageRoot((e as CustomEvent<string>).detail);
    window.addEventListener("mcc:storage", h);
    return () => window.removeEventListener("mcc:storage", h);
  }, []);
  const { snap, rpRunning } = useLive();
  const { toasts, dismiss } = useToast();
  const vendor = useGpuVendor();
  // The GPU page follows the graphics card: AMD Center, NVIDIA Center, or nothing (Intel / other).
  // developer page: only on a PC that has the "developer" file in the data folder
  const [dev, setDev] = useState(false);
  useEffect(() => { if (isTauri) call<boolean>("dev_mode").then(setDev).catch(() => {}); }, []);
  const nav = [
    ...NAV.filter((n) => n.id !== "amd" || vendor === "amd" || vendor === "nvidia").map((n) => (n.id === "amd" && vendor === "nvidia" ? { ...n, label: "NVIDIA Center" } : n)),
    ...(dev ? [{ id: "developer" as PageId, label: "Développeur", icon: <Code2 size={18} /> }] : []),
  ];

  const pages: Record<PageId, ReactNode> = {
    home: <Home go={setPage} openGame={openGame} />,
    dashboard: <Dashboard go={setPage} />,
    hardware: <Hardware />,
    cooling: <Cooling />,
    rgb: <RgbStudio />,
    gaming: <GamingHub openId={gameId} />,
    amd: vendor === "nvidia" ? <NvidiaCenter /> : <AmdCenter />,
    wallpaper: <WallpaperStudio />,
    windows: <WindowsManager />,
    playstation: <PlayStation />,
    automation: <Automation />,
    stats: <Statistics />,
    settings: <Settings />,
    developer: <Developer />,
  };

  return (
    <div className="flex h-full flex-col">
    <TitleBar title={`MY CONTROL CENTER — ${storageRoot ? `Analyse du disque ${storageRoot.replace(/\\$/, "")}` : nav.find((n) => n.id === page)?.label ?? ""}`} />
    {isTauri && <UpdateBanner />}
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-60 shrink-0 flex-col border-r border-line bg-black/20 backdrop-blur-xl">
        <div className="flex items-center gap-3 px-5 pb-6 pt-6">
          <div className="grid h-10 w-10 place-items-center rounded-2xl bg-gradient-to-br from-primary to-secondary shadow-[var(--glow)]">
            <Gauge size={20} className="text-white" />
          </div>
          <div className="leading-tight">
            <div className="font-display text-[15px] font-bold tracking-wide">MY CONTROL</div>
            <div className="font-display text-[15px] font-bold tracking-wide text-primary">CENTER</div>
          </div>
        </div>
        <nav className="flex-1 space-y-0.5 overflow-y-auto px-3">
          {nav.map((n) => (
            <button
              key={n.id}
              onClick={() => setPage(n.id)}
              className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm transition ${page === n.id ? "bg-primary/15 text-fg" : "text-muted hover:bg-white/5 hover:text-fg"}`}
            >
              {page === n.id && <span className="absolute left-0 top-2 bottom-2 w-1 rounded-full bg-primary" />}
              <span className={page === n.id ? "text-primary" : ""}>{n.icon}</span>
              {n.label}
              {n.id === "playstation" && rpRunning && <span className="pulse-dot ml-auto h-2 w-2 rounded-full bg-sky-400" />}
            </button>
          ))}
        </nav>
        <div className="space-y-2 border-t border-line px-5 py-4 text-xs text-muted">
          {cfg?.general.simulation_mode && (
            <div className="flex items-center gap-2 rounded-lg bg-secondary/15 px-2 py-1.5 text-violet-300"><FlaskConical size={13} /> Mode simulation</div>
          )}
          <div className="flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${snap ? "bg-ok pulse-dot" : "bg-white/20"}`} />
            {snap ? "Monitoring actif" : isTauri ? "Démarrage…" : "Aperçu hors application"}
          </div>
          <div className="flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${snap?.lhm_ok ? "bg-ok" : "bg-warn"}`} />
            {snap?.lhm_ok ? "LibreHardwareMonitor" : "Capteurs limités"}
          </div>
        </div>
      </aside>

      {isTauri && <FirstRun />}
      <main className="relative flex-1 overflow-y-auto">
        <div key={page + (storageRoot ?? "")} className="mx-auto max-w-[1500px] px-8 py-7 fade-in">{cfg || !isTauri ? (storageRoot ? <StorageAnalyzer root={storageRoot} onBack={() => setStorageRoot(null)} /> : pages[page]) : null}</div>
      </main>

      <div className="pointer-events-none fixed bottom-5 right-5 z-[60] flex w-[380px] flex-col gap-2">
        {toasts.map((t) => (
          <div
            key={t.id}
            className={`pointer-events-auto card flex items-start gap-3 px-4 py-3 text-sm fade-in border-l-4 ${
              t.kind === "error" ? "border-l-bad" : t.kind === "warn" ? "border-l-warn" : t.kind === "ok" ? "border-l-ok" : "border-l-secondary"
            }`}
          >
            <span className="flex-1 selectable">{t.text}</span>
            <button onClick={() => dismiss(t.id)} className="text-muted hover:text-fg"><X size={14} /></button>
          </div>
        ))}
      </div>
    </div>
    </div>
  );
}
