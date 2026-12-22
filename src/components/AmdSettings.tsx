// AMD Radeon settings (official ADLX SDK) explained in plain words.
// - <AmdLive/>: the global settings, applied immediately (same as AMD Software > Graphics).
// - <AmdGameOverrides/>: settings applied only while one game runs, then restored.
import { useEffect, useState } from "react";
import { Eraser, RefreshCw } from "lucide-react";
import { Button, Confirm, Notice, Toggle } from "./ui";
import { call, type AdlxSetting, type AdlxStatus, type AmdSet } from "../lib/api";
import { useAction, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

export const AMD_META: Record<string, { label: string; text: string; value?: string; value2?: string; unit?: string }> = {
  anti_lag: { label: "Anti-Lag", text: t("Réduit le délai entre votre souris ou manette et l'image. Idéal en jeu compétitif.") },
  boost: { label: "Radeon Boost", text: t("Baisse un peu la résolution seulement pendant les mouvements rapides : plus de FPS quand ça bouge."), value: t("Résolution minimale"), unit: " %" },
  chill: { label: "Radeon Chill", text: t("Baisse les FPS quand vous bougez peu : la carte chauffe et consomme moins."), value: t("FPS maximum"), value2: t("FPS minimum") },
  sharpening: { label: t("Netteté de l'image (RIS)"), text: t("Rend l'image plus nette, utile avec le FSR ou une résolution réduite."), value: t("Netteté"), unit: " %" },
  rsr: { label: "Radeon Super Resolution", text: t("Agrandit l'image d'un jeu lancé en plus basse résolution (plein écran) : plus de FPS."), value: t("Netteté"), unit: " %" },
  afmf: { label: "Fluid Motion Frames (AFMF)", text: t("Le pilote ajoute des images intermédiaires : plus de FPS affichés, un peu plus de latence. À couper si le jeu plante.") },
  frtc: { label: t("Limiteur de FPS"), text: t("Plafonne les FPS : moins de chaleur et de bruit, image plus régulière."), value: t("FPS cible"), unit: " FPS" },
  enhanced_sync: { label: "Enhanced Sync", text: t("Évite les déchirures de l'image avec moins de latence que la synchro verticale classique.") },
  vsync: { label: t("Synchro verticale"), text: t("Aligne les images sur l'écran : pas de déchirure, mais un peu plus de latence.") },
};
const ORDER = ["anti_lag", "afmf", "boost", "rsr", "sharpening", "frtc", "chill", "enhanced_sync", "vsync"];
const VSYNC = [t("Toujours désactivée"), t("Désactivée, sauf si le jeu la demande"), t("Activée, sauf si le jeu la refuse"), t("Toujours activée")];

/** Slider that only reports its value when released (one driver call, not fifty). */
function CommitSlider({ label, value, min, max, step, unit, onCommit, disabled }: { label: string; value: number; min: number; max: number; step: number; unit?: string; onCommit: (v: number) => void; disabled?: boolean }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  const commit = () => v !== value && onCommit(v);
  return (
    <div className={disabled ? "opacity-40" : ""}>
      <div className="mb-1 flex justify-between text-xs text-muted"><span>{label}</span><span className="text-fg">{v}{unit}</span></div>
      <input type="range" disabled={disabled} min={min} max={max} step={step || 1} value={v} onChange={(e) => setV(Number(e.target.value))} onMouseUp={commit} onKeyUp={commit} onTouchEnd={commit} />
    </div>
  );
}

function Row({ s, children, right }: { s: AdlxSetting; children?: React.ReactNode; right: React.ReactNode }) {
  const m = AMD_META[s.id];
  return (
    <div className={`rounded-xl border border-line bg-panel2/40 p-4 ${s.supported ? "" : "opacity-50"}`}>
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="font-medium">{m?.label ?? s.id}</div>
          <p className="mt-0.5 text-xs leading-relaxed text-muted">{s.supported ? m?.text : t("Non disponible sur ce GPU / pilote.")}</p>
        </div>
        <div className="shrink-0">{right}</div>
      </div>
      {children && <div className="mt-3 space-y-3">{children}</div>}
    </div>
  );
}

export function useAdlx() {
  return useLoad(() => call<AdlxStatus>("adlx_status"), []);
}

/** Global settings, applied right away. */
export function AmdLive() {
  const [st, loading, , reload] = useAdlx();
  const { run, busy } = useAction();
  const [list, setList] = useState<AdlxSetting[]>([]);
  useEffect(() => setList(st?.settings ?? []), [st]);
  if (!st) return <p className="text-sm text-muted">{t("Lecture des réglages AMD…")}</p>;
  if (!st.available) return <Notice kind="warn" title={t("Réglages AMD indisponibles")}>{st.error}</Notice>;

  const set = (id: string, field: string, value: number) =>
    run("a:" + id, () => call<AdlxSetting>("adlx_set", { id, field, value }), () => undefined).then((r) => {
      if (r) setList((l) => l.map((x) => (x.id === id ? r : x)));
      else reload();
    });

  const sorted = ORDER.map((id) => list.find((s) => s.id === id)).filter(Boolean) as AdlxSetting[];
  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs text-muted">
        <span>{t("Réglages globaux de {0} — appliqués tout de suite, comme dans AMD Software (Graphiques). SDK ADLX {1}.", st.gpu, st.version)}</span>
        <div className="flex gap-2">
          <Confirm text={t("Vider le cache de shaders AMD ? Les jeux le reconstruisent au prochain lancement (premier chargement plus long). Utile après des plantages.")} onConfirm={() => run("shader", () => call<string>("adlx_reset_shader_cache"))}>
            {(o) => <Button small kind="ghost" icon={<Eraser size={13} />} busy={busy === "shader"} onClick={o}>{t("Vider le cache de shaders")}</Button>}
          </Confirm>
          <Button small kind="ghost" icon={<RefreshCw size={13} />} busy={loading} onClick={reload}>{t("Relire")}</Button>
        </div>
      </div>
      <div className="grid grid-cols-1 gap-3 lg:grid-cols-2 2xl:grid-cols-3">
        {sorted.map((s) => {
          const m = AMD_META[s.id] ?? { label: s.id, text: "" };
          const b = busy === "a:" + s.id;
          if (s.id === "vsync")
            return (
              <Row key={s.id} s={s} right={null}>
                <select disabled={!s.supported || b} value={s.value ?? 1} onChange={(e) => set("vsync", "value", Number(e.target.value))}>
                  {VSYNC.map((t, i) => <option key={i} value={i}>{t}</option>)}
                </select>
              </Row>
            );
          return (
            <Row key={s.id} s={s} right={<Toggle name={m.label} checked={s.enabled} disabled={!s.supported || b} onChange={(v) => set(s.id, "enabled", v ? 1 : 0)} />}>
              {s.supported && s.enabled && s.id === "anti_lag" && s.value != null && (
                <select value={s.value} onChange={(e) => set("anti_lag", "value", Number(e.target.value))}>
                  <option value={0}>{t("Anti-Lag")}</option>
                  <option value={1}>{t("Anti-Lag 2 (jeux compatibles)")}</option>
                </select>
              )}
              {s.supported && s.enabled && m.value && s.value != null && (
                <CommitSlider label={m.value} value={s.value} min={s.min} max={s.max} step={s.step} unit={m.unit} disabled={b} onCommit={(v) => set(s.id, "value", v)} />
              )}
              {s.supported && s.enabled && m.value2 && s.value2 != null && (
                <CommitSlider label={m.value2} value={s.value2} min={s.min} max={s.max} step={s.step} disabled={b} onCommit={(v) => set(s.id, "value2", v)} />
              )}
            </Row>
          );
        })}
      </div>
      <p className="mt-3 text-xs text-muted">{t("Certaines options s'excluent (ex. Chill, Boost et Anti-Lag) : le pilote refuse ou en coupe une autre, et la carte affiche alors l'état réel.")}</p>
    </div>
  );
}

