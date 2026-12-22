// Updates from the GitHub releases (signed; Tauri updater). Checked at launch, installable in one click.
import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { Download, RefreshCw } from "lucide-react";
import { Button } from "./ui";
import { isTauri } from "../lib/api";
import { t } from "../lib/i18n";

type State = { phase: "idle" | "checking" | "none" | "available" | "downloading" | "error"; update?: Update; error?: string; done?: number; total?: number };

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

async function install() {
  const u = shared.update;
  if (!u) return;
  let done = 0;
  let total = 0;
  set({ ...shared, phase: "downloading", done: 0 });
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? 0;
      if (ev.event === "Progress") { done += ev.data.chunkLength; set({ ...shared, phase: "downloading", done, total }); }
    });
    await relaunch();
  } catch (e) {
    set({ phase: "error", error: String(e) });
  }
}

function useUpdate() {
  const [s, setS] = useState(shared);
  useEffect(() => { subs.add(setS); return () => { subs.delete(setS); }; }, []);
  return s;
}

/** Small banner shown at the top of the window when a new version exists. */
export function UpdateBanner() {
  const s = useUpdate();
  useEffect(() => { const t = setTimeout(checkForUpdate, 8000); return () => clearTimeout(t); }, []);
  if (s.phase !== "available" && s.phase !== "downloading") return null;
  return (
    <div className="flex items-center justify-center gap-3 border-b border-primary/30 bg-primary/15 px-4 py-1.5 text-sm">
      <span>{t("Nouvelle version {0} disponible.", s.update?.version)}</span>
      <Button small kind="primary" icon={<Download size={13} />} busy={s.phase === "downloading"} onClick={install}>
        {s.phase === "downloading" ? t("Téléchargement{0}", s.total ? ` ${Math.round(((s.done ?? 0) / s.total) * 100)} %` : "…") : t("Mettre à jour")}
      </Button>
    </div>
  );
}

/** Settings card content. */
export function UpdatePanel() {
  const s = useUpdate();
  const [ver, setVer] = useState("");
  useEffect(() => { if (isTauri) getVersion().then(setVer); }, []);
  return (
    <div className="space-y-3 text-sm">
      <div>{t("Version installée :")}{" "}<b>{ver || "—"}</b></div>
      <div className="text-muted">
        {s.phase === "checking" ? t("Recherche…") : s.phase === "none" ? t("Vous avez la dernière version.") : s.phase === "available" ? t("Version {0} disponible.", s.update?.version) : s.phase === "error" ? t("Vérification impossible : {0}", s.error) : t("Les mises à jour sont publiées sur GitHub et vérifiées (signature) avant installation.")}
      </div>
      {s.update?.body && s.phase === "available" && <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-lg bg-panel2/50 p-3 text-xs text-muted">{s.update.body}</pre>}
      <div className="flex gap-2">
        <Button icon={<RefreshCw size={14} />} busy={s.phase === "checking"} onClick={checkForUpdate}>{t("Rechercher une mise à jour")}</Button>
        {(s.phase === "available" || s.phase === "downloading") && <Button kind="primary" icon={<Download size={14} />} busy={s.phase === "downloading"} onClick={install}>{t("Installer et redémarrer")}</Button>}
      </div>
    </div>
  );
}
