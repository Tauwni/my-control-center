import { useState } from "react";
import { CheckCircle2, ExternalLink, Gauge as GaugeIcon, ListChecks, Plus, Save, Timer, Trash2, XCircle, Zap } from "lucide-react";
import { Button, Card, Field, Gauge, KV, Notice, PageHeader, Spark, StatusBadge } from "../components/ui";
import { call, type AmdProfile, type AmdStatus, type FrameStats, type WinInfo } from "../lib/api";
import { num, tempColor } from "../lib/format";
import { useAction, useConfig, useLive, useLoad } from "../lib/store";

export default function AmdCenter() {
  const { snap, recent } = useLive();
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [st] = useLoad(() => call<AmdStatus>("amd_status"), []);
  const [win] = useLoad(() => call<WinInfo>("win_info"), []);
  const [editing, setEditing] = useState<AmdProfile | null>(null);
  const [fpsProc, setFpsProc] = useState("");
  const [fps, setFps] = useState<FrameStats | null>(null);

  if (!cfg) return null;
  const g = snap?.gpu;
  const plans = win?.power_plans ?? [];
  const planName = (guid: string) => plans.find((p) => p.guid === guid)?.name ?? (guid ? "mode absent de ce PC" : "inchangé");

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
        title="AMD Center"
        subtitle={st ? `${st.gpu} · RDNA ${st.rdna_gen || "?"}` : "Radeon"}
        icon={<Zap />}
        actions={<Button kind="primary" icon={<ExternalLink size={15} />} disabled={!st?.adrenalin_installed} onClick={() => run("adr", () => call("amd_open_adrenalin"), () => "AMD Software ouvert")}>Ouvrir AMD Software</Button>}
      />

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-8" title="Radeon en temps réel" icon={<GaugeIcon size={16} />}>
          <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
            <Gauge value={g?.load} label="Utilisation" color="var(--secondary)" />
            <Gauge value={g?.temp} max={110} unit="°" label="Température" color={tempColor(g?.temp)} />
            <Gauge value={g?.hotspot} max={110} unit="°" label="Hotspot" color={tempColor(g?.hotspot, 90, 100)} />
            <Gauge value={g?.vram_used_mb != null && g?.vram_total_mb ? (g.vram_used_mb / g.vram_total_mb) * 100 : null} label="VRAM" color="#a3e635" sub={g?.vram_used_mb != null ? `${num(g.vram_used_mb / 1024, 1)} Go` : undefined} />
          </div>
          <div className="mt-5 grid grid-cols-2 gap-6">
            <KV rows={[["Fréquence GPU", num(g?.core_clock, 0, "MHz")], ["Fréquence mémoire", num(g?.mem_clock, 0, "MHz")], ["Consommation", num(g?.power, 1, "W")]]} />
            <KV rows={[["Ventilateur", num(g?.fan_rpm, 0, "RPM")], ["Ventilateur %", num(g?.fan_percent, 0, "%")], ["Source capteurs", snap?.lhm_ok ? "LHM + Windows" : "Windows (charge, VRAM)"]]} />
          </div>
          <div className="mt-4"><Spark data={recent as unknown as Record<string, unknown>[]} k="gpu" color="var(--secondary)" max={100} height={60} /></div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title="Pilote et logiciel" icon={<Zap size={16} />}>
          {st ? (
            <>
              <KV rows={[
                ["GPU", st.gpu],
                ["Architecture", st.rdna_gen ? `RDNA ${st.rdna_gen}` : "inconnue"],
                ["Pilote", st.driver_version],
                ["Date du pilote", st.driver_date],
                ["AMD Software", st.adrenalin_installed ? st.adrenalin_version.split(";")[0] : "non installé"],
              ]} />
              <div className="mt-4 space-y-2 text-sm">
                <div className="flex justify-between"><span className="text-muted">Mode Jeu Windows</span><span>{st.game_mode === null ? "—" : st.game_mode ? "Activé" : "Désactivé"}</span></div>
                <div className="flex justify-between"><span className="text-muted">Planification GPU matérielle</span><span>{st.hags === null ? "par défaut (désactivée)" : st.hags ? "Activée" : "Désactivée"}</span></div>
                <div className="flex justify-between"><span className="text-muted">Optimisations jeux fenêtrés</span><span>{st.windowed_opt === null ? "par défaut" : st.windowed_opt ? "Activées" : "Désactivées"}</span></div>
              </div>
            </>
          ) : <p className="text-sm text-muted">Détection…</p>}
        </Card>

        <Card className="col-span-12" title="Technologies Radeon de ce GPU" icon={<ListChecks size={16} />}>
          <Notice kind="info">
            Disponibilité d'après les listes de compatibilité publiées par AMD pour l'architecture détectée. L'état activé/désactivé de ces options est géré par AMD Software : AMD ne fournit pas d'interface publique pour le lire ou le modifier depuis une autre application (hors SDK ADLX en C++), donc cette page ne prétend pas les piloter.
          </Notice>
          <div className="mt-4 grid grid-cols-1 gap-2 md:grid-cols-2">
            {(st?.features ?? []).map((f) => (
              <div key={f.name} className="flex gap-3 rounded-xl bg-panel2/50 p-3">
                {f.available ? <CheckCircle2 size={18} className="mt-0.5 shrink-0 text-ok" /> : <XCircle size={18} className="mt-0.5 shrink-0 text-muted" />}
                <div>
                  <div className="text-sm font-medium">{f.name} <span className="ml-1 text-xs text-muted">· {f.control}</span></div>
                  <div className="text-xs text-muted">{f.available ? f.detail : "Non pris en charge par ce GPU"}</div>
                </div>
              </div>
            ))}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-7" title="Profils AMD" icon={<Save size={16} />} actions={<Button small icon={<Plus size={13} />} onClick={() => setEditing({ name: "Nouveau profil", power_plan: "", game_mode: true, high_perf_gpu: true, adrenalin_notes: [] })}>Nouveau</Button>}>
          <p className="mb-3 text-xs text-muted">Un profil applique les réglages Windows documentés (mode d'alimentation, Mode Jeu, GPU hautes performances pour les jeux en cours) et rappelle les options à régler dans Adrenalin.</p>
          <div className="space-y-2">
            {cfg.amd.profiles.map((p) => (
              <div key={p.name} className={`rounded-xl border p-3 ${cfg.amd.active_profile === p.name ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="font-medium">{p.name} {cfg.amd.active_profile === p.name && <span className="ml-1 text-xs text-primary">actif</span>}</div>
                    <div className="text-xs text-muted">Alimentation : {planName(p.power_plan)} · Mode Jeu : {p.game_mode === null ? "inchangé" : p.game_mode ? "on" : "off"} · GPU HP : {p.high_perf_gpu ? "oui" : "non"}</div>
                  </div>
                  <div className="flex gap-1">
                    <Button small kind="primary" busy={busy === p.name} onClick={() => run(p.name, () => call<string[]>("amd_apply_profile", { name: p.name }), (r) => `${p.name} : ${r.join(", ") || "appliqué"}`)}>Appliquer</Button>
                    <Button small kind="ghost" onClick={() => setEditing(structuredClone(p))}>Modifier</Button>
                    <Button small kind="ghost" icon={<Trash2 size={13} />} onClick={() => update((d) => { d.amd.profiles = d.amd.profiles.filter((x) => x.name !== p.name); })} />
                  </div>
                </div>
                {p.adrenalin_notes.length > 0 && (
                  <ul className="mt-2 list-inside list-disc text-xs text-muted">{p.adrenalin_notes.map((n, i) => <li key={i}>À régler dans Adrenalin : {n}</li>)}</ul>
                )}
              </div>
            ))}
          </div>
          {editing && (
            <div className="mt-4 space-y-3 rounded-xl border border-primary/40 p-4">
              <Field label="Nom"><input type="text" value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} /></Field>
              <Field label="Mode d'alimentation Windows">
                <select value={editing.power_plan} onChange={(e) => setEditing({ ...editing, power_plan: e.target.value })}>
                  <option value="">Inchangé</option>
                  {plans.map((p) => <option key={p.guid} value={p.guid}>{p.name}</option>)}
                </select>
              </Field>
              <Field label="Mode Jeu Windows">
                <select value={editing.game_mode === null ? "" : String(editing.game_mode)} onChange={(e) => setEditing({ ...editing, game_mode: e.target.value === "" ? null : e.target.value === "true" })}>
                  <option value="">Inchangé</option><option value="true">Activé</option><option value="false">Désactivé</option>
                </select>
              </Field>
              <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={editing.high_perf_gpu} onChange={(e) => setEditing({ ...editing, high_perf_gpu: e.target.checked })} /> Forcer le GPU hautes performances pour les jeux en cours (Paramètres graphiques Windows)</label>
              <Field label="Rappels Adrenalin (un par ligne)">
                <textarea rows={3} value={editing.adrenalin_notes.join("\n")} onChange={(e) => setEditing({ ...editing, adrenalin_notes: e.target.value.split("\n").filter((l) => l.trim()) })} />
              </Field>
              <div className="flex justify-end gap-2"><Button kind="ghost" onClick={() => setEditing(null)}>Annuler</Button><Button kind="primary" onClick={() => saveProfile(editing)}>Enregistrer</Button></div>
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-5" title="Mesure des FPS (PresentMon)" icon={<Timer size={16} />}>
          <p className="mb-3 text-xs text-muted">Utilise PresentMon, fourni avec AMD Software, pour mesurer les images réellement présentées par un programme pendant 10 s. La capture ETW de Windows exige des droits administrateur.</p>
          {!st?.presentmon_available && <Notice kind="warn">PresentMon introuvable dans le dossier d'AMD Software.</Notice>}
          <div className="flex gap-2">
            <input type="text" className="flex-1" placeholder="Nom du processus, ex. RemotePlay.exe" value={fpsProc} onChange={(e) => setFpsProc(e.target.value)} />
            <Button kind="primary" disabled={!fpsProc || !st?.presentmon_available} busy={busy === "fps"} onClick={() => run("fps", () => call<FrameStats>("amd_measure_fps", { process: fpsProc, seconds: 10 }), (r) => (r.error ? undefined : `${num(r.avg_fps, 1)} FPS`)).then((r) => r && setFps(r))}>Mesurer 10 s</Button>
          </div>
          {fps && (
            <div className="mt-4">
              {fps.error ? <Notice kind="error">{fps.error}</Notice> : (
                <KV rows={[["Images", fps.frames], ["FPS moyens", num(fps.avg_fps, 1)], ["1 % bas", num(fps.p1_low_fps, 1)], ["Temps d'image", num(fps.avg_frametime_ms, 2, "ms")], ["Mode de présentation", fps.present_mode || "—"]]} />
              )}
            </div>
          )}
          {snap && !snap.lhm_ok && <div className="mt-3"><StatusBadge status="partial">Températures et puissance GPU : LibreHardwareMonitor requis</StatusBadge></div>}
        </Card>
      </div>
    </>
  );
}
