import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import {
  Activity, Bot, Copy, Cpu, Fan, FlaskConical, Gamepad2, Gauge, House, Image, Minus, Monitor, Palette, PlugZap, Settings as SettingsIcon, Square, X, Zap,
  Code2,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useConfig, useGpuVendor, useToast } from "./lib/store";
import { useRpRunning, useSnap } from "./lib/live";
import { isTauri } from "./lib/api";
import Home from "./pages/Home";
import GamingHub from "./pages/GamingHub";
import { call } from "./lib/api";
import { morphCover } from "./lib/motion";
import { LaunchSequence } from "./components/LaunchSequence";
import { splashReady } from "./lib/splash";
import { scroller } from "./lib/memory";
import { FirstRun } from "./components/Setup";
import { UpdateBanner } from "./components/Updates";
import { t as tx } from "./lib/i18n";

// read from the disk when first opened: the start only needs the games
const NvidiaCenter = lazy(() => import("./pages/NvidiaCenter"));
const Hardware = lazy(() => import("./pages/Hardware"));
const Cooling = lazy(() => import("./pages/Cooling"));
const RgbStudio = lazy(() => import("./pages/RgbStudio"));
const AmdCenter = lazy(() => import("./pages/AmdCenter"));
const WallpaperStudio = lazy(() => import("./pages/WallpaperStudio"));
const WindowsManager = lazy(() => import("./pages/WindowsManager"));
const PlayStation = lazy(() => import("./pages/PlayStation"));
const Automation = lazy(() => import("./pages/Automation"));
const Power = lazy(() => import("./pages/Power"));
const Statistics = lazy(() => import("./pages/Statistics"));
const Settings = lazy(() => import("./pages/Settings"));
const StorageAnalyzer = lazy(() => import("./pages/StorageAnalyzer"));
const Developer = lazy(() => import("./pages/Developer"));

export type PageId = "home" | "hardware" | "cooling" | "rgb" | "gaming" | "amd" | "wallpaper" | "windows" | "playstation" | "automation" | "stats" | "power" | "settings" | "developer";

type NavItem = { id: PageId; label: string; icon: ReactNode };
const NAV: { group: string; items: NavItem[] }[] = [
  { group: tx("Jeux"), items: [
    { id: "home", label: tx("Accueil"), icon: <House size={18} /> },
    { id: "gaming", label: tx("Mes jeux"), icon: <Gamepad2 size={18} /> },
    { id: "playstation", label: "PlayStation", icon: <PsIcon /> },
  ] },
  { group: "PC", items: [
    { id: "hardware", label: tx("Matériel"), icon: <Cpu size={18} /> },
    { id: "cooling", label: tx("Ventilation"), icon: <Fan size={18} /> },
    { id: "amd", label: tx("Carte AMD"), icon: <Zap size={18} /> },
    { id: "windows", label: "Windows", icon: <Monitor size={18} /> },
    { id: "power", label: tx("Consommation"), icon: <PlugZap size={18} /> },
    { id: "stats", label: tx("Statistiques"), icon: <Activity size={18} /> },
  ] },
  { group: tx("Ambiance"), items: [
    { id: "rgb", label: tx("Éclairage RGB"), icon: <Palette size={18} /> },
    { id: "wallpaper", label: tx("Fonds d'écran"), icon: <Image size={18} /> },
  ] },
  { group: tx("Réglages"), items: [
    { id: "automation", label: tx("Automatisations"), icon: <Bot size={18} /> },
    { id: "settings", label: tx("Paramètres"), icon: <SettingsIcon size={18} /> },
  ] },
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
      <button className={btn} title={tx("Réduire")} onClick={act((w) => w.minimize())}><Minus size={15} /></button>
      <button className={btn} title={max ? tx("Restaurer") : tx("Agrandir")} onClick={act((w) => w.toggleMaximize())}>{max ? <Copy size={13} className="-scale-x-100" /> : <Square size={13} />}</button>
      <button className={`${btn} hover:!bg-red-600 hover:!text-white`} title={tx("Fermer")} onClick={act((w) => w.close())}><X size={16} /></button>
    </div>
  );
}

