import { open } from "@tauri-apps/plugin-dialog";
import { BatteryCharging, ExternalLink, Info, Lock, Monitor, Moon, Power, RotateCcw, Rocket, Speaker, Sun, XCircle } from "lucide-react";
import { Button, Card, Confirm, KV, PageHeader, StatusBadge, Toggle } from "../components/ui";
import { call, type WinInfo } from "../lib/api";
import { duration } from "../lib/format";
import { useAction, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

export default function WindowsManager() {
  const { run, busy } = useAction();
  const [w, loading, , reload] = useLoad(() => call<WinInfo>("win_info"), []);
  const set = (setting: string, value: string) => run(setting, () => call<string>("win_set", { setting, value })).then(() => setTimeout(reload, 400));
  const act = (action: string) => run(action, () => call<string>("win_action", { action, confirmed: true }));
  const openSettings = (uri: string) => call("open_target", { target: uri });

  return (
    <>
      <PageHeader title={t("Windows")} subtitle={w ? `${w.computer} · ${w.static_info.os}` : t("Paramètres Windows")} icon={<Monitor />} actions={<Button busy={loading} onClick={reload}>{t("Actualiser")}</Button>} />

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-6" title={t("Apparence")} icon={<Sun size={16} />}>
          {w && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div><div className="text-sm">{t("Mode sombre des applications")}</div><div className="text-xs text-muted">{t("Thème des applications Windows")}</div></div>
                <Toggle name={t("Applications en mode sombre")} checked={!w.theme.apps_light} onChange={(v) => set("apps_dark", String(v))} />
              </div>
              <div className="flex items-center justify-between">
                <div><div className="text-sm">{t("Mode sombre du système")}</div><div className="text-xs text-muted">{t("Barre des tâches, menu Démarrer")}</div></div>
                <Toggle name={t("Windows en mode sombre")} checked={!w.theme.system_light} onChange={(v) => set("system_dark", String(v))} />
              </div>
              <div className="flex gap-2">
                <Button icon={<Moon size={15} />} onClick={() => set("dark_mode", "true")}>{t("Tout en sombre")}</Button>
                <Button icon={<Sun size={15} />} onClick={() => set("dark_mode", "false")}>{t("Tout en clair")}</Button>
              </div>
              <div className="flex items-center justify-between rounded-xl bg-panel2/50 p-3">
                <div className="flex items-center gap-3">
                  <span className="h-8 w-8 rounded-lg border border-line" style={{ background: w.theme.accent }} />
                  <div><div className="text-sm">{t("Couleur d'accentuation")}</div><div className="text-xs text-muted">{t("{0} — modifiable dans les paramètres Windows", w.theme.accent)}</div></div>
                </div>
                <Button small icon={<ExternalLink size={13} />} onClick={() => openSettings("ms-settings:colors")}>{t("Couleurs")}</Button>
              </div>
              <div className="flex items-center justify-between rounded-xl bg-panel2/50 p-3">
                <div className="min-w-0"><div className="text-sm">{t("Fond d'écran Windows")}</div><div className="truncate text-xs text-muted">{w.theme.wallpaper || "—"}</div></div>
                <Button small onClick={async () => {
                  const f = await open({ filters: [{ name: t("Image"), extensions: ["jpg", "jpeg", "png", "bmp"] }] });
                  if (typeof f === "string") set("wallpaper", f);
                }}>{t("Choisir une image")}</Button>
              </div>
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-6" title={t("Actions rapides")} icon={<Power size={16} />}>
          <div className="grid grid-cols-2 gap-3">
            <Button icon={<Lock size={15} />} busy={busy === "lock"} onClick={() => act("lock")}>{t("Verrouiller")}</Button>
            <Confirm text={t("Mettre le PC en veille maintenant ?")} kind="primary" onConfirm={() => act("sleep")}>{(o) => <Button icon={<Moon size={15} />} onClick={o}>{t("Mise en veille")}</Button>}</Confirm>
            <Confirm text={t("Redémarrer le PC ? Windows laisse 10 secondes pour annuler.")} onConfirm={() => act("restart")}>{(o) => <Button kind="danger" icon={<RotateCcw size={15} />} onClick={o}>{t("Redémarrer")}</Button>}</Confirm>
            <Confirm text={t("Éteindre le PC ? Windows laisse 10 secondes pour annuler.")} onConfirm={() => act("shutdown")}>{(o) => <Button kind="danger" icon={<Power size={15} />} onClick={o}>{t("Éteindre")}</Button>}</Confirm>
          </div>
          <div className="mt-3"><Button kind="ghost" icon={<XCircle size={15} />} onClick={() => act("cancel")}>{t("Annuler un arrêt/redémarrage programmé")}</Button></div>
          {w && (
            <div className="mt-5">
              <KV rows={[[t("Ordinateur"), w.computer], [t("Utilisateur"), w.user], [t("Système"), w.static_info.os], [t("Carte mère"), w.static_info.board], [t("Allumé depuis"), duration(w.uptime_s * 1000)]]} />
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-6" title={t("Alimentation")} icon={<BatteryCharging size={16} />}>
          <div className="space-y-2">
            {w?.power_plans.map((p) => (
              <div key={p.guid} className={`flex items-center justify-between rounded-xl border p-3 ${p.active ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
                <span className="text-sm">{p.name}</span>
                {p.active ? <StatusBadge status="ok">{t("Actif")}</StatusBadge> : <Button small busy={busy === "power_plan"} onClick={() => set("power_plan", p.guid)}>{t("Activer")}</Button>}
              </div>
            ))}
          </div>
          {w && (
            <div className="mt-4 flex items-center justify-between rounded-xl bg-panel2/50 p-3">
              <div><div className="text-sm">{t("Mode Jeu Windows")}</div><div className="text-xs text-muted">{t("Priorise le jeu au premier plan")}</div></div>
              <Toggle name={t("Mode Jeu")} checked={!!w.game_mode} onChange={(v) => set("game_mode", String(v))} />
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-6" title={t("Écrans")} icon={<Monitor size={16} />} actions={<Button small icon={<ExternalLink size={13} />} onClick={() => openSettings("ms-settings:display")}>{t("Affichage")}</Button>}>
          <div className="space-y-2">
            {w?.displays.map((d) => (
              <div key={d.device} className="flex items-center justify-between rounded-xl bg-panel2/50 p-3">
                <div><div className="text-sm">{d.device.replace("\\\\.\\", "")} {d.primary && <span className="ml-1 text-xs text-primary">{t("principal")}</span>}</div><div className="text-xs text-muted">{d.adapter}</div></div>
                <div className="text-right text-sm tabular-nums">{d.width} × {d.height}<div className="text-xs text-muted">{t("{0} Hz · {1} bits", d.hz, d.bits)}</div></div>
              </div>
            ))}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-6" title={t("Périphériques audio")} icon={<Speaker size={16} />} actions={<Button small icon={<ExternalLink size={13} />} onClick={() => openSettings("ms-settings:sound")}>{t("Son")}</Button>}>
          <p className="mb-2 text-xs text-muted">{t("Windows n'offre pas d'interface publique pour changer le périphérique par défaut : le choix se fait dans les paramètres Son.")}</p>
          <div className="space-y-1">
            {w?.audio.map((a, i) => (
              <div key={i} className="flex justify-between rounded-lg bg-panel2/40 px-3 py-1.5 text-sm"><span className="truncate">{a.name}</span><span className="shrink-0 text-xs text-muted">{a.kind}</span></div>
            ))}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-6" title={t("Applications au démarrage")} icon={<Rocket size={16} />} actions={<Button small icon={<ExternalLink size={13} />} onClick={() => openSettings("ms-settings:startupapps")}>{t("Paramètres")}</Button>}>
          <p className="mb-2 text-xs text-muted">{t("Activer/désactiver fonctionne comme le Gestionnaire des tâches (rien n'est supprimé). Les entrées « Machine » demandent les droits administrateur.")}</p>
          <div className="max-h-[360px] space-y-1 overflow-y-auto pr-1">
            {w?.startup.map((s) => (
              <div key={s.scope + s.name} className="flex items-center justify-between gap-3 rounded-lg bg-panel2/40 px-3 py-2">
                <div className="min-w-0"><div className="truncate text-sm">{s.name}</div><div className="truncate text-[11px] text-muted" title={s.command}>{s.scope} · {s.command}</div></div>
                <Toggle name={t("Démarrage : {0}", s.name)} checked={s.enabled} disabled={!s.editable} onChange={(v) => set(`startup:${s.name}`, String(v))} />
              </div>
            ))}
          </div>
        </Card>

        <Card className="col-span-12" title={t("Raccourcis Windows")} icon={<Info size={16} />}>
          <div className="flex flex-wrap gap-2">
            {[[t("Personnalisation"), "ms-settings:personalization"], [t("Graphiques (GPU par application)"), "ms-settings:display-advancedgraphics"], [t("Mode Jeu"), "ms-settings:gaming-gamemode"], [t("Alimentation"), "ms-settings:powersleep"], ["Bluetooth", "ms-settings:bluetooth"], [t("Mises à jour"), "ms-settings:windowsupdate"], [t("Informations système"), "ms-settings:about"]].map(([l, u]) => (
              <Button key={u} small icon={<ExternalLink size={13} />} onClick={() => openSettings(u)}>{l}</Button>
            ))}
          </div>
        </Card>
      </div>
    </>
  );
}
