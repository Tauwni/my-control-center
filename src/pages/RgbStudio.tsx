import { useState } from "react";
import { AlertTriangle, Check, Lightbulb, Palette, Pencil, Play, Plus, Power, RefreshCw, Save, Sparkles, Square, Trash2, Undo2 } from "lucide-react";
import { Button, Card, Confirm, Empty, Notice, PageHeader, Slider, StatusBadge, Toggle } from "../components/ui";
import { call, type RgbDevice, type RgbProfile, type RgbStatus, type RgbVendor } from "../lib/api";
import { useAction, useConfig, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

const EFFECTS: { id: string; label: string; hint: string }[] = [
  { id: "static", label: t("Fixe"), hint: t("Une seule couleur, sans animation.") },
  { id: "breathing", label: t("Respiration"), hint: t("La couleur s'allume et s'éteint doucement.") },
  { id: "rainbow", label: t("Arc-en-ciel"), hint: t("Toutes les couleurs défilent en même temps.") },
  { id: "wave", label: t("Vague"), hint: t("Vos couleurs se déplacent d'un appareil à l'autre.") },
  { id: "cycle", label: t("Cycle"), hint: t("Passe d'une de vos couleurs à la suivante.") },
];

const PROFILE_HINTS: Record<string, string> = {
  Desktop: t("Violet fixe, sobre"),
  Gaming: t("Vague rouge / violet"),
  Night: t("Très faible, pour la nuit"),
  Performance: t("Rouge qui respire"),
  "PlayStation Remote Play": t("Bleu PlayStation"),
};

const hex = (c: { r: number; g: number; b: number }) => `#${[c.r, c.g, c.b].map((x) => x.toString(16).padStart(2, "0")).join("")}`;

function DeviceCard({ d, onMode, onColor, busy }: { d: RgbDevice; onMode: (mode: string) => void; onColor: (c: string) => void; busy: boolean }) {
  const active = d.modes[d.active_mode]?.name ?? "?";
  const [color, setColor] = useState(d.colors[0] ? hex(d.colors[0]) : "#ffffff");
  return (
    <div className="rounded-xl border border-line bg-panel2/50 p-4">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate font-medium" title={d.name}>{d.name}</div>
          <div className="text-xs text-muted">{t("{0} · {1} · {2} LED · {3} zone(s)", d.type_name, d.vendor, d.colors.length, d.zones.length)}</div>
        </div>
        <span className="shrink-0 rounded-md bg-white/5 px-2 py-0.5 text-[11px] text-muted">{active}</span>
      </div>
      <div className="my-3 flex h-3 overflow-hidden rounded-full">
        {(d.colors.length ? d.colors : [{ r: 40, g: 40, b: 40 }]).slice(0, 80).map((c, i) => (
          <div key={i} className="flex-1" style={{ background: hex(c) }} />
        ))}
      </div>
      <div className="flex items-center gap-2">
        <select className="flex-1" value="" onChange={(e) => e.target.value && onMode(e.target.value)}>
          <option value="">{t("Mode matériel…")}</option>
          {d.modes.map((m) => <option key={m.index} value={m.name}>{m.name}</option>)}
        </select>
        <input type="color" value={color} onChange={(e) => setColor(e.target.value)} />
        <Button small busy={busy} onClick={() => onColor(color)}>{t("Couleur")}</Button>
      </div>
    </div>
  );
}

/** Other RGB software (Razer, Armoury Crate, Mystic Light…): the user picks which ones may be stopped, and how they come back. */
function OtherSoftware({ onChange }: { onChange: () => void }) {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [vendors, loading, , reload] = useLoad(() => call<RgbVendor[]>("rgbsoft_status"), [], 15000);
  if (!cfg || !vendors) return null;
  const sw = cfg.rgb.software;
  const present = vendors.filter((v) => v.installed);
  if (!present.length) return null;
  const running = present.filter((v) => v.running);
  const stoppedByApp = present.filter((v) => v.stopped_by_app);
  const selected = present.filter((v) => sw.selected.includes(v.id));
  const selectedRunning = selected.filter((v) => v.running);
  const adminNeeded = selectedRunning.some((v) => v.needs_admin);
  const done = () => { reload(); setTimeout(onChange, 800); };
  const toggle = (id: string, on: boolean) =>
    update((d) => { d.rgb.software.selected = on ? [...new Set([...d.rgb.software.selected, id])] : d.rgb.software.selected.filter((x) => x !== id); });

  return (
    <Card
      className="mb-[var(--gap)]"
      title={t("Autres logiciels RGB")}
      icon={<AlertTriangle size={16} />}
      actions={<Button small kind="ghost" icon={<RefreshCw size={13} />} busy={loading} onClick={reload}>{t("Actualiser")}</Button>}
    >
      <p className="mb-3 text-xs text-muted">{t("Deux logiciels sur le même appareil = couleurs qui clignotent. Cochez ceux que MY CONTROL CENTER peut fermer (rien n'est désinstallé, ils reviennent au prochain démarrage).")}</p>
      <div className="grid grid-cols-1 gap-2 lg:grid-cols-2 2xl:grid-cols-3">
        {present.map((v) => (
          <label key={v.id} className={`flex cursor-pointer gap-3 rounded-xl border p-3 ${sw.selected.includes(v.id) ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
            <input type="checkbox" className="mt-1" checked={sw.selected.includes(v.id)} onChange={(e) => toggle(v.id, e.target.checked)} />
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{v.label}</span>
                {v.running ? <StatusBadge status="partial">{t("En cours")}</StatusBadge> : v.stopped_by_app ? <StatusBadge status="off">{t("Arrêté par MCC")}</StatusBadge> : <StatusBadge status="off">{t("Arrêté")}</StatusBadge>}
              </div>
              {v.running && (
                <div className="mt-0.5 text-[11px] text-muted">
                  {[v.processes.length ? t("programmes : {0}", v.processes.join(", ")) : "", v.services.length ? t("services : {0}", v.services.join(", ")) : ""].filter(Boolean).join(" · ")}
                </div>
              )}
              {v.warning && <div className="mt-1 text-[11px] text-amber-200/80">{v.warning}</div>}
            </div>
          </label>
        ))}
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-x-6 gap-y-3">
        <Toggle checked={sw.stop_before_apply} onChange={(v) => update((d) => { d.rgb.software.stop_before_apply = v; })} label={t("Arrêter automatiquement ceux cochés avant d'appliquer un effet ou un profil")} />
        <Toggle checked={sw.restart_on_exit} onChange={(v) => update((d) => { d.rgb.software.restart_on_exit = v; })} label={t("Les relancer quand je ferme MY CONTROL CENTER")} />
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-2">
        <Confirm
          kind="primary"
          text={t("Arrêter maintenant : {0} ?{1}", selectedRunning.map((v) => v.label).join(", "), adminNeeded ? t(" Windows va demander l'autorisation administrateur pour arrêter leurs services.") : "")}
          onConfirm={() => run("swstop", () => call<string[]>("rgbsoft_stop", { ids: [] }), (r) => r.join(" · ")).then(done)}
        >
          {(o) => <Button kind="primary" icon={<Square size={14} />} busy={busy === "swstop"} disabled={!selectedRunning.length} onClick={o}>{t("Arrêter la sélection{0}", selectedRunning.length ? ` (${selectedRunning.length})` : "")}</Button>}
        </Confirm>
        <Button icon={<Play size={14} />} busy={busy === "swrestart"} disabled={!stoppedByApp.length} onClick={() => run("swrestart", () => call<string[]>("rgbsoft_restart"), (r) => r.join(" · ")).then(done)}>{t("Relancer ce que j'ai arrêté{0}", stoppedByApp.length ? ` (${stoppedByApp.length})` : "")}</Button>
        <span className="text-xs text-muted">
          {running.length ? t("{0} en cours sur ce PC", running.length) : t("Aucun ne tourne actuellement")}
          {!selected.length && t(" · cochez ceux à arrêter")}
        </span>
      </div>
    </Card>
  );
}

export default function RgbStudio() {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [st, loading, , reload] = useLoad(() => call<RgbStatus>("rgb_status"), []);
  const [effect, setEffect] = useState("wave");
  const [colors, setColors] = useState<string[]>(["#ff3b5c", "#7c5cff"]);
  const [speed, setSpeed] = useState(50);
  const [brightness, setBrightness] = useState(100);
  const [devices, setDevices] = useState<string[]>([]);
  const [newName, setNewName] = useState("");
  const [showDevices, setShowDevices] = useState(false);

  if (!cfg) return null;
  const deviceNames = [...new Set(st?.devices.map((d) => d.name) ?? [])];
  const eff = EFFECTS.find((e) => e.id === effect) ?? EFFECTS[0];
  const ok = !!st?.connected;
  const now = st?.effect_running
    ? t("Effet animé en cours ({0})", EFFECTS.find((e) => e.id === st.effect_running)?.label ?? st.effect_running)
    : cfg.rgb.active_profile
      ? t("Profil « {0} »", cfg.rgb.active_profile)
      : t("Éclairage d'origine (MY CONTROL CENTER ne pilote rien)");

  const apply = () =>
    run("apply", () => call<string[]>("rgb_effect", { effect, colors, speed, brightness, devices }), (r) => r.join(" · ")).then(reload);

  const saveProfile = () => {
    const name = newName.trim();
    if (!name) return;
    const p: RgbProfile = { name, kind: effect === "static" ? "static" : "software", colors, effect, speed, brightness, devices, openrgb_profile: "" };
    update((d) => {
      d.rgb.profiles = d.rgb.profiles.filter((x) => x.name !== name);
      d.rgb.profiles.push(p);
    });
    setNewName("");
  };

  const loadProfile = (p: RgbProfile) => {
    if (p.kind === "static" || p.kind === "software") {
      setEffect(p.kind === "static" ? "static" : p.effect);
      setColors(p.colors.length ? p.colors : ["#ffffff"]);
      setSpeed(p.speed);
      setBrightness(p.brightness);
      setDevices(p.devices);
    }
  };

  const applyProfile = (p: RgbProfile) =>
    run("p:" + p.name, () => call<string[]>("rgb_apply_profile", { name: p.name }), () => t("{0} appliqué", p.name)).then(() => { update((d) => { d.rgb.active_profile = p.name; }); reload(); });

  return (
    <>
      <PageHeader
        title={t("Éclairage RGB")}
        subtitle={ok ? t("{0} appareils pilotés via OpenRGB", st!.devices.length) : t("Éclairage de vos appareils")}
        icon={<Palette />}
        actions={
          <>
            <Button icon={<RefreshCw size={15} />} busy={loading} onClick={reload}>{t("Actualiser")}</Button>
            {!st?.openrgb_running && <Button kind="primary" icon={<Play size={15} />} busy={busy === "start"} onClick={() => run("start", () => call<string>("rgb_start_openrgb")).then(() => setTimeout(reload, 3000))}>{t("Lancer OpenRGB")}</Button>}
          </>
        }
      />

      {st && !ok && (
        <div className="mb-[var(--gap)]"><Notice kind="warn" title={t("OpenRGB n'est pas joignable")}>{t("Lancez OpenRGB (bouton en haut) : c'est lui qui parle à vos appareils.")}</Notice></div>
      )}

      {/* 1. What is on now + the two safe exits */}
      <Card className="mb-[var(--gap)]">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <div className="text-xs uppercase tracking-wider text-muted">{t("En ce moment")}</div>
            <div className="mt-0.5 font-display text-lg font-semibold">{now}</div>
          </div>
          <div className="flex flex-wrap gap-2">
            <Confirm
              kind="primary"
              text={t("Revenir à l'éclairage d'avant MY CONTROL CENTER ? Les effets de l'application s'arrêtent, chaque appareil reprend son mode d'origine (ou son animation intégrée) et les logiciels RGB arrêtés par l'application sont relancés.")}
              onConfirm={() => run("orig", () => call<string[]>("rgb_restore_original"), () => t("Éclairage d'origine rétabli")).then(() => { update((d) => { d.rgb.active_profile = ""; }); reload(); })}
            >
              {(o) => <Button kind="primary" icon={<Undo2 size={15} />} busy={busy === "orig"} disabled={!ok} onClick={o}>{t("Éclairage d'origine")}</Button>}
            </Confirm>
            <Button kind="danger" icon={<Power size={15} />} disabled={!ok} onClick={() => run("off", () => call<string[]>("rgb_effect", { effect: "static", colors: ["#000000"], speed: 0, brightness: 0, devices: [] }), () => t("Éclairage éteint")).then(reload)}>{t("Tout éteindre")}</Button>
          </div>
        </div>
      </Card>

      {/* 2. One-click profiles */}
      <Card className="mb-[var(--gap)]" title={t("Profils en un clic")} icon={<Sparkles size={16} />}>
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5">
          {cfg.rgb.profiles.map((p) => {
            const active = cfg.rgb.active_profile === p.name;
            const bg = p.colors.length > 1 ? `linear-gradient(120deg, ${p.colors.join(", ")})` : p.colors[0] ?? "#333";
            return (
              <div key={p.name} className={`group relative overflow-hidden rounded-xl border ${active ? "border-primary shadow-[var(--glow)]" : "border-line"}`}>
                <button disabled={!ok || busy === "p:" + p.name} onClick={() => applyProfile(p)} className="block w-full text-left disabled:opacity-50">
                  <div className="h-14" style={{ background: bg, opacity: Math.max(0.35, p.brightness / 100) }} />
                  <div className="bg-panel2/80 p-3">
                    <div className="flex items-center gap-2 truncate font-medium">{p.name}{active && <Check size={14} className="text-ok" />}</div>
                    <div className="truncate text-xs text-muted">{PROFILE_HINTS[p.name] ?? (p.kind === "software" ? EFFECTS.find((e) => e.id === p.effect)?.label ?? p.effect : p.kind === "static" ? t("Couleur fixe") : p.kind)}</div>
                  </div>
                </button>
                <div className="absolute right-1.5 top-1.5 hidden gap-1 group-hover:flex">
                  <button title={t("Modifier dans l'éditeur")} className="rounded-md bg-black/60 p-1" onClick={() => loadProfile(p)}><Pencil size={12} /></button>
                  <button title={t("Supprimer")} className="rounded-md bg-black/60 p-1" onClick={() => update((d) => { d.rgb.profiles = d.rgb.profiles.filter((x) => x.name !== p.name); })}><Trash2 size={12} /></button>
                </div>
              </div>
            );
          })}
        </div>
        {st && st.openrgb_profiles.length > 0 && (
          <div className="mt-4 flex flex-wrap items-center gap-2">
            <span className="text-xs text-muted">{t("Profils OpenRGB :")}</span>
            {st.openrgb_profiles.map((n) => (
              <Button key={n} small onClick={() => {
                const name = `OpenRGB : ${n}`;
                update((d) => {
                  if (!d.rgb.profiles.some((p) => p.name === name)) d.rgb.profiles.push({ name, kind: "openrgb", colors: [], effect: "", speed: 50, brightness: 100, devices: [], openrgb_profile: n });
                }).then(() => run("orp", () => call<string[]>("rgb_apply_profile", { name })));
              }}>{n}</Button>
            ))}
          </div>
        )}
      </Card>

      {/* 3. Custom effect */}
      <Card className="mb-[var(--gap)]" title={t("Créer mon éclairage")} icon={<Lightbulb size={16} />}>
        <div className="grid grid-cols-1 gap-6 xl:grid-cols-2">
          <div>
            <div className="mb-2 text-xs text-muted">{t("1. Choisissez un effet")}</div>
            <div className="grid grid-cols-5 gap-2">
              {EFFECTS.map((e) => (
                <button key={e.id} onClick={() => setEffect(e.id)} className={`rounded-xl border px-2 py-2.5 text-sm transition ${effect === e.id ? "border-primary bg-primary/15" : "border-line bg-panel2 hover:bg-white/10"}`}>{e.label}</button>
              ))}
            </div>
            <p className="mt-2 text-xs text-muted">{eff.hint}</p>
            <div className="mb-2 mt-4 text-xs text-muted">{t("2. Vos couleurs")}</div>
            <div className="flex flex-wrap items-center gap-2">
              {colors.map((c, i) => (
                <div key={i} className="relative">
                  <input type="color" value={c} onChange={(e) => setColors(colors.map((x, j) => (j === i ? e.target.value : x)))} />
                  {colors.length > 1 && <button className="absolute -right-1 -top-1 grid h-4 w-4 place-items-center rounded-full bg-black/70 text-[10px]" onClick={() => setColors(colors.filter((_, j) => j !== i))}>×</button>}
                </div>
              ))}
              {colors.length < 6 && <Button small kind="ghost" icon={<Plus size={13} />} onClick={() => setColors([...colors, "#ffffff"])} />}
            </div>
          </div>
          <div>
            <div className="mb-2 text-xs text-muted">{t("3. Réglages")}</div>
            <div className="space-y-3">
              {effect !== "static" && <Slider label={t("Vitesse")} value={speed} onChange={setSpeed} unit="%" />}
              <Slider label={t("Luminosité")} value={brightness} onChange={setBrightness} unit="%" />
            </div>
            <div className="mb-2 mt-4 text-xs text-muted">{t("Sur quels appareils ? (rien de coché = tous)")}</div>
            <div className="flex flex-wrap gap-2">
              {deviceNames.map((n) => (
                <button key={n} onClick={() => setDevices(devices.includes(n) ? devices.filter((x) => x !== n) : [...devices, n])} className={`rounded-lg border px-2.5 py-1 text-xs ${devices.includes(n) ? "border-primary bg-primary/15" : "border-line text-muted"}`}>{n}</button>
              ))}
            </div>
          </div>
        </div>
        <div className="mt-5 flex flex-wrap items-center gap-2 border-t border-line pt-4">
          <Button kind="primary" icon={<Play size={15} />} disabled={!ok} busy={busy === "apply"} onClick={apply}>{t("Essayer")}</Button>
          {st?.effect_running && <Button icon={<Square size={15} />} onClick={() => run("stop", () => call("rgb_stop"), () => t("Animation arrêtée (les LED gardent la dernière couleur)")).then(reload)}>{t("Arrêter l'animation")}</Button>}
          <div className="ml-auto flex gap-2">
            <input type="text" className="w-56" placeholder={t("Nom du profil")} value={newName} onChange={(e) => setNewName(e.target.value)} />
            <Button icon={<Save size={15} />} disabled={!newName.trim()} onClick={saveProfile}>{t("Enregistrer en profil")}</Button>
          </div>
        </div>
        {effect !== "static" && <p className="mt-2 text-xs text-muted">{t("Les animations tournent tant que MY CONTROL CENTER est ouvert.")}</p>}
      </Card>

      <OtherSoftware onChange={reload} />

      {/* 4. Per device (advanced) */}
      <Card
        title={t("Appareil par appareil")}
        icon={<Palette size={16} />}
        actions={<Toggle checked={showDevices} onChange={setShowDevices} label={t("Afficher")} />}
      >
        {!showDevices ? (
          <p className="text-sm text-muted">{t("Pour régler une couleur ou un mode intégré sur un seul appareil (clavier, souris, RAM, carte mère…).")}</p>
        ) : !st?.devices.length ? (
          <Empty title={ok ? t("OpenRGB ne signale aucun appareil") : t("Pas de connexion à OpenRGB")} icon={<AlertTriangle size={28} />} />
        ) : (
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {st.devices.map((d) => (
              <DeviceCard
                key={d.index}
                d={d}
                busy={busy === `d${d.index}`}
                onMode={(mode) => run(`d${d.index}`, () => call<string>("rgb_mode", { device: d.index, mode, colors, speed, brightness })).then(reload)}
                onColor={(color) => run(`d${d.index}`, () => call<string>("rgb_device_color", { device: d.index, color })).then(reload)}
              />
            ))}
          </div>
        )}
      </Card>
    </>
  );
}
