// Updates from the GitHub releases (signed; Tauri updater). Checked at launch then every 6 hours, downloaded and
// installed by themselves when nothing is running (can be turned off), or in one click.
import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { relaunch } from "@tauri-apps/plugin-process";
import { Download, RefreshCw } from "lucide-react";
import { Button, Toggle } from "./ui";
import { call, isTauri } from "../lib/api";
import { t } from "../lib/i18n";
import { isAsleep } from "../lib/live";
import { useConfig, useToast } from "../lib/store";
import { canRetry, readAttempt, saveAttempt } from "../lib/update";

type State = { phase: "idle" | "checking" | "none" | "available" | "downloading" | "ready" | "error"; update?: Update; error?: string; done?: number; total?: number };

let shared: State = { phase: "idle" };
const subs = new Set<(s: State) => void>();
const set = (s: State) => { shared = s; subs.forEach((f) => f(s)); };

export async function checkForUpdate() {
  if (!isTauri || shared.phase === "checking" || shared.phase === "downloading") return;
  set({ phase: "checking" });
  try {
    const u = await check();
    set(u ? { phase: "available", update: u } : { phase: "none" });
  } catch (e) {
    set({ phase: "error", error: String(e) });
  }
}

async function download() {
  const u = shared.update;
  if (!u || shared.phase !== "available") return false;
  let done = 0;
  let total = 0;
  set({ ...shared, phase: "downloading", done: 0 });
  try {
    await u.download((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? 0;
      if (ev.event === "Progress") { done += ev.data.chunkLength; set({ ...shared, phase: "downloading", done, total }); }
    });
    set({ ...shared, phase: "ready" });
    return true;
  } catch (e) {
    set({ phase: "error", error: String(e) });
    return false;
  }
}

async function install() {
  if (shared.phase === "available" && !(await download())) return;
  const u = shared.update;
  if (!u || shared.phase !== "ready") return;
  saveAttempt({ version: u.version, minimized: isAsleep() });
  try {
    await u.install();
    await relaunch();
  } catch (e) {
    set({ phase: "error", error: String(e) });
  }
}

/** A window that was minimized before the update comes back minimized, and a success is said once. */
async function afterUpdate(push: (kind: "ok", text: string) => void) {
  const a = readAttempt();
  if (!a || a.told) return;
  if ((await getVersion()) !== a.version) return;
  saveAttempt({ ...a, told: true });
  if (a.minimized) await getCurrentWindow().minimize();
  push("ok", t("MY CONTROL CENTER est passé à la version {0}.", a.version));
}

function useUpdate() {
  const [s, setS] = useState(shared);
  useEffect(() => { subs.add(setS); return () => { subs.delete(setS); }; }, []);
  return s;
}

const COUNTDOWN = 15;

/** Small banner shown at the top of the window when a new version exists. */
export function UpdateBanner() {
  const s = useUpdate();
  const { push } = useToast();
  const [left, setLeft] = useState<number | null>(null);
  const [later, setLater] = useState(false);
  useEffect(() => {
    const said = setTimeout(() => void afterUpdate(push).catch(() => {}), 3500); // after the startup animation
    const first = setTimeout(checkForUpdate, 8000);
    const again = setInterval(() => { if (shared.phase !== "ready") void checkForUpdate(); }, 6 * 3600_000);
    return () => { clearTimeout(said); clearTimeout(first); clearInterval(again); };
  }, [push]);
  // By itself: downloaded at once, installed after a countdown when no game is running.
  const version = s.update?.version;
  useEffect(() => {
    if (!version || later || !canRetry(version)) { setLeft(null); return; }
    let n = COUNTDOWN;
    let busy = false;
    const step = async () => {
      if (busy) return;
      busy = true;
      try {
        if (!(await call<boolean>("update_allowed"))) { n = COUNTDOWN; setLeft(null); return; }
        if (shared.phase === "available") { await download(); return; }
        if (shared.phase !== "ready") return;
        if (n <= 0) { await install(); return; }
        setLeft(n);
        n -= 1;
      } catch { setLeft(null); } finally { busy = false; }
    };
    const id = setInterval(step, 1000);
    return () => clearInterval(id);
  }, [version, later]);
  if (s.phase !== "available" && s.phase !== "downloading" && s.phase !== "ready") return null;
  return (
    <div className="flex items-center justify-center gap-3 border-b border-primary/30 bg-primary/15 px-4 py-1.5 text-sm">
      <span>{s.phase === "ready" && left !== null ? t("Version {0} prête : redémarrage dans {1} s.", version, left) : t("Nouvelle version {0} disponible.", version)}</span>
      <Button small kind="primary" icon={<Download size={13} />} busy={s.phase === "downloading"} onClick={install}>
        {s.phase === "downloading" ? t("Téléchargement{0}", s.total ? ` ${Math.round(((s.done ?? 0) / s.total) * 100)} %` : "…") : t("Mettre à jour")}
      </Button>
      {left !== null && <Button small kind="ghost" onClick={() => setLater(true)}>{t("Plus tard")}</Button>}
    </div>
  );
}

/** Settings card content. */
export function UpdatePanel() {
  const s = useUpdate();
  const { cfg, update } = useConfig();
  const [ver, setVer] = useState("");
  useEffect(() => { if (isTauri) getVersion().then(setVer); }, []);
  return (
    <div className="space-y-3 text-sm">
      <div>{t("Version installée :")}{" "}<b>{ver || "—"}</b></div>
      {cfg && <Toggle checked={cfg.general.auto_update} onChange={(v) => update((d) => { d.general.auto_update = v; })} label={t("Installer les mises à jour automatiquement (jamais pendant un jeu)")} />}
      <div className="text-muted">
        {s.phase === "checking" ? t("Recherche…") : s.phase === "none" ? t("Vous avez la dernière version.") : s.phase === "available" || s.phase === "ready" ? t("Version {0} disponible.", s.update?.version) : s.phase === "error" ? t("Vérification impossible : {0}", s.error) : t("Les mises à jour sont publiées sur GitHub et vérifiées (signature) avant installation.")}
      </div>
      {s.update?.body && s.phase === "available" && <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-lg bg-panel2/50 p-3 text-xs text-muted">{s.update.body}</pre>}
      <div className="flex gap-2">
        <Button icon={<RefreshCw size={14} />} busy={s.phase === "checking"} onClick={checkForUpdate}>{t("Rechercher une mise à jour")}</Button>
        {(s.phase === "available" || s.phase === "downloading" || s.phase === "ready") && <Button kind="primary" icon={<Download size={14} />} busy={s.phase === "downloading"} onClick={install}>{t("Installer et redémarrer")}</Button>}
      </div>
    </div>
  );
}
