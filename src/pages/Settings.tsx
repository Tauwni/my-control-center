import { SetupPanel } from "../components/Setup";
import { LauncherSettings } from "../components/LauncherSettings";
import { UpdatePanel } from "../components/Updates";
import { DiagReportCard } from "../components/DiagReport";
import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { FileDown, FileUp, FolderOpen, Plus, RotateCcw, Settings as SettingsIcon, Stethoscope, Trash2 } from "lucide-react";
import { Button, Card, Confirm, Field, PageHeader, Slider, StatusBadge, Toggle, type Avail } from "../components/ui";
import { call, type AppConfig, type LogEntry, type ModuleDiag } from "../lib/api";
import { time } from "../lib/format";
import { useAction, useConfig, useLoad } from "../lib/store";
import { LANGS, t } from "../lib/i18n";

type Cat = "general" | "launcher" | "appearance" | "hardware" | "integrations" | "notifications" | "storage" | "shortcuts" | "backup" | "privacy" | "logs" | "diagnostics";
const CATS: [Cat, string][] = [
  ["general", t("Général")], ["launcher", t("Discord et Steam")], ["appearance", t("Apparence")], ["hardware", t("Matériel")], ["integrations", t("Intégrations")], ["notifications", t("Notifications")],
  ["storage", t("Stockage & statistiques")], ["shortcuts", t("Raccourcis")], ["backup", t("Sauvegarde")], ["privacy", t("Confidentialité")], ["logs", t("Journaux")], ["diagnostics", t("Diagnostics")],
];

const THEMES: [string, string, string][] = [["dark", "Dark Gaming", "#0b0d12"], ["amoled", "AMOLED Black", "#000000"], ["minimal", "Minimal", "#15171c"], ["custom", "Custom Theme", ""]];

function PathField({ label, value, onChange, exts }: { label: string; value: string; onChange: (v: string) => void; exts?: string[] }) {
  return (
    <Field label={label}>
      <div className="flex gap-2">
        <input type="text" className="flex-1" value={value} onChange={(e) => onChange(e.target.value)} />
        <Button icon={<FolderOpen size={14} />} onClick={async () => { const f = await open({ filters: exts ? [{ name: t("Fichier"), extensions: exts }] : undefined }); if (typeof f === "string") onChange(f); }} />
      </div>
    </Field>
  );
}

