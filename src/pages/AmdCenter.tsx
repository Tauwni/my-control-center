import { useState } from "react";
import { ExternalLink, Gauge as GaugeIcon, Plus, Save, SlidersHorizontal, Timer, Trash2, Zap } from "lucide-react";
import { AmdLive } from "../components/AmdSettings";
import { Button, Card, Field, Gauge, KV, Notice, PageHeader, StatusBadge } from "../components/ui";
import { Spark } from "../components/Spark";
import { call, type AmdProfile, type AmdStatus, type FrameStats, type WinInfo } from "../lib/api";
import { num, tempColor } from "../lib/format";
import { useAction, useConfig, useLoad } from "../lib/store";
import { useSnap } from "../lib/live";
import { t, tr } from "../lib/i18n";

export default function AmdCenter() {
  const g = useSnap((s) => s.gpu);
  const lhm = useSnap((s) => s.lhm_ok);
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [st] = useLoad(() => call<AmdStatus>("amd_status"), []);
  const [win] = useLoad(() => call<WinInfo>("win_info"), []);
  const [editing, setEditing] = useState<AmdProfile | null>(null);
  const [fpsProc, setFpsProc] = useState("");
  const [fps, setFps] = useState<FrameStats | null>(null);

  if (!cfg) return null;
  const plans = win?.power_plans ?? [];
  const planName = (guid: string) => plans.find((p) => p.guid === guid)?.name ?? (guid ? t("mode absent de ce PC") : t("inchangé"));

  const saveProfile = (p: AmdProfile) => {
    update((d) => {
      d.amd.profiles = d.amd.profiles.filter((x) => x.name !== p.name);
      d.amd.profiles.push(p);
    });
    setEditing(null);
  };

  return (
    <>
      <PageHeader
        title={t("Carte AMD")}
        subtitle={st ? `${st.gpu} · RDNA ${st.rdna_gen || "?"}` : "Radeon"}
        icon={<Zap />}
        actions={<Button kind="primary" icon={<ExternalLink size={15} />} disabled={!st?.adrenalin_installed} onClick={() => run("adr", () => call("amd_open_adrenalin"), () => t("AMD Software ouvert"))}>{t("Ouvrir AMD Software")}</Button>}
      />

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-8" title={t("Radeon en temps réel")} icon={<GaugeIcon size={16} />}>
          <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
            <Gauge value={g?.load} label={t("Utilisation")} color="var(--secondary)" />
            <Gauge value={g?.temp} max={110} unit="°" label={t("Température")} color={tempColor(g?.temp)} />
            <Gauge value={g?.hotspot} max={110} unit="°" label={t("Hotspot")} color={tempColor(g?.hotspot, 90, 100)} />
            <Gauge value={g?.vram_used_mb != null && g?.vram_total_mb ? (g.vram_used_mb / g.vram_total_mb) * 100 : null} label={t("VRAM")} color="#a3e635" sub={g?.vram_used_mb != null ? `${num(g.vram_used_mb / 1024, 1)} ${t("Go")}` : undefined} />
          </div>
          <div className="mt-5 grid grid-cols-2 gap-6">
            <KV rows={[[t("Fréquence GPU"), num(g?.core_clock, 0, "MHz")], [t("Fréquence mémoire"), num(g?.mem_clock, 0, "MHz")], [t("Consommation"), num(g?.power, 1, "W")]]} />
            <KV rows={[[t("Ventilateur"), num(g?.fan_rpm, 0, "RPM")], [t("Ventilateur %"), num(g?.fan_percent, 0, "%")], [t("Source capteurs"), lhm ? t("LHM + pilote AMD") : g?.temp != null ? t("Pilote AMD (ADLX)") : t("Windows (charge, VRAM)")]]} />
          </div>
          <div className="mt-4"><Spark k="gpu" color="var(--secondary)" max={100} height={60} /></div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title={t("Pilote et logiciel")} icon={<Zap size={16} />}>
          {st ? (
            <>
              <KV rows={[
                ["GPU", st.gpu],
                [t("Architecture"), st.rdna_gen ? `RDNA ${st.rdna_gen}` : t("inconnue")],
                [t("Pilote"), st.driver_version],
                [t("Date du pilote"), st.driver_date],
                ["AMD Software", st.adrenalin_installed ? st.adrenalin_version.split(";")[0] : t("non installé")],
              ]} />
              <div className="mt-4 space-y-2 text-sm">
                <div className="flex justify-between"><span className="text-muted">{t("Mode Jeu Windows")}</span><span>{st.game_mode === null ? "—" : st.game_mode ? t("Activé") : t("Désactivé")}</span></div>
                <div className="flex justify-between"><span className="text-muted">{t("Planification GPU matérielle")}</span><span>{st.hags === null ? t("par défaut (désactivée)") : st.hags ? t("Activée") : t("Désactivée")}</span></div>
                <div className="flex justify-between"><span className="text-muted">{t("Optimisations jeux fenêtrés")}</span><span>{st.windowed_opt === null ? t("par défaut") : st.windowed_opt ? t("Activées") : t("Désactivées")}</span></div>
              </div>
            </>
          ) : <p className="text-sm text-muted">{t("Détection…")}</p>}
        </Card>

        <Card className="col-span-12" title={t("Réglages graphiques AMD")} icon={<SlidersHorizontal size={16} />}>
          <AmdLive />
          <p className="mt-2 text-xs text-muted">{t("Réglages différents pour un jeu précis : Mes jeux > cliquez sur le jeu > « Réglages AMD pour ce jeu » (appliqués au lancement, les vôtres reviennent à la fermeture).")}</p>
        </Card>

        <Card className="col-span-12 xl:col-span-7" title={t("Profils AMD")} icon={<Save size={16} />} actions={<Button small icon={<Plus size={13} />} onClick={() => setEditing({ name: t("Nouveau profil"), power_plan: "", game_mode: true, high_perf_gpu: true, adrenalin_notes: [] })}>{t("Nouveau")}</Button>}>
          <p className="mb-3 text-xs text-muted">{t("Réglages Windows liés au jeu : mode d'alimentation, Mode Jeu, GPU hautes performances.")}</p>
          <div className="space-y-2">
            {cfg.amd.profiles.map((p) => (
              <div key={p.name} className={`rounded-xl border p-3 ${cfg.amd.active_profile === p.name ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="font-medium">{tr(p.name)} {cfg.amd.active_profile === p.name && <span className="ml-1 text-xs text-primary">{t("actif")}</span>}</div>
                    <div className="text-xs text-muted">{t("Alimentation : {0} · Mode Jeu : {1} · GPU HP : {2}", planName(p.power_plan), p.game_mode === null ? t("inchangé") : p.game_mode ? t("on") : t("off"), p.high_perf_gpu ? t("oui") : t("non"))}</div>
                  </div>
                  <div className="flex gap-1">
                    <Button small kind="primary" busy={busy === p.name} onClick={() => run(p.name, () => call<string[]>("amd_apply_profile", { name: p.name }), (r) => `${p.name} : ${r.join(", ") || t("appliqué")}`)}>{t("Appliquer")}</Button>
                    <Button small kind="ghost" onClick={() => setEditing(structuredClone(p))}>{t("Modifier")}</Button>
                    <Button small kind="ghost" icon={<Trash2 size={13} />} onClick={() => update((d) => { d.amd.profiles = d.amd.profiles.filter((x) => x.name !== p.name); })} />
                  </div>
                </div>
                {p.adrenalin_notes.length > 0 && (
                  <ul className="mt-2 list-inside list-disc text-xs text-muted">{p.adrenalin_notes.map((n, i) => <li key={i}>{t("À régler dans Adrenalin : {0}", tr(n))}</li>)}</ul>
                )}
              </div>
            ))}
          </div>
          {editing && (
            <div className="mt-4 space-y-3 rounded-xl border border-primary/40 p-4">
              <Field label={t("Nom")}><input type="text" value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} /></Field>
              <Field label={t("Mode d'alimentation Windows")}>
                <select value={editing.power_plan} onChange={(e) => setEditing({ ...editing, power_plan: e.target.value })}>
                  <option value="">{t("Inchangé")}</option>
                  {plans.map((p) => <option key={p.guid} value={p.guid}>{tr(p.name)}</option>)}
                </select>
              </Field>
              <Field label={t("Mode Jeu Windows")}>
                <select value={editing.game_mode === null ? "" : String(editing.game_mode)} onChange={(e) => setEditing({ ...editing, game_mode: e.target.value === "" ? null : e.target.value === "true" })}>
                  <option value="">{t("Inchangé")}</option><option value="true">{t("Activé")}</option><option value="false">{t("Désactivé")}</option>
                </select>
              </Field>
              <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={editing.high_perf_gpu} onChange={(e) => setEditing({ ...editing, high_perf_gpu: e.target.checked })} />{" "}{t("Forcer le GPU hautes performances pour les jeux en cours (Paramètres graphiques Windows)")}</label>
              <Field label={t("Rappels Adrenalin (un par ligne)")}>
                <textarea rows={3} value={editing.adrenalin_notes.join("\n")} onChange={(e) => setEditing({ ...editing, adrenalin_notes: e.target.value.split("\n").filter((l) => l.trim()) })} />
              </Field>
              <div className="flex justify-end gap-2"><Button kind="ghost" onClick={() => setEditing(null)}>{t("Annuler")}</Button><Button kind="primary" onClick={() => saveProfile(editing)}>{t("Enregistrer")}</Button></div>
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-5" title={t("Mesure des FPS (PresentMon)")} icon={<Timer size={16} />}>
          <p className="mb-3 text-xs text-muted">{t("Utilise PresentMon, fourni avec AMD Software, pour mesurer les images réellement présentées par un programme pendant 10 s. La capture ETW de Windows exige des droits administrateur.")}</p>
          {!st?.presentmon_available && <Notice kind="warn">{t("PresentMon introuvable dans le dossier d'AMD Software.")}</Notice>}
          <div className="flex gap-2">
            <input type="text" className="flex-1" placeholder={t("Nom du processus, ex. RemotePlay.exe")} value={fpsProc} onChange={(e) => setFpsProc(e.target.value)} />
            <Button kind="primary" disabled={!fpsProc || !st?.presentmon_available} busy={busy === "fps"} onClick={() => run("fps", () => call<FrameStats>("amd_measure_fps", { process: fpsProc, seconds: 10 }), (r) => (r.error ? undefined : `${num(r.avg_fps, 1)} FPS`)).then((r) => r && setFps(r))}>{t("Mesurer 10 s")}</Button>
          </div>
          {fps && (
            <div className="mt-4">
              {fps.error ? <Notice kind="error">{fps.error}</Notice> : (
                <KV rows={[[t("Images"), fps.frames], [t("FPS moyens"), num(fps.avg_fps, 1)], [t("1 % bas"), num(fps.p1_low_fps, 1)], [t("Temps d'image"), num(fps.avg_frametime_ms, 2, "ms")], [t("Mode de présentation"), fps.present_mode || "—"]]} />
              )}
            </div>
          )}
          {lhm === false && <div className="mt-3"><StatusBadge status="partial">{t("LibreHardwareMonitor requis")}</StatusBadge></div>}
        </Card>
      </div>
    </>
  );
}
