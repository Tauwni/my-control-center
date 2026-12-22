import { useMemo, useState } from "react";
import { Image, Pause, Play, RefreshCw, Search, SkipForward, Square, Volume2, VolumeX } from "lucide-react";
import { Button, Card, Empty, Notice, PageHeader, StatusBadge } from "../components/ui";
import { call, imgSrc, type WpStatus } from "../lib/api";
import { useAction, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

export default function WallpaperStudio() {
  const { run, busy } = useAction();
  const [st, loading, , reload] = useLoad(() => call<WpStatus>("wp_status"), []);
  const [q, setQ] = useState("");
  const [monitor, setMonitor] = useState<string>("");

  const list = useMemo(() => (st?.wallpapers ?? []).filter((w) => !q || w.title.toLowerCase().includes(q.toLowerCase())), [st, q]);
  const currentFiles = new Set((st?.current ?? []).map(([, f]) => f.toLowerCase()));
  const ctl = (command: string) => run(command, () => call<string>("wp_control", { command }));

  return (
    <>
      <PageHeader
        title={t("Fonds d'écran")}
        subtitle={t("Wallpaper Engine via sa ligne de commande officielle")}
        icon={<Image />}
        actions={<Button icon={<RefreshCw size={15} />} busy={loading} onClick={reload}>{t("Actualiser")}</Button>}
      />
      {st && !st.installed && <Notice kind="warn" title={t("Wallpaper Engine introuvable")}>{t("Indiquez le chemin de wallpaper64.exe dans Paramètres.")}</Notice>}

      {st?.installed && (
        <>
          <Card className="mb-[var(--gap)]" title={t("Contrôle")} actions={<div className="flex gap-2"><StatusBadge status="ok">{t("Installé")}</StatusBadge><StatusBadge status={st.running ? "ok" : "off"}>{st.running ? t("Lancé") : t("Arrêté")}</StatusBadge></div>}>
            <div className="flex flex-wrap gap-2">
              <Button icon={<Pause size={15} />} busy={busy === "pause"} onClick={() => ctl("pause")}>{t("Pause")}</Button>
              <Button icon={<Play size={15} />} busy={busy === "play"} onClick={() => ctl("play")}>{t("Reprendre")}</Button>
              <Button icon={<Square size={15} />} busy={busy === "stop"} onClick={() => ctl("stop")}>{t("Arrêter")}</Button>
              <Button icon={<VolumeX size={15} />} onClick={() => ctl("mute")}>{t("Muet")}</Button>
              <Button icon={<Volume2 size={15} />} onClick={() => ctl("unmute")}>{t("Son")}</Button>
              <Button icon={<SkipForward size={15} />} onClick={() => ctl("nextWallpaper")}>{t("Suivant (playlist)")}</Button>
            </div>
            <div className="mt-4 grid grid-cols-1 gap-4 md:grid-cols-2">
              <div>
                <div className="mb-1 text-xs text-muted">{t("Fond actuel")}</div>
                {st.current.map(([m, f]) => {
                  const w = st.wallpapers.find((x) => x.file.toLowerCase() === f.toLowerCase());
                  return <div key={m} className="truncate text-sm"><span className="text-muted">{m} :</span> {w?.title ?? f}</div>;
                })}
              </div>
              {st.profiles.length > 0 && (
                <div>
                  <div className="mb-1 text-xs text-muted">{t("Profils Wallpaper Engine")}</div>
                  <div className="flex flex-wrap gap-2">{st.profiles.map((p) => <Button key={p} small onClick={() => run("prof", () => call<string>("wp_profile", { name: p }))}>{p}</Button>)}</div>
                </div>
              )}
            </div>
            <p className="mt-3 text-xs text-muted">{t("Pause pendant un jeu et restauration à sa fermeture : Automatisations (actions « Wallpaper Engine : pause » et « changer de fond »).")}</p>
          </Card>

          <Card title={t("Bibliothèque ({0})", list.length)} actions={
            <div className="flex gap-2">
              <select value={monitor} onChange={(e) => setMonitor(e.target.value)}>
                <option value="">{t("Écran par défaut")}</option>
                <option value="0">{t("Écran 1")}</option>
                <option value="1">{t("Écran 2")}</option>
              </select>
              <div className="relative"><Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-muted" /><input type="text" className="w-52 !pl-8" placeholder={t("Rechercher…")} value={q} onChange={(e) => setQ(e.target.value)} /></div>
            </div>
          }>
            {list.length === 0 ? <Empty title={t("Aucun fond trouvé")} /> : (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-3">
                {list.map((w) => (
                  <button
                    key={w.folder}
                    onClick={() => run("open", () => call<string>("wp_open", { file: w.file, monitor: monitor === "" ? null : Number(monitor) })).then(() => setTimeout(reload, 1500))}
                    className={`group overflow-hidden rounded-xl border text-left transition hover:border-primary/60 ${currentFiles.has(w.file.toLowerCase()) ? "border-primary" : "border-line"}`}
                  >
                    <div className="aspect-video bg-panel2">
                      {w.preview && <img src={imgSrc(w.preview)} className="h-full w-full object-cover" loading="lazy" onError={(e) => ((e.target as HTMLImageElement).style.display = "none")} />}
                    </div>
                    <div className="p-2">
                      <div className="truncate text-sm">{w.title}</div>
                      <div className="text-[11px] text-muted">{w.kind || "—"}{currentFiles.has(w.file.toLowerCase()) ? ` ${t("· actuel")}` : ""}</div>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </Card>
        </>
      )}
    </>
  );
}