export default function Settings() {
  const { cfg, update, replace } = useConfig();
  const { run } = useAction();
  const [cat, setCat] = useState<Cat>("general");
  const [logs, , , reloadLogs] = useLoad(() => (cat === "logs" ? call<LogEntry[]>("get_logs") : Promise.resolve([] as LogEntry[])), [cat]);
  const [diag, diagLoading, , reloadDiag] = useLoad(() => (cat === "diagnostics" ? call<ModuleDiag[]>("diagnostics") : Promise.resolve([] as ModuleDiag[])), [cat]);
  const [dataDir] = useLoad(() => call<string>("data_dir"), []);
  if (!cfg) return null;
  const u = update;

  return (
    <>
      <PageHeader title={t("Paramètres")} subtitle={t("Configuration de MY CONTROL CENTER")} icon={<SettingsIcon />} />
      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <nav className="col-span-12 space-y-1 lg:col-span-3 xl:col-span-2">
          {CATS.map(([id, l]) => (
            <button key={id} onClick={() => setCat(id)} className={`block w-full rounded-lg px-3 py-2 text-left text-sm ${cat === id ? "bg-primary/15 text-fg" : "text-muted hover:bg-white/5"}`}>{l}</button>
          ))}
        </nav>
        <div className="col-span-12 space-y-[var(--gap)] lg:col-span-9 xl:col-span-10">
          {cat === "general" && (
            <Card title={t("Général")}>
              <div className="space-y-4">
                <Toggle checked={cfg.general.simulation_mode} onChange={(v) => u((d) => { d.general.simulation_mode = v; })} label={t("Mode simulation : les actions qui modifient le système sont seulement journalisées")} />
                <Toggle checked={cfg.general.start_with_windows} onChange={(v) => u((d) => { d.general.start_with_windows = v; })} label={t("Démarrer avec Windows (réduit)")} />
                <div className="max-w-xs">
                  <Field label={t("Langue")} hint={t("L'application se recharge aussitôt. Le texte affiché sur Discord suit cette langue.")}>
                    <select value={cfg.general.language} onChange={(e) => { const v = e.target.value; void u((d) => { d.general.language = v; }).then(() => location.reload()); }}>
                      <option value="auto">{t("Automatique (langue de Windows)")}</option>
                      {LANGS.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
                    </select>
                  </Field>
                </div>
              </div>
            </Card>
          )}
          {cat === "general" && (
            <Card title={t("Mises à jour")}>
              <UpdatePanel />
            </Card>
          )}
          {cat === "general" && (
            <Card title={t("Programmes compagnons")}>
              <SetupPanel />
            </Card>
          )}

          {cat === "launcher" && <LauncherSettings />}

          {cat === "appearance" && (
            <Card title={t("Apparence")}>
              <div className="mb-5 grid grid-cols-2 gap-3 md:grid-cols-4">
                {THEMES.map(([id, label, bg]) => (
                  <button key={id} onClick={() => u((d) => { d.appearance.theme = id; })} className={`rounded-xl border p-3 text-left ${cfg.appearance.theme === id ? "border-primary" : "border-line"}`}>
                    <div className="mb-2 h-14 rounded-lg border border-line" style={{ background: id === "custom" ? cfg.appearance.background : bg }}>
                      <div className="m-2 h-2 w-1/2 rounded-full" style={{ background: cfg.appearance.primary }} />
                      <div className="mx-2 h-2 w-1/3 rounded-full" style={{ background: cfg.appearance.secondary }} />
                    </div>
                    <div className="text-sm">{label}</div>
                  </button>
                ))}
              </div>
              <div className="grid grid-cols-1 gap-5 md:grid-cols-3">
                <Field label={t("Couleur principale")}><input type="color" value={cfg.appearance.primary} onChange={(e) => u((d) => { d.appearance.primary = e.target.value; })} /></Field>
                <Field label={t("Couleur secondaire")}><input type="color" value={cfg.appearance.secondary} onChange={(e) => u((d) => { d.appearance.secondary = e.target.value; })} /></Field>
                <Field label={t("Fond (thème Custom)")}><input type="color" value={cfg.appearance.background} onChange={(e) => u((d) => { d.appearance.background = e.target.value; })} /></Field>
                <Slider label={t("Opacité des panneaux")} value={Math.round(cfg.appearance.transparency * 100)} min={30} max={100} unit="%" onChange={(v) => u((d) => { d.appearance.transparency = v / 100; })} />
                <Slider label={t("Taille des éléments")} value={Math.round(cfg.appearance.scale * 100)} min={80} max={130} step={5} unit="%" onChange={(v) => u((d) => { d.appearance.scale = v / 100; })} />
                <Field label={t("Densité")}>
                  <select value={cfg.appearance.density} onChange={(e) => u((d) => { d.appearance.density = e.target.value; })}><option value="comfortable">{t("Confortable")}</option><option value="compact">{t("Compacte")}</option></select>
                </Field>
              </div>
              <div className="mt-5"><Toggle checked={cfg.appearance.animations} onChange={(v) => u((d) => { d.appearance.animations = v; })} label={t("Animations")} /></div>
            </Card>
          )}

          {cat === "hardware" && (
            <Card title={t("Matériel et capteurs")}>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <Field label={t("Fréquence de rafraîchissement")} hint={t("Intervalle de lecture des capteurs")}>
                  <select value={cfg.hardware.poll_ms} onChange={(e) => u((d) => { d.hardware.poll_ms = Number(e.target.value); })}>{[500, 1000, 2000, 5000].map((v) => <option key={v} value={v}>{v / 1000} s</option>)}</select>
                </Field>
                <PathField label={t("LibreHardwareMonitor.exe")} value={cfg.hardware.lhm_path} exts={["exe"]} onChange={(v) => u((d) => { d.hardware.lhm_path = v; })} />
                <Field label={t("URL du serveur LibreHardwareMonitor")}><input type="text" value={cfg.hardware.lhm_url} onChange={(e) => u((d) => { d.hardware.lhm_url = e.target.value; })} /></Field>
                <Field label={t("Hôte pour la latence")} hint={t("Vide = passerelle (box) détectée")}><input type="text" value={cfg.hardware.latency_host} onChange={(e) => u((d) => { d.hardware.latency_host = e.target.value.trim(); })} /></Field>
                <Field label={t("Alerte température CPU (°C)")}><input type="number" value={cfg.hardware.cpu_temp_alert} onChange={(e) => u((d) => { d.hardware.cpu_temp_alert = Number(e.target.value); })} /></Field>
                <Field label={t("Alerte température GPU (°C)")}><input type="number" value={cfg.hardware.gpu_temp_alert} onChange={(e) => u((d) => { d.hardware.gpu_temp_alert = Number(e.target.value); })} /></Field>
              </div>
            </Card>
          )}

          {cat === "integrations" && (
            <Card title={t("Intégrations (RGB, ventilation, AMD, fonds d'écran, Remote Play)")}>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <Field label={t("Hôte SDK OpenRGB")}><input type="text" value={cfg.rgb.host} onChange={(e) => u((d) => { d.rgb.host = e.target.value; })} /></Field>
                <Field label={t("Port SDK OpenRGB")}><input type="number" value={cfg.rgb.port} onChange={(e) => u((d) => { d.rgb.port = Number(e.target.value); })} /></Field>
                <PathField label={t("OpenRGB.exe")} value={cfg.rgb.openrgb_path} exts={["exe"]} onChange={(v) => u((d) => { d.rgb.openrgb_path = v; })} />
                <PathField label={t("FanControl.exe")} value={cfg.cooling.fancontrol_path} exts={["exe"]} onChange={(v) => u((d) => { d.cooling.fancontrol_path = v; })} />
                <PathField label={t("wallpaper64.exe (Wallpaper Engine)")} value={cfg.wallpaper.exe_path} exts={["exe"]} onChange={(v) => u((d) => { d.wallpaper.exe_path = v; })} />
                <PathField label={t("RemotePlay.exe (PS Remote Play)")} value={cfg.remote_play.exe_path} exts={["exe"]} onChange={(v) => u((d) => { d.remote_play.exe_path = v; })} />
                <Field label={t("IP de la PS5")}><input type="text" value={cfg.remote_play.ps5_ip} onChange={(e) => u((d) => { d.remote_play.ps5_ip = e.target.value.trim(); })} /></Field>
              </div>
            </Card>
          )}

          {cat === "notifications" && (
            <Card title={t("Notifications")}>
              <div className="space-y-4">
                <Toggle checked={cfg.notifications.temp_alerts} onChange={(v) => u((d) => { d.notifications.temp_alerts = v; })} label={t("Alertes de température")} />
                <Toggle checked={cfg.notifications.automation_toasts} onChange={(v) => u((d) => { d.notifications.automation_toasts = v; })} label={t("Afficher le résultat des automatisations")} />
              </div>
            </Card>
          )}

          {cat === "storage" && (
            <Card title={t("Stockage & statistiques")}>
              <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                <Toggle checked={cfg.stats.enabled} onChange={(v) => u((d) => { d.stats.enabled = v; })} label={t("Enregistrer l'historique")} />
                <Field label={t("Échantillonnage")}>
                  <select value={cfg.stats.sample_interval_s} onChange={(e) => u((d) => { d.stats.sample_interval_s = Number(e.target.value); })}>{[2, 5, 10, 30, 60].map((v) => <option key={v} value={v}>{t("toutes les {0} s", v)}</option>)}</select>
                </Field>
                <Field label={t("Conservation")}>
                  <select value={cfg.stats.retention_days} onChange={(e) => u((d) => { d.stats.retention_days = Number(e.target.value); })}>{[7, 30, 90, 180, 365].map((v) => <option key={v} value={v}>{t("{0} jours", v)}</option>)}</select>
                </Field>
              </div>
              <div className="mt-5 flex items-center justify-between">
                <span className="text-xs text-muted selectable">{t("Dossier des données : {0}", dataDir)}</span>
                <Confirm text={t("Supprimer tout l'historique (mesures, sessions, lancements, tests Remote Play) ? C'est définitif.")} onConfirm={() => run("clear", () => call("stats_clear"), () => t("Historique supprimé"))}>
                  {(o) => <Button kind="danger" icon={<Trash2 size={14} />} onClick={o}>{t("Effacer l'historique")}</Button>}
                </Confirm>
              </div>
            </Card>
          )}

          {cat === "shortcuts" && (
            <Card title={t("Raccourcis de l'accueil")}>
              <div className="space-y-2">
                {cfg.dashboard_shortcuts.map((s, i) => (
                  <div key={i} className="flex gap-2">
                    <input type="text" className="w-60" value={s.label} onChange={(e) => u((d) => { d.dashboard_shortcuts[i].label = e.target.value; })} />
                    <input type="text" className="flex-1" value={s.target} placeholder={t("programme, dossier, URL ou ms-settings:…")} onChange={(e) => u((d) => { d.dashboard_shortcuts[i].target = e.target.value; })} />
                    <Button kind="ghost" icon={<Trash2 size={14} />} onClick={() => u((d) => { d.dashboard_shortcuts.splice(i, 1); })} />
                  </div>
                ))}
              </div>
              <div className="mt-3"><Button icon={<Plus size={14} />} onClick={() => u((d) => { d.dashboard_shortcuts.push({ label: t("Nouveau"), target: "" }); })}>{t("Ajouter")}</Button></div>
            </Card>
          )}

          {cat === "backup" && (
            <Card title={t("Sauvegarde de la configuration")}>
              <div className="flex flex-wrap gap-2">
                <Button icon={<FileDown size={15} />} onClick={async () => { const p = await save({ defaultPath: "my-control-center-config.json", filters: [{ name: "JSON", extensions: ["json"] }] }); if (p) run("exp", () => call("export_config", { path: p }), () => t("Configuration exportée")); }}>{t("Exporter")}</Button>
                <Button icon={<FileUp size={15} />} onClick={async () => { const p = await open({ filters: [{ name: "JSON", extensions: ["json"] }] }); if (typeof p === "string") run("imp", () => call<AppConfig>("import_config", { path: p }), () => t("Configuration importée")).then((c) => c && replace(c)); }}>{t("Importer")}</Button>
                <Confirm text={t("Revenir à la configuration par défaut ? L'actuelle est sauvegardée en config.json.before-reset.")} onConfirm={() => run("reset", () => call<AppConfig>("reset_config"), () => t("Configuration réinitialisée")).then((c) => c && replace(c))}>
                  {(o) => <Button kind="danger" icon={<RotateCcw size={15} />} onClick={o}>{t("Réinitialiser")}</Button>}
                </Confirm>
              </div>
            </Card>
          )}

          {cat === "privacy" && (
            <Card title={t("Confidentialité")}>
              <ul className="list-inside list-disc space-y-2 text-sm text-fg/85">
                <li>{t("Aucune télémétrie, aucun compte, aucune donnée envoyée automatiquement.")}</li>
                <li>{t("Requêtes vers Internet : les jaquettes Steam absentes du cache local (CDN Steam, identifiant du jeu uniquement) et la recherche de mises à jour sur GitHub.")}</li>
                <li>{t("Rapport de diagnostic (Diagnostics) : créé seulement à votre demande, anonymisé, relu par vous et publié par vous sur GitHub.")}</li>
                <li>{t("Réseau local : OpenRGB (127.0.0.1:6742), LibreHardwareMonitor (127.0.0.1:8085), ping de la passerelle et de la PS5, requête de découverte PS5 (lecture seule).")}</li>
                <li>{t("Discord : si l'option est activée, l'application Discord de ce PC reçoit « Sur le launcher » et l'affiche sur votre profil (réglable dans Discord et Steam).")}</li>
                <li>{t("Aucun mot de passe n'est demandé ni stocké. Configuration, statistiques et journaux restent dans {0}.", dataDir)}</li>
              </ul>
            </Card>
          )}

          {cat === "logs" && (
            <Card title={t("Journaux")} actions={<Button small onClick={reloadLogs}>{t("Actualiser")}</Button>}>
              <div className="max-h-[560px] overflow-y-auto font-mono text-xs">
                {(logs ?? []).slice().reverse().map((l, i) => (
                  <div key={i} className="flex gap-3 border-b border-line/40 py-1 selectable">
                    <span className="text-muted">{time(l.ts)}</span>
                    <span className={l.level === "error" ? "text-badtext" : l.level === "warn" ? "text-amber-300" : "text-sky-300"}>{l.level}</span>
                    <span className="text-muted">{l.module}</span>
                    <span>{l.message}</span>
                  </div>
                ))}
                {!logs?.length && <p className="text-muted">{t("Aucune entrée.")}</p>}
              </div>
              <p className="mt-2 text-xs text-muted">{t("Fichiers complets (JSON lines) : {0}\\logs", dataDir)}</p>
            </Card>
          )}

          {cat === "diagnostics" && <DiagReportCard />}
          {cat === "diagnostics" && (
            <Card title={t("Diagnostics des modules et dépendances")} actions={<Button small icon={<Stethoscope size={13} />} busy={diagLoading} onClick={reloadDiag}>{t("Relancer")}</Button>}>
              <div className="space-y-2">
                {(diag ?? []).map((d) => (
                  <div key={d.module} className="flex items-start justify-between gap-3 rounded-lg bg-panel2/50 px-3 py-2">
                    <div><div className="text-sm">{d.module}</div><div className="text-xs text-muted selectable">{d.detail}</div></div>
                    <StatusBadge status={d.status as Avail} />
                  </div>
                ))}
              </div>
            </Card>
          )}
        </div>
      </div>
    </>
  );
}
