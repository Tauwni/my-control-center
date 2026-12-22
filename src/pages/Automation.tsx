import { useState } from "react";
import { Bot, FlaskConical, History, Play, Plus, Trash2 } from "lucide-react";
import { Button, Card, Confirm, Empty, Field, Notice, PageHeader, Toggle } from "../components/ui";
import { call, type Action, type AutoEvent, type Game, type Rule, type RpProfile, type WinInfo, type WpStatus } from "../lib/api";
import { time } from "../lib/format";
import { useAction, useConfig, useGpuVendor, useLoad } from "../lib/store";

const TRIGGERS: Record<string, string> = {
  game_start: "Au lancement d'un jeu",
  game_stop: "À la fermeture d'un jeu",
  remoteplay_start: "Au lancement de PS Remote Play",
  remoteplay_stop: "À la fermeture de PS Remote Play",
};

const ACTIONS: Record<string, string> = {
  rgb_profile: "Profil RGB",
  rgb_off: "Éteindre le RGB",
  fan_profile: "Profil de ventilation",
  amd_profile: "Profil AMD",
  rp_profile: "Profil Remote Play Optimizer",
  power_plan: "Mode d'alimentation",
  wallpaper_pause: "Wallpaper Engine : pause",
  wallpaper_play: "Wallpaper Engine : reprendre",
  wallpaper_open: "Wallpaper Engine : changer de fond",
  notify: "Notification",
};