export default function App() {
  const [page, setPageRaw] = useState<PageId>("home");
  const [gameId, setGameId] = useState<string | null>(null);
  const [storageRoot, setStorageRoot] = useState<string | null>(null);
  // each click on the menu opens the page at its start (My games: the library, not the last game page)
  const [visit, setVisit] = useState(0);
  const setPage = (p: PageId) => { setStorageRoot(null); setGameId(null); setPageRaw(p); setVisit((v) => v + 1); const el = scroller(); if (el) el.scrollTop = 0; };
  const openGame = (id: string) => morphCover(id, () => { setPage("gaming"); setGameId(id); });
  const { cfg } = useConfig();
  // any page can open the storage analysis: window.dispatchEvent(new CustomEvent("mcc:storage", { detail: "C:\\" }))
  useEffect(() => {
    const h = (e: Event) => setStorageRoot((e as CustomEvent<string>).detail);
    window.addEventListener("mcc:storage", h);
    return () => window.removeEventListener("mcc:storage", h);
  }, []);
  const rpRunning = useRpRunning();
  const lhm = useSnap((s) => s.lhm_ok);
  const snap = lhm !== null;
  useEffect(() => { if (snap || !isTauri) splashReady("sensors"); }, [snap]);
  const { toasts, dismiss } = useToast();
  const vendor = useGpuVendor();
  // The GPU page follows the graphics card: AMD Center, NVIDIA Center, or nothing (Intel / other).
  // developer page: only on a PC that has the "developer" file in the data folder
  const [dev, setDev] = useState(false);
  useEffect(() => { if (isTauri) call<boolean>("dev_mode").then(setDev).catch(() => {}); }, []);
  const nav = NAV.map(({ group, items }) => ({
    group,
    items: [
      ...items.filter((n) => n.id !== "amd" || vendor === "amd" || vendor === "nvidia").map((n) => (n.id === "amd" && vendor === "nvidia" ? { ...n, label: tx("Carte NVIDIA") } : n)),
      ...(dev && group === "Réglages" ? [{ id: "developer" as PageId, label: tx("Développeur"), icon: <Code2 size={18} /> }] : []),
    ],
  }));
  const pageLabel = nav.flatMap((g) => g.items).find((n) => n.id === page)?.label ?? "";

  const pages: Record<PageId, ReactNode> = {
    home: <Home go={setPage} openGame={openGame} />,
    hardware: <Hardware />,
    cooling: <Cooling />,
    rgb: <RgbStudio />,
    gaming: <GamingHub key={visit} openId={gameId} onHome={() => setPage("home")} />,
    amd: vendor === "nvidia" ? <NvidiaCenter /> : <AmdCenter />,
    wallpaper: <WallpaperStudio />,
    windows: <WindowsManager />,
    playstation: <PlayStation />,
    automation: <Automation />,
    stats: <Statistics />,
    power: <Power />,
    settings: <Settings />,
    developer: <Developer />,
  };

  return (
    <div className="relative isolate flex h-full flex-col">
    <div id="tint" aria-hidden className="pointer-events-none absolute inset-0 -z-10 opacity-0" />
    <TitleBar title={`MY CONTROL CENTER — ${storageRoot ? tx("Analyse du disque {0}", storageRoot.replace(/\\$/, "")) : pageLabel}`} />
    {isTauri && <UpdateBanner />}
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-60 shrink-0 flex-col border-r border-line bg-black/20 backdrop-blur-xl">
        <div className="flex items-center gap-3 px-5 pb-4 pt-5">
          <div id="app-logo" className="grid h-10 w-10 place-items-center rounded-2xl bg-gradient-to-br from-primary to-secondary shadow-[var(--glow)]">
            <Gauge size={20} className="text-white" />
          </div>
          <div className="leading-tight">
            <div className="font-display text-[15px] font-bold tracking-wide">{tx("MY CONTROL")}</div>
            <div className="font-display text-[15px] font-bold tracking-wide text-primary">{tx("CENTER")}</div>
          </div>
        </div>
        <nav aria-label={tx("Menu principal")} className="flex-1 space-y-4 overflow-y-auto px-3 pb-4 pt-1">
          {nav.map((g) => (
          <div key={g.group} role="group" aria-label={g.group} className="space-y-0.5">
          <div className="px-3 pb-1 text-xs font-medium text-muted/80">{g.group}</div>
          {g.items.map((n) => (
            <button
              key={n.id}
              onClick={() => setPage(n.id)}
              aria-current={page === n.id ? "page" : undefined}
              className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-2 text-sm transition ${page === n.id ? "bg-primary/15 text-fg" : "text-muted hover:bg-white/5 hover:text-fg"}`}
            >
              {page === n.id && <span className="absolute left-0 top-2 bottom-2 w-1 rounded-full bg-primary" />}
              <span className={page === n.id ? "text-primary" : ""}>{n.icon}</span>
              {n.label}
              {n.id === "playstation" && rpRunning && <span className="ml-auto h-2 w-2 rounded-full bg-sky-400" />}
            </button>
          ))}
          </div>
          ))}
        </nav>
        <div className="space-y-2 border-t border-line px-5 py-4 text-xs text-muted">
          {cfg?.general.simulation_mode && (
            <div className="flex items-center gap-2 rounded-lg bg-secondary/15 px-2 py-1.5 text-violet-300"><FlaskConical size={13} />{" "}{tx("Mode simulation")}</div>
          )}
          <div className="flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${snap ? "bg-ok" : "bg-white/20"}`} />
            {snap ? tx("Surveillance active") : isTauri ? tx("Démarrage…") : tx("Aperçu hors application")}
          </div>
          <div className="flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${lhm ? "bg-ok" : "bg-warn"}`} />
            {lhm ? "LibreHardwareMonitor" : tx("Capteurs limités")}
          </div>
        </div>
      </aside>

      {isTauri && <FirstRun />}
      <LaunchSequence />
      <main id="page-scroll" className="relative flex-1 overflow-y-auto">
        <Suspense fallback={null}><div key={page + (storageRoot ?? "")} className="mx-auto max-w-[1500px] px-8 py-7 fade-in">{cfg || !isTauri ? (storageRoot ? <StorageAnalyzer root={storageRoot} onBack={() => setStorageRoot(null)} /> : pages[page]) : null}</div></Suspense>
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
            <button aria-label={tx("Fermer ce message")} onClick={() => dismiss(t.id)} className="text-muted hover:text-fg"><X size={14} /></button>
          </div>
        ))}
      </div>
    </div>
    </div>
  );
}
