import { useState } from "react";
import { ExternalLink, Fan, RotateCcw, ShieldCheck, Thermometer } from "lucide-react";
import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Button, Card, Empty, Notice, PageHeader, StatusBadge } from "../components/ui";
import { call, type CoolingStatus, type FcCurve } from "../lib/api";
import { num } from "../lib/format";
import { useAction, useConfig, useLoad } from "../lib/store";
import { useSnap } from "../lib/live";
import { t, tr } from "../lib/i18n";

const PRESETS = ["Silencieux", "Équilibré", "Performance", "Gaming"];

function CurveChart({ curve }: { curve: FcCurve }) {
  const data = curve.points.map(([t, p]) => ({ t, p }));
  return (
    <div className="h-40">
      <ResponsiveContainer width="100%" height="100%">
        <LineChart data={data} margin={{ top: 8, right: 12, bottom: 0, left: -20 }}>
          <CartesianGrid stroke="rgba(255,255,255,0.06)" />
          <XAxis dataKey="t" type="number" domain={[20, 100]} unit="°" tick={{ fill: "#8a90a2", fontSize: 11 }} />
          <YAxis domain={[0, 100]} unit="%" tick={{ fill: "#8a90a2", fontSize: 11 }} />
          <Tooltip contentStyle={{ background: "#151821", border: "1px solid rgba(255,255,255,.1)", borderRadius: 8 }} formatter={(v) => `${v} %`} labelFormatter={(l) => `${l} °C`} />
          <Line type="linear" dataKey="p" stroke="var(--primary)" strokeWidth={2} dot={{ r: 3 }} isAnimationActive={false} />
        </LineChart>
      </ResponsiveContainer>
    </div>
  );
}

