// Companion programs: shown once at first launch (everything missing is pre-selected),
// and in Settings > Composants.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Download, Loader2, XCircle } from "lucide-react";
import { Button, Notice, Toggle } from "./ui";
import { call } from "../lib/api";
import { useAction, useConfig, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

interface Component { id: string; label: string; why: string; winget: string; installed: boolean; path: string }

export function SetupPanel({ onDone }: { onDone?: () => void }) {
  const { run, busy } = useAction();
  const { cfg } = useConfig();
  const [st, loading, , reload] = useLoad(() => call<{ winget: boolean; list: Component[] }>("components_status"), []);
  const [pick, setPick] = useState<Set<string>>(new Set());
  const [state, setState] = useState<Record<string, string>>({});
  const [lhmBg, setLhmBg] = useState(true);
  useEffect(() => { if (st) setPick(new Set(st.list.filter((c) => !c.installed).map((c) => c.id))); }, [st]);
  useEffect(() => {
    const un = listen<{ id: string; state: string }>("components", (e) => setState((s) => ({ ...s, [e.payload.id]: e.payload.state })));
    return () => { un.then((f) => f()); };
  }, []);
  if (!st) return <p className="text-sm text-muted">{t("Recherche des programmes…")}</p>;
  const missing = st.list.filter((c) => !c.installed);

  const go = async () => {
    if (pick.size) await run("inst", () => call<string[]>("components_install", { ids: [...pick] }), (r) => r.join(" · "));
    if (lhmBg && !cfg?.hardware.lhm_background) await run("bg", () => call<string>("lhm_background_set", { enable: true }));
    reload();
    onDone?.();
  };

  return (
    <div>
      {!st.winget && <div className="mb-3"><Notice kind="warn" title={t("winget absent")}>{t("Le gestionnaire de paquets de Windows (« Programme d'installation d'application » du Microsoft Store) est nécessaire pour installer automatiquement.")}</Notice></div>}
      <div className="space-y-2">
        {st.list.map((c) => {
          const s = state[c.id];
          return (
            <label key={c.id} className={`flex items-center gap-3 rounded-xl border p-3 ${c.installed ? "border-line bg-panel2/30" : "cursor-pointer border-primary/40 bg-primary/5"}`}>
              {c.installed ? <CheckCircle2 size={18} className="shrink-0 text-ok" /> : s === "installing" ? <Loader2 size={18} className="shrink-0 animate-spin text-primary" /> : s === "error" ? <XCircle size={18} className="shrink-0 text-bad" /> : (
                <input type="checkbox" checked={pick.has(c.id)} onChange={(e) => setPick((p) => { const n = new Set(p); if (e.target.checked) n.add(c.id); else n.delete(c.id); return n; })} />
              )}
              <div className="min-w-0 flex-1">
                <div className="font-medium">{c.label} <span className="text-xs font-normal text-muted">{c.installed ? t("installé") : s === "installing" ? t("installation…") : s === "done" ? t("installé") : t("à installer")}</span></div>
                <div className="truncate text-xs text-muted" title={c.path}>{c.installed ? c.path : c.why}</div>
              </div>
            </label>
          );
        })}
      </div>
      <div className="mt-3"><Toggle checked={lhmBg} onChange={setLhmBg} label={t("Garder LibreHardwareMonitor en arrière-plan (une demande administrateur)")} /></div>
      <div className="mt-4 flex flex-wrap items-center gap-2">
        <Button kind="primary" icon={<Download size={15} />} busy={busy === "inst" || busy === "bg"} disabled={!st.winget && pick.size > 0} onClick={go}>
          {pick.size ? t("Installer {0} programme(s)", pick.size) : t("Terminer la configuration")}
        </Button>
        <Button kind="ghost" busy={loading} onClick={reload}>{t("Revérifier")}</Button>
        <span className="text-xs text-muted">{missing.length ? t("Installation silencieuse via winget (paquets officiels). Windows peut demander une autorisation.") : t("Tout est installé.")}</span>
      </div>
    </div>
  );
}

export function FirstRun() {
  const { cfg, update } = useConfig();
  const [open, setOpen] = useState(true);
  if (!cfg || cfg.general.setup_done || !open) return null;
  const close = () => { call("setup_done"); update((d) => { d.general.setup_done = true; }); setOpen(false); };
  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/70 backdrop-blur-sm">
      <div className="card w-[620px] max-w-[92vw] p-7 fade-in">
        <h2 className="font-display text-2xl font-bold">{t("Bienvenue dans MY CONTROL CENTER")}</h2>
        <p className="mb-5 mt-1 text-sm text-muted">{t("Ces programmes gratuits donnent accès aux capteurs, au RGB, aux ventilateurs et à la PS5. Ce qui manque est déjà coché.")}</p>
        <SetupPanel onDone={close} />
        <div className="mt-4 text-right"><button className="text-xs text-muted hover:text-fg" onClick={close}>{t("Plus tard")}</button></div>
      </div>
    </div>
  );
}
