import { useState, type ReactNode } from "react";
import {
  Activity, Bot, Cpu, Fan, FlaskConical, Gamepad2, Gauge, Image, LayoutDashboard, Monitor, Palette, Settings as SettingsIcon, X, Zap,
} from "lucide-react";
import { useConfig, useLive, useToast } from "./lib/store";
import { isTauri } from "./lib/api";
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

export type PageId = "dashboard" | "hardware" | "cooling" | "rgb" | "gaming" | "amd" | "wallpaper" | "windows" | "playstation" | "automation" | "stats" | "settings";

const NAV: { id: PageId; label: string; icon: ReactNode }[] = [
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

export default function App() {
  const [page, setPage] = useState<PageId>("dashboard");
  const { cfg } = useConfig();
  const { snap, rpRunning } = useLive();
  const { toasts, dismiss } = useToast();

  const pages: Record<PageId, ReactNode> = {
    dashboard: <Dashboard go={setPage} />,
    hardware: <Hardware />,
    cooling: <Cooling />,
    rgb: <RgbStudio />,
    gaming: <GamingHub />,
    amd: <AmdCenter />,
    wallpaper: <WallpaperStudio />,
    windows: <WindowsManager />,
    playstation: <PlayStation />,
    automation: <Automation />,
    stats: <Statistics />,
    settings: <Settings />,
  };

  return (
    <div className="flex h-full">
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
          {NAV.map((n) => (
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

      <main className="relative flex-1 overflow-y-auto">
        <div key={page} className="mx-auto max-w-[1500px] px-8 py-7 fade-in">{cfg || !isTauri ? pages[page] : null}</div>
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
  );
}