export default function Cooling() {
  const snap = useSnap((s) => ({ lhm_ok: s.lhm_ok, fans: s.fans, temps: s.temps }));
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [st, loading, err, reload] = useLoad(() => call<CoolingStatus>("cooling_status"), []);
  const [selected, setSelected] = useState(0);

  if (!cfg) return null;
  const profileFor = (name: string) => cfg.cooling.profiles.find((p) => p.name === name)?.config_file ?? "";
  const setProfile = (name: string, file: string) =>
    update((d) => {
      d.cooling.profiles = d.cooling.profiles.filter((p) => p.name !== name);
      if (file) d.cooling.profiles.push({ name, config_file: file });
    });
  const maxControls = Math.max(0, ...(st?.configs ?? []).map((c) => c.controls.length));
  const cfgSel = st?.configs[selected];

  return (
    <>
      <PageHeader
        title={t("Ventilation")}
        subtitle={t("Ventilation pilotée par FanControl, lue par LibreHardwareMonitor")}
        icon={<Fan />}
        actions={
          <>
            <Button icon={<ExternalLink size={15} />} onClick={() => run("open", () => call("open_target", { target: cfg.cooling.fancontrol_path }))}>{t("Ouvrir FanControl")}</Button>
            <Button kind="danger" icon={<ShieldCheck size={15} />} busy={busy === "safe"} onClick={() => run("safe", () => call<string>("cooling_restore_safe"))}>{t("Restaurer la configuration sûre")}</Button>
          </>
        }
      />

      <div className="mb-[var(--gap)] grid grid-cols-1 gap-3 md:grid-cols-3">
        <Card title={t("FanControl")}>
          <div className="flex flex-wrap items-center gap-2">
            {st ? <StatusBadge status={st.installed ? "ok" : "missing"}>{st.installed ? t("Installé (v{0})", st.version || "?") : t("Non installé")}</StatusBadge> : <span className="text-sm text-muted">{loading ? "…" : err}</span>}
            {st?.installed && <StatusBadge status={st.running ? "ok" : "off"}>{st.running ? t("Lancé") : t("Arrêté")}</StatusBadge>}
          </div>
        </Card>
        <Card title={t("Ventilateurs pilotables")}>
          {maxControls > 0 ? <StatusBadge status="ok">{t("{0} configuré(s)", maxControls)}</StatusBadge> : <StatusBadge status="partial">{t("Monitoring seulement")}</StatusBadge>}
        </Card>
        <Card title={t("Lecture des vitesses")}>
          {snap?.lhm_ok ? <StatusBadge status="ok">{t("{0} capteur(s)", snap.fans.length)}</StatusBadge> : <StatusBadge status="missing">{t("LibreHardwareMonitor requis")}</StatusBadge>}
        </Card>
      </div>

      {st?.installed && maxControls === 0 && (
        <div className="mb-[var(--gap)]">
          <Notice kind="warn" title={t("Contrôle des ventilateurs pas encore disponible")}>{t("Aucune configuration FanControl ne contient de ventilateur pilotable : FanControl doit d'abord détecter et calibrer les ventilateurs (son journal indique que ses capteurs n'ont pas pu s'initialiser, il doit être lancé en administrateur). Seul le monitoring est possible pour l'instant. Une fois les courbes créées dans FanControl, enregistrez une configuration par mode (Fichier > Enregistrer sous) puis associez-les ci-dessous.")}</Notice>
        </div>
      )}

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-5" title={t("Profils")} icon={<Fan size={16} />} actions={<Button small kind="ghost" icon={<RotateCcw size={13} />} onClick={reload}>{t("Actualiser")}</Button>}>
          <p className="mb-3 text-xs text-muted">{t("Chaque mode charge une configuration FanControl (")}<code>{t("FanControl.exe --config")}</code>{t("). MY CONTROL CENTER n'écrit jamais directement dans les contrôleurs de ventilateurs.")}</p>
          <div className="space-y-3">
            {PRESETS.map((name) => {
              const file = profileFor(name);
              const active = cfg.cooling.active_profile === name;
              return (
                <div key={name} className={`rounded-xl border p-3 ${active ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
                  <div className="mb-2 flex items-center justify-between">
                    <span className="font-medium">{tr(name)} {active && <span className="ml-1 text-xs text-primary">{t("actif")}</span>}</span>
                    <Button small kind="primary" disabled={!file} busy={busy === name} onClick={() => run(name, () => call<string>("cooling_apply_profile", { name }))}>{t("Appliquer")}</Button>
                  </div>
                  <select className="w-full" value={file} onChange={(e) => setProfile(name, e.target.value)}>
                    <option value="">{t("— Aucune configuration associée —")}</option>
                    {st?.configs.map((c) => <option key={c.file} value={c.file}>{c.name}</option>)}
                  </select>
                </div>
              );
            })}
          </div>
          <div className="mt-4">
            <label className="text-xs text-muted">{t("Configuration de secours (restauration)")}</label>
            <select className="mt-1 w-full" value={cfg.cooling.safe_config} onChange={(e) => update((d) => { d.cooling.safe_config = e.target.value; })}>
              <option value="">{t("userConfig.json (par défaut)")}</option>
              {st?.configs.map((c) => <option key={c.file} value={c.file}>{c.name}</option>)}
            </select>
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-7" title={t("Courbes des configurations FanControl")} icon={<Thermometer size={16} />}>
          {!st?.configs.length ? (
            <Empty title={t("Aucune configuration trouvée")} icon={<Fan size={28} />}>{st?.config_dir}</Empty>
          ) : (
            <>
              <div className="mb-3 flex flex-wrap gap-2">
                {st.configs.map((c, i) => (
                  <button key={c.file} onClick={() => setSelected(i)} className={`rounded-lg px-3 py-1 text-sm ${i === selected ? "bg-primary/20" : "bg-panel2 text-muted"}`}>{c.name}</button>
                ))}
              </div>
              {cfgSel && (
                <>
                  {cfgSel.error && <Notice kind="error">{cfgSel.error}</Notice>}
                  <div className="mb-2 flex items-center justify-between text-xs text-muted">
                    <span className="truncate">{cfgSel.file}</span>
                    <Button small busy={busy === "switch"} onClick={() => run("switch", () => call<string>("cooling_switch", { file: cfgSel.file }))}>{t("Charger dans FanControl")}</Button>
                  </div>
                  <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                    {cfgSel.curves.map((c) => (
                      <div key={c.name} className="rounded-xl bg-panel2/50 p-3">
                        <div className="mb-1 flex justify-between text-sm"><span className="font-medium">{c.name}</span><span className="text-xs text-muted">{c.kind}</span></div>
                        {c.points.length > 0 ? <CurveChart curve={c} /> : <p className="py-6 text-center text-xs text-muted">{t("Courbe de type « {0} » : pas de points à afficher.", c.kind)}</p>}
                        {c.sensor && <div className="mt-1 truncate text-[11px] text-muted">{t("Capteur : {0}", c.sensor)}</div>}
                      </div>
                    ))}
                  </div>
                  <div className="mt-4">
                    <div className="mb-2 text-sm font-medium">{t("Ventilateurs de cette configuration")}</div>
                    {cfgSel.controls.length === 0 ? (
                      <p className="text-sm text-muted">{t("Aucun ventilateur pilotable dans cette configuration.")}</p>
                    ) : (
                      <table className="w-full text-sm">
                        <tbody>
                          {cfgSel.controls.map((c) => (
                            <tr key={c.identifier} className="border-t border-line/60">
                              <td className="py-1.5">{c.name}</td>
                              <td className="py-1.5 text-muted">{c.manual ? t("Manuel {0}", num(c.manual_value, 0, "%")) : c.curve || "—"}</td>
                              <td className="py-1.5 text-right">{c.enabled ? <StatusBadge status="ok">{t("Activé")}</StatusBadge> : <StatusBadge status="off">{t("Désactivé")}</StatusBadge>}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    )}
                  </div>
                </>
              )}
            </>
          )}
        </Card>

        <Card className="col-span-12" title={t("Vitesses et températures en direct")} icon={<Fan size={16} />}>
          {!snap?.lhm_ok ? (
            <p className="text-sm text-muted">{t("Démarrez LibreHardwareMonitor (page Matériel) pour lire les RPM et les températures.")}</p>
          ) : (
            <div className="grid grid-cols-2 gap-2 md:grid-cols-4 xl:grid-cols-6">
              {snap.fans.map((f) => (
                <div key={f.id || f.name} className="rounded-lg bg-panel2/60 px-3 py-2">
                  <div className="truncate text-xs text-muted">{f.hardware}</div>
                  <div className="text-sm">{f.name}</div>
                  <div className="font-display text-lg font-semibold tabular-nums">{num(f.value, 0, "RPM")}</div>
                </div>
              ))}
              {snap.temps.slice(0, 12).map((t) => (
                <div key={t.id || t.hardware + t.name} className="rounded-lg bg-panel2/30 px-3 py-2">
                  <div className="truncate text-xs text-muted">{t.hardware}</div>
                  <div className="text-sm">{t.name}</div>
                  <div className="font-display text-lg font-semibold tabular-nums">{num(t.value, 1, "°C")}</div>
                </div>
              ))}
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