export default function Automation() {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const vendor = useGpuVendor();
  const [games] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [rp] = useLoad(() => call<RpProfile[]>("rp_profiles"), []);
  const [win] = useLoad(() => call<WinInfo>("win_info"), []);
  const [wp] = useLoad(() => call<WpStatus>("wp_status"), []);
  const [log, , , reloadLog] = useLoad(() => call<AutoEvent[]>("automation_log"), [], 4000);
  const [openId, setOpenId] = useState<string | null>(null);

  if (!cfg) return null;

  const valueOptions = (kind: string): [string, string][] | null => {
    switch (kind) {
      case "rgb_profile": return cfg.rgb.profiles.map((p) => [p.name, p.name]);
      case "fan_profile": return cfg.cooling.profiles.map((p) => [p.name, p.name]);
      case "amd_profile": return cfg.amd.profiles.map((p) => [p.name, p.name]);
      case "rp_profile": return (rp ?? []).map((p) => [p.name, p.name]);
      case "power_plan": return (win?.power_plans ?? []).map((p) => [p.guid, p.name]);
      case "wallpaper_open": return (wp?.wallpapers ?? []).map((w) => [w.file, w.title]);
      default: return null;
    }
  };

  const setRule = (id: string, fn: (r: Rule) => void) =>
    update((d) => {
      const r = d.automation.rules.find((x) => x.id === id);
      if (r) fn(r);
    });

  const addRule = () => {
    const id = `rule-${Date.now()}`;
    update((d) => { d.automation.rules.push({ id, name: "Nouvelle règle", enabled: true, trigger: { kind: "game_start", game_id: "" }, actions: [], restore_on_stop: true }); });
    setOpenId(id);
  };

  const gameName = (id: string) => (id ? games?.find((g) => g.id === id)?.name ?? id : "tous les jeux");

  return (
    <>
      <PageHeader
        title="Automatisations"
        subtitle="Scénarios déclenchés par vos jeux et PS Remote Play"
        icon={<Bot />}
        actions={
          <>
            <Toggle checked={cfg.automation.enabled} onChange={(v) => update((d) => { d.automation.enabled = v; })} label="Automatisations actives" />
            <Button kind="primary" icon={<Plus size={15} />} onClick={addRule}>Nouvelle règle</Button>
          </>
        }
      />
      {cfg.general.simulation_mode && <div className="mb-4"><Notice kind="experimental">Mode simulation actif : les règles sont évaluées et journalisées, sans rien modifier.</Notice></div>}

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <div className="col-span-12 space-y-3 xl:col-span-8">
          {cfg.automation.rules.length === 0 && <Card><Empty title="Aucune règle" icon={<Bot size={28} />} /></Card>}
          {cfg.automation.rules.map((r) => {
            const open = openId === r.id;
            return (
              <Card key={r.id} className={r.enabled ? "" : "opacity-60"}>
                <div className="flex items-center justify-between gap-3">
                  <button className="min-w-0 flex-1 text-left" onClick={() => setOpenId(open ? null : r.id)}>
                    <div className="truncate font-medium">{r.name}</div>
                    <div className="text-xs text-muted">
                      {TRIGGERS[r.trigger.kind]}{r.trigger.kind.startsWith("game") ? ` (${gameName(r.trigger.game_id)})` : ""} → {r.actions.length ? r.actions.map((a) => ACTIONS[a.kind] + (a.value && valueOptions(a.kind) ? ` « ${valueOptions(a.kind)!.find(([v]) => v === a.value)?.[1] ?? a.value} »` : a.value ? ` « ${a.value} »` : "")).join(", ") : "aucune action"}
                      {r.restore_on_stop && r.trigger.kind.endsWith("_start") ? " · restauration à la fermeture" : ""}
                    </div>
                  </button>
                  <Confirm
                    text={cfg.general.simulation_mode ? "Simuler les actions de cette règle (rien ne sera modifié) ?" : "Exécuter maintenant les actions de cette règle ? Elles s'appliquent réellement (RGB, ventilation, fond d'écran…) et ne seront pas restaurées automatiquement."}
                    onConfirm={() => run(r.id, () => call<string[]>("automation_test", { id: r.id }), (x) => x.join(" · ") || "Aucune action").then(reloadLog)}
                  >
                    {(o) => <Button small kind="ghost" icon={<Play size={13} />} busy={busy === r.id} onClick={o}>Tester</Button>}
                  </Confirm>
                  <Toggle name={r.name} checked={r.enabled} onChange={(v) => setRule(r.id, (x) => { x.enabled = v; })} />
                </div>
                {open && (
                  <div className="mt-4 space-y-4 border-t border-line pt-4">
                    <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
                      <Field label="Nom"><input type="text" value={r.name} onChange={(e) => setRule(r.id, (x) => { x.name = e.target.value; })} /></Field>
                      <Field label="Déclencheur">
                        <select value={r.trigger.kind} onChange={(e) => setRule(r.id, (x) => { x.trigger.kind = e.target.value; })}>
                          {Object.entries(TRIGGERS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
                        </select>
                      </Field>
                      {r.trigger.kind.startsWith("game") && (
                        <Field label="Jeu">
                          <select value={r.trigger.game_id} onChange={(e) => setRule(r.id, (x) => { x.trigger.game_id = e.target.value; })}>
                            <option value="">Tous les jeux</option>
                            {games?.map((g) => <option key={g.id} value={g.id}>{g.name} ({g.platform})</option>)}
                          </select>
                        </Field>
                      )}
                    </div>
                    <div>
                      <div className="mb-2 text-xs font-medium text-muted">Actions (dans l'ordre)</div>
                      <div className="space-y-2">
                        {r.actions.map((a, i) => {
                          const opts = valueOptions(a.kind);
                          const setA = (fn: (a: Action) => void) => setRule(r.id, (x) => fn(x.actions[i]));
                          return (
                            <div key={i} className="flex gap-2">
                              <select className="w-64" value={a.kind} onChange={(e) => setA((y) => { y.kind = e.target.value; y.value = ""; })}>
                                {Object.entries(ACTIONS).filter(([k]) => k !== "amd_profile" || vendor === "amd" || a.kind === k).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
                              </select>
                              {opts ? (
                                <select className="flex-1" value={a.value} onChange={(e) => setA((y) => { y.value = e.target.value; })}>
                                  <option value="">— choisir —</option>
                                  {opts.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
                                </select>
                              ) : a.kind === "notify" ? (
                                <input type="text" className="flex-1" value={a.value} onChange={(e) => setA((y) => { y.value = e.target.value; })} placeholder="Texte de la notification" />
                              ) : <div className="flex-1" />}
                              <Button small kind="ghost" icon={<Trash2 size={13} />} onClick={() => setRule(r.id, (x) => { x.actions.splice(i, 1); })} />
                            </div>
                          );
                        })}
                      </div>
                      <div className="mt-2"><Button small icon={<Plus size={13} />} onClick={() => setRule(r.id, (x) => { x.actions.push({ kind: "rgb_profile", value: "" }); })}>Ajouter une action</Button></div>
                    </div>
                    {r.trigger.kind.endsWith("_start") && (
                      <Toggle checked={r.restore_on_stop} onChange={(v) => setRule(r.id, (x) => { x.restore_on_stop = v; })} label="Restaurer l'état précédent à la fermeture (RGB, ventilation, alimentation, Mode Jeu, fond d'écran)" />
                    )}
                    <div className="flex justify-end"><Button small kind="danger" icon={<Trash2 size={13} />} onClick={() => update((d) => { d.automation.rules = d.automation.rules.filter((x) => x.id !== r.id); })}>Supprimer la règle</Button></div>
                  </div>
                )}
              </Card>
            );
          })}
          <Notice kind="info">
            Détection : un jeu est considéré lancé quand un processus tourne depuis son dossier d'installation (vérifié toutes les 3 s), qu'il ait été lancé depuis MY CONTROL CENTER ou ailleurs. Une règle propre à un jeu remplace les règles « tous les jeux » pour ce jeu.
          </Notice>
        </div>

        <Card className="col-span-12 xl:col-span-4" title="Journal" icon={<History size={16} />}>
          {!log?.length ? <p className="text-sm text-muted">Aucun déclenchement depuis le démarrage.</p> : (
            <div className="space-y-2">
              {log.map((e, i) => (
                <div key={i} className="rounded-lg bg-panel2/50 p-2.5 text-xs">
                  <div className="flex justify-between"><span className="font-medium">{e.rule}</span><span className="text-muted">{time(e.ts)}</span></div>
                  <div className="text-muted">{TRIGGERS[e.event] ?? e.event}{e.simulated && <FlaskConical size={11} className="ml-1 inline" />}</div>
                  <ul className="mt-1 list-inside list-disc">{e.results.map((r, j) => <li key={j}>{r}</li>)}</ul>
                </div>
              ))}
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