/** Per-game overrides: "global" (unchanged) / on / off + values. */
export function AmdGameOverrides({ value, onChange }: { value: AmdSet[]; onChange: (v: AmdSet[]) => void }) {
  const [st] = useAdlx();
  if (!st) return <p className="text-sm text-muted">{t("Lecture des réglages AMD…")}</p>;
  if (!st.available) return <Notice kind="warn" title={t("Réglages AMD indisponibles")}>{st.error}</Notice>;
  const get = (id: string, field: string) => value.find((x) => x.id === id && x.field === field)?.value;
  const put = (id: string, field: string, v: number | undefined) => {
    const rest = value.filter((x) => !(x.id === id && x.field === field));
    onChange(v === undefined ? rest : [...rest, { id, field, value: v }]);
  };
  const setState = (s: AdlxSetting, mode: string) => {
    let rest = value.filter((x) => x.id !== s.id);
    if (mode === "on") {
      rest = [...rest, { id: s.id, field: "enabled", value: 1 }];
      if (s.value != null && AMD_META[s.id]?.value) rest.push({ id: s.id, field: "value", value: s.value });
      if (s.value2 != null && AMD_META[s.id]?.value2) rest.push({ id: s.id, field: "value2", value: s.value2 });
    }
    if (mode === "off") rest = [...rest, { id: s.id, field: "enabled", value: 0 }];
    onChange(rest);
  };
  const sorted = ORDER.filter((id) => id !== "vsync").map((id) => st.settings.find((s) => s.id === id)).filter((s): s is AdlxSetting => !!s && s.supported);
  return (
    <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
      {sorted.map((s) => {
        const m = AMD_META[s.id];
        const en = get(s.id, "enabled");
        const mode = en === undefined ? "global" : en ? "on" : "off";
        return (
          <Row
            key={s.id}
            s={s}
            right={
              <div className="flex overflow-hidden rounded-lg border border-line text-xs">
                {[["global", `Global (${s.enabled ? t("activé") : t("désactivé")})`], ["on", t("Activé")], ["off", t("Désactivé")]].map(([k, t]) => (
                  <button key={k} aria-pressed={mode === k} onClick={() => setState(s, k)} className={`px-2.5 py-1.5 ${mode === k ? "bg-primary/25 text-fg" : "text-muted hover:bg-white/5"}`}>{t}</button>
                ))}
              </div>
            }
          >
            {mode === "on" && m?.value && (
              <CommitSlider label={m.value} value={get(s.id, "value") ?? s.value ?? s.min} min={s.min} max={s.max} step={s.step} unit={m.unit} onCommit={(v) => put(s.id, "value", v)} />
            )}
            {mode === "on" && m?.value2 && (
              <CommitSlider label={m.value2} value={get(s.id, "value2") ?? s.value2 ?? s.min} min={s.min} max={s.max} step={s.step} onCommit={(v) => put(s.id, "value2", v)} />
            )}
          </Row>
        );
      })}
    </div>
  );
}
