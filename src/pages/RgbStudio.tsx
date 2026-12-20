import { useState } from "react";
import { AlertTriangle, Lightbulb, Palette, Play, Plus, Power, RefreshCw, Save, Square, Trash2 } from "lucide-react";
import { Button, Card, Confirm, Empty, Field, Notice, PageHeader, Slider, StatusBadge, Toggle } from "../components/ui";
import { call, type RgbDevice, type RgbProfile, type RgbStatus, type RgbVendor } from "../lib/api";
import { useAction, useConfig, useLoad } from "../lib/store";

const EFFECTS: { id: string; label: string; note?: string; disabled?: boolean }[] = [
  { id: "static", label: "Static" },
  { id: "breathing", label: "Breathing" },
  { id: "rainbow", label: "Rainbow" },
  { id: "wave", label: "Wave" },
  { id: "cycle", label: "Color Cycle" },
  { id: "reactive", label: "Reactive", disabled: true, note: "Réaction aux touches : nécessite d'écouter le clavier globalement, non implémenté. Le mode matériel « Reactive » de la souris Razer reste disponible par appareil." },
];

const hex = (c: { r: number; g: number; b: number }) => `#${[c.r, c.g, c.b].map((x) => x.toString(16).padStart(2, "0")).join("")}`;

function DeviceCard({ d, onMode, onColor, busy }: { d: RgbDevice; onMode: (mode: string) => void; onColor: (c: string) => void; busy: boolean }) {
  const active = d.modes[d.active_mode]?.name ?? "?";
  const [color, setColor] = useState(d.colors[0] ? hex(d.colors[0]) : "#ffffff");
  return (
    <div className="rounded-xl border border-line bg-panel2/50 p-4">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate font-medium" title={d.name}>{d.name}</div>
          <div className="text-xs text-muted">{d.type_name} · {d.vendor} · {d.colors.length} LED · {d.zones.length} zone(s)</div>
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
          <option value="">Mode matériel…</option>
          {d.modes.map((m) => <option key={m.index} value={m.name}>{m.name}</option>)}
        </select>
        <input type="color" value={color} onChange={(e) => setColor(e.target.value)} />
        <Button small busy={busy} onClick={() => onColor(color)}>Couleur</Button>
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
      title="Autres logiciels RGB"
      icon={<AlertTriangle size={16} />}
      actions={<Button small kind="ghost" icon={<RefreshCw size={13} />} busy={loading} onClick={reload}>Actualiser</Button>}
    >
      <p className="mb-3 text-xs text-muted">
        Deux logiciels qui pilotent le même appareil se battent pour les couleurs (clignotements, réglages écrasés). Choisissez ceux que MY CONTROL CENTER peut arrêter.
        Rien n'est désinstallé ni désactivé : leurs services gardent leur démarrage normal et reviennent de toute façon au prochain démarrage de Windows.
      </p>
      <div className="grid grid-cols-1 gap-2 lg:grid-cols-2 2xl:grid-cols-3">
        {present.map((v) => (
          <label key={v.id} className={`flex cursor-pointer gap-3 rounded-xl border p-3 ${sw.selected.includes(v.id) ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
            <input type="checkbox" className="mt-1" checked={sw.selected.includes(v.id)} onChange={(e) => toggle(v.id, e.target.checked)} />
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{v.label}</span>
                {v.running ? <StatusBadge status="partial">En cours</StatusBadge> : v.stopped_by_app ? <StatusBadge status="off">Arrêté par MCC</StatusBadge> : <StatusBadge status="off">Arrêté</StatusBadge>}
              </div>
              {v.running && (
                <div className="mt-0.5 text-[11px] text-muted">
                  {[v.processes.length ? `programmes : ${v.processes.join(", ")}` : "", v.services.length ? `services : ${v.services.join(", ")}` : ""].filter(Boolean).join(" · ")}
                </div>
              )}
              {v.warning && <div className="mt-1 text-[11px] text-amber-200/80">{v.warning}</div>}
            </div>
          </label>
        ))}
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-x-6 gap-y-3">
        <Toggle checked={sw.stop_before_apply} onChange={(v) => update((d) => { d.rgb.software.stop_before_apply = v; })} label="Arrêter automatiquement ceux cochés avant d'appliquer un effet ou un profil" />
        <Toggle checked={sw.restart_on_exit} onChange={(v) => update((d) => { d.rgb.software.restart_on_exit = v; })} label="Les relancer quand je ferme MY CONTROL CENTER" />
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-2">
        <Confirm
          kind="primary"
          text={`Arrêter maintenant : ${selectedRunning.map((v) => v.label).join(", ")} ?${adminNeeded ? " Windows va demander l'autorisation administrateur pour arrêter leurs services." : ""}`}
          onConfirm={() => run("swstop", () => call<string[]>("rgbsoft_stop", { ids: [] }), (r) => r.join(" · ")).then(done)}
        >
          {(o) => <Button kind="primary" icon={<Square size={14} />} busy={busy === "swstop"} disabled={!selectedRunning.length} onClick={o}>Arrêter la sélection{selectedRunning.length ? ` (${selectedRunning.length})` : ""}</Button>}
        </Confirm>
        <Button icon={<Play size={14} />} busy={busy === "swrestart"} disabled={!stoppedByApp.length} onClick={() => run("swrestart", () => call<string[]>("rgbsoft_restart"), (r) => r.join(" · ")).then(done)}>
          Relancer ce que j'ai arrêté{stoppedByApp.length ? ` (${stoppedByApp.length})` : ""}
        </Button>
        <span className="text-xs text-muted">
          {running.length ? `${running.length} en cours sur ce PC` : "Aucun ne tourne actuellement"}
          {!selected.length && " · cochez ceux à arrêter"}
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

  if (!cfg) return null;
  const deviceNames = [...new Set(st?.devices.map((d) => d.name) ?? [])];
  const eff = EFFECTS.find((e) => e.id === effect)!;

  const apply = () =>
    run("apply", () => call<string[]>("rgb_effect", { effect, colors, speed, brightness, devices }), (r) => r.join(" · "));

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

  return (
    <>
      <PageHeader
        title="RGB Studio"
        subtitle="Moteur OpenRGB (SDK réseau)"
        icon={<Palette />}
        actions={
          <>
            <Button icon={<RefreshCw size={15} />} busy={loading} onClick={reload}>Actualiser</Button>
            {!st?.openrgb_running && <Button kind="primary" icon={<Play size={15} />} busy={busy === "start"} onClick={() => run("start", () => call<string>("rgb_start_openrgb")).then(() => setTimeout(reload, 3000))}>Lancer OpenRGB</Button>}
          </>
        }
      />

      <div className="mb-[var(--gap)] flex flex-wrap items-center gap-2">
        {st && (st.connected ? <StatusBadge status="ok">Connecté — protocole {st.protocol}</StatusBadge> : <StatusBadge status={st.openrgb_running ? "error" : "missing"}>{st.openrgb_running ? "OpenRGB lancé mais SDK injoignable" : "OpenRGB non lancé"}</StatusBadge>)}
        {st?.connected && <StatusBadge status="ok">{st.devices.length} appareils</StatusBadge>}
        {st?.effect_running && <StatusBadge status="experimental">Effet logiciel actif : {st.effect_running}</StatusBadge>}
      </div>

      {st && !st.connected && (
        <div className="mb-[var(--gap)]"><Notice kind="warn" title="OpenRGB indisponible">{st.error}. Lancez OpenRGB avec le serveur SDK (onglet SDK Server &gt; Start Server, ou le bouton ci-dessus).</Notice></div>
      )}
      <OtherSoftware onChange={reload} />

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-5" title="Effets" icon={<Lightbulb size={16} />}>
          <div className="mb-4 grid grid-cols-3 gap-2">
            {EFFECTS.map((e) => (
              <button
                key={e.id}
                disabled={e.disabled}
                onClick={() => setEffect(e.id)}
                className={`rounded-xl border px-3 py-2.5 text-sm transition disabled:cursor-not-allowed disabled:opacity-40 ${effect === e.id ? "border-primary bg-primary/15" : "border-line bg-panel2 hover:bg-white/10"}`}
              >
                {e.label}
              </button>
            ))}
          </div>
          {eff.note && <div className="mb-3"><Notice kind="info">{eff.note}</Notice></div>}
          <Field label="Couleurs">
            <div className="flex flex-wrap items-center gap-2">
              {colors.map((c, i) => (
                <div key={i} className="relative">
                  <input type="color" value={c} onChange={(e) => setColors(colors.map((x, j) => (j === i ? e.target.value : x)))} />
                  {colors.length > 1 && <button className="absolute -right-1 -top-1 grid h-4 w-4 place-items-center rounded-full bg-black/70 text-[10px]" onClick={() => setColors(colors.filter((_, j) => j !== i))}>×</button>}
                </div>
              ))}
              {colors.length < 6 && <Button small kind="ghost" icon={<Plus size={13} />} onClick={() => setColors([...colors, "#ffffff"])} />}
            </div>
          </Field>
          <div className="mt-4 space-y-3">
            {effect !== "static" && <Slider label="Vitesse" value={speed} onChange={setSpeed} unit="%" />}
            <Slider label="Luminosité" value={brightness} onChange={setBrightness} unit="%" />
          </div>
          <div className="mt-4">
            <Field label="Appareils (aucun coché = tous)">
              <div className="flex flex-wrap gap-2">
                {deviceNames.map((n) => (
                  <button key={n} onClick={() => setDevices(devices.includes(n) ? devices.filter((x) => x !== n) : [...devices, n])} className={`rounded-lg border px-2.5 py-1 text-xs ${devices.includes(n) ? "border-primary bg-primary/15" : "border-line text-muted"}`}>{n}</button>
                ))}
              </div>
            </Field>
          </div>
          <div className="mt-5 flex flex-wrap gap-2">
            <Button kind="primary" icon={<Play size={15} />} disabled={!st?.connected || eff.disabled} busy={busy === "apply"} onClick={apply}>Appliquer</Button>
            <Button icon={<Square size={15} />} onClick={() => run("stop", () => call("rgb_stop"), () => "Effet arrêté").then(reload)}>Arrêter l'effet</Button>
            <Button kind="danger" icon={<Power size={15} />} disabled={!st?.connected} onClick={() => run("off", () => call<string[]>("rgb_effect", { effect: "static", colors: ["#000000"], speed: 0, brightness: 0, devices }), () => "Éclairage éteint")}>Éteindre</Button>
          </div>
          <p className="mt-3 text-xs text-muted">Les effets animés sont calculés par l'application (≈30 images/s) sur les appareils en mode « Direct » ; les autres reçoivent leur mode matériel le plus proche. Ils s'arrêtent si l'application est fermée.</p>
        </Card>

        <Card className="col-span-12 xl:col-span-7" title="Profils" icon={<Save size={16} />}>
          <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
            {cfg.rgb.profiles.map((p) => (
              <div key={p.name} className={`flex items-center justify-between gap-2 rounded-xl border p-3 ${cfg.rgb.active_profile === p.name ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
                <button className="min-w-0 text-left" onClick={() => loadProfile(p)} title="Charger dans l'éditeur">
                  <div className="truncate font-medium">{p.name}</div>
                  <div className="flex items-center gap-1.5 text-xs text-muted">
                    {p.colors.map((c, i) => <span key={i} className="inline-block h-3 w-3 rounded-full" style={{ background: c }} />)}
                    <span>{p.kind === "software" ? p.effect : p.kind}{p.devices.length ? ` · ${p.devices.length} app.` : ""}</span>
                  </div>
                </button>
                <div className="flex shrink-0 gap-1">
                  <Button small kind="primary" busy={busy === "p:" + p.name} disabled={!st?.connected} onClick={() => run("p:" + p.name, () => call<string[]>("rgb_apply_profile", { name: p.name }), (r) => `${p.name} : ${r.length} appareil(s)`)}>Appliquer</Button>
                  <Button small kind="ghost" icon={<Trash2 size={13} />} onClick={() => update((d) => { d.rgb.profiles = d.rgb.profiles.filter((x) => x.name !== p.name); })} />
                </div>
              </div>
            ))}
          </div>
          <div className="mt-4 flex gap-2">
            <input type="text" className="flex-1" placeholder="Nom du nouveau profil (réglages de l'éditeur)" value={newName} onChange={(e) => setNewName(e.target.value)} />
            <Button icon={<Save size={15} />} disabled={!newName.trim()} onClick={saveProfile}>Enregistrer</Button>
          </div>
          {st && st.openrgb_profiles.length > 0 && (
            <div className="mt-4">
              <div className="mb-2 text-xs text-muted">Profils enregistrés dans OpenRGB</div>
              <div className="flex flex-wrap gap-2">
                {st.openrgb_profiles.map((n) => (
                  <Button key={n} small onClick={() => {
                    const name = `OpenRGB : ${n}`;
                    update((d) => {
                      if (!d.rgb.profiles.some((p) => p.name === name)) d.rgb.profiles.push({ name, kind: "openrgb", colors: [], effect: "", speed: 50, brightness: 100, devices: [], openrgb_profile: n });
                    }).then(() => run("orp", () => call<string[]>("rgb_apply_profile", { name })));
                  }}>{n}</Button>
                ))}
              </div>
            </div>
          )}
          <p className="mt-3 text-xs text-muted">Profils par jeu : Automation Center &gt; règle « au lancement d'un jeu » &gt; action « Profil RGB ».</p>
        </Card>

        <Card className="col-span-12" title="Appareils détectés" icon={<Palette size={16} />}>
          {!st?.devices.length ? (
            <Empty title={st?.connected ? "OpenRGB ne signale aucun appareil" : "Pas de connexion à OpenRGB"} icon={<AlertTriangle size={28} />} />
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
      </div>
    </>
  );
}
