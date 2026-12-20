// Gaming Hub > Overlay: in-game statistics and keyboard / mouse display (native windows, see overlay.rs).
import { Keyboard, Monitor, MousePointer2, Palette } from "lucide-react";
import { INPUT_THEMES, InputPreview, STATS_THEMES, StatsPreview } from "../components/OverlayThemes";
import { Card, Field, Slider, Toggle } from "../components/ui";
import type { AppConfig, InputOverlayCfg, OverlayCfg } from "../lib/api";
import { useConfig, useGpuVendor } from "../lib/store";

const ITEMS: { id: string; label: string }[] = [
  { id: "fps", label: "FPS" },
  { id: "frametime", label: "Temps d'image (ms)" },
  { id: "gpu_load", label: "Charge GPU" },
  { id: "gpu_temp", label: "Température GPU" },
  { id: "gpu_hotspot", label: "Hotspot GPU" },
  { id: "gpu_power", label: "Consommation GPU" },
  { id: "clock", label: "Fréquence GPU" },
  { id: "vram", label: "Mémoire vidéo" },
  { id: "cpu_load", label: "Charge CPU" },
  { id: "cpu_temp", label: "Température CPU" },
  { id: "ram", label: "RAM" },
  { id: "time", label: "Heure" },
];

const POSITIONS: { id: string; label: string }[] = [
  { id: "top_left", label: "Haut gauche" },
  { id: "top_center", label: "Haut centre" },
  { id: "top_right", label: "Haut droite" },
  { id: "bottom_left", label: "Bas gauche" },
  { id: "bottom_center", label: "Bas centre" },
  { id: "bottom_right", label: "Bas droite" },
];

function PositionPicker({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <div className="grid w-44 grid-cols-3 gap-1 rounded-lg border border-line bg-panel2/40 p-1.5">
      {POSITIONS.map((p) => (
        <button key={p.id} title={p.label} onClick={() => onChange(p.id)} className={`h-7 rounded ${value === p.id ? "bg-primary" : "bg-white/5 hover:bg-white/15"}`} />
      ))}
    </div>
  );
}

function Color({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return <input type="color" value={value} onChange={(e) => onChange(e.target.value.toUpperCase())} className="h-8 w-14 cursor-pointer rounded border border-line bg-transparent" />;
}

export default function OverlaySettings() {
  const { cfg, update } = useConfig();
  const vendor = useGpuVendor();
  if (!cfg) return null;
  const o = cfg.overlay;
  const io = cfg.input_overlay;
  // any manual change turns the theme into "Personnalisé"; enabling / disabling keeps it
  const setO = (fn: (o: OverlayCfg) => void, keep = false) => update((d: AppConfig) => { fn(d.overlay); if (!keep) d.overlay.theme = "custom"; });
  const setI = (fn: (o: InputOverlayCfg) => void, keep = false) => update((d: AppConfig) => { fn(d.input_overlay); if (!keep) d.input_overlay.theme = "custom"; });
  const FONTS = ["Segoe UI", "Bahnschrift", "Consolas", "Verdana", "Arial Black", "Impact", "Trebuchet MS"];
  const toggleItem = (id: string) =>
    setO((x) => {
      x.items = x.items.includes(id) ? x.items.filter((i) => i !== id) : ITEMS.map((i) => i.id).filter((i) => i === id || x.items.includes(i));
    });

  return (
    <div className="space-y-[var(--gap)]">
      <div className="rounded-xl border border-line bg-panel2/40 p-3 text-sm text-muted">
        Fenêtres Windows natives dessinées par MY CONTROL CENTER : rien n'est injecté dans les jeux (aucun risque avec les anti-triche), les clics passent à travers, mémoire utilisée quasi nulle (quelques centaines de Ko). Visible dans les jeux en <b className="text-fg">plein écran fenêtré / sans bordure</b> ; un jeu en plein écran exclusif le cache, comme tous les overlays externes. Raccourcis : <b className="text-fg">Ctrl+Maj+F10</b> affiche / masque les statistiques, <b className="text-fg">Ctrl+Maj+F11</b> le clavier.
      </div>

      <Card title="Overlay de statistiques" icon={<Monitor size={16} />} actions={<Toggle checked={o.enabled} onChange={(v) => setO((x) => { x.enabled = v; }, true)} />}>
        <Gallery
          current={o.theme}
          items={STATS_THEMES.map((t) => ({ id: t.id, label: t.label, hint: t.hint, preview: <StatsPreview c={{ ...o, ...t.set }} /> }))}
          onPick={(id) => { const t = STATS_THEMES.find((x) => x.id === id)!; setO((x) => { Object.assign(x, t.set); x.theme = id; }, true); }}
        />
        <div className="grid gap-5 lg:grid-cols-2">
          <div>
            <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted">Valeurs affichées (dans l'ordre)</div>
            <div className="grid grid-cols-2 gap-1.5">
              {ITEMS.map((it) => (
                <label key={it.id} className="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1 text-sm hover:bg-white/5">
                  <input type="checkbox" checked={o.items.includes(it.id)} onChange={() => toggleItem(it.id)} />
                  {it.label}
                </label>
              ))}
            </div>
            {vendor !== "amd" && (o.items.includes("fps") || o.items.includes("frametime")) && (
              <p className="mt-2 text-xs text-amber-300">Les FPS sont fournis par le pilote AMD : avec votre carte ils s'affichent « n/d ».</p>
            )}
            <div className="mt-4 space-y-2">
              <Toggle checked={o.only_in_game} onChange={(v) => setO((x) => { x.only_in_game = v; })} label="Seulement pendant un jeu (détecté par le Gaming Hub ou PS Remote Play)" />
              <Toggle checked={o.alert_colors} onChange={(v) => setO((x) => { x.alert_colors = v; })} label="Couleur d'alerte quand une température est élevée" />
              <Toggle checked={o.background} onChange={(v) => setO((x) => { x.background = v; })} label="Fond sombre (sinon texte détouré)" />
              <Toggle checked={o.border} onChange={(v) => setO((x) => { x.border = v; })} label="Cadre coloré autour du fond" />
            </div>
          </div>
          <div className="space-y-4">
            <Field label="Position">
              <div className="flex items-start gap-4">
                <PositionPicker value={o.position} onChange={(v) => setO((x) => { x.position = v; })} />
                <div className="flex-1 space-y-2">
                  <Slider label="Décalage horizontal" value={o.offset_x} min={0} max={400} unit=" px" onChange={(v) => setO((x) => { x.offset_x = v; })} />
                  <Slider label="Décalage vertical" value={o.offset_y} min={0} max={400} unit=" px" onChange={(v) => setO((x) => { x.offset_y = v; })} />
                </div>
              </div>
            </Field>
            <Field label="Disposition">
              <select value={o.layout} onChange={(e) => setO((x) => { x.layout = e.target.value; })}>
                <option value="vertical">Une valeur par ligne</option>
                <option value="horizontal">Tout sur une ligne</option>
              </select>
            </Field>
            <div className="flex flex-wrap gap-5">
              <Field label="Valeurs"><Color value={o.color} onChange={(v) => setO((x) => { x.color = v; })} /></Field>
              <Field label="Libellés"><Color value={o.label_color} onChange={(v) => setO((x) => { x.label_color = v; })} /></Field>
              <Field label="Police">
                <select value={o.font} onChange={(e) => setO((x) => { x.font = e.target.value; })}>{FONTS.map((f) => <option key={f} value={f}>{f}</option>)}</select>
              </Field>
              <Field label="Effet RGB">
                <select value={o.rgb_mode} onChange={(e) => setO((x) => { x.rgb_mode = e.target.value; })}>
                  <option value="off">Aucun</option>
                  <option value="labels">Libellés arc-en-ciel</option>
                  <option value="all">Tout en arc-en-ciel</option>
                </select>
              </Field>
            </div>
            <Slider label="Taille du texte" value={o.font_size} min={10} max={32} unit=" px" onChange={(v) => setO((x) => { x.font_size = v; })} />
            <Slider label="Opacité" value={o.opacity} min={20} max={100} unit=" %" onChange={(v) => setO((x) => { x.opacity = v; })} />
          </div>
        </div>
      </Card>

      <Card title="Overlay clavier / souris" icon={<Keyboard size={16} />} actions={<Toggle checked={io.enabled} onChange={(v) => setI((x) => { x.enabled = v; }, true)} />}>
        <p className="mb-4 text-xs text-muted">Pour les streams et tutos : les touches s'allument quand vous appuyez. Les touches sont seulement lues pour l'affichage : rien n'est enregistré ni envoyé.</p>
        <Gallery
          current={io.theme}
          items={INPUT_THEMES.map((t) => ({ id: t.id, label: t.label, hint: t.hint, preview: <InputPreview c={{ ...io, ...t.set }} /> }))}
          onPick={(id) => { const t = INPUT_THEMES.find((x) => x.id === id)!; setI((x) => { Object.assign(x, t.set); x.theme = id; }, true); }}
        />
        <div className="grid gap-5 lg:grid-cols-2">
          <div className="space-y-4">
            <Field label="Clavier">
              <div className="grid grid-cols-2 gap-1.5">
                {[
                  { id: "movement", label: "Déplacements (ZQSD)" },
                  { id: "60", label: "Clavier 60 %" },
                  { id: "tkl", label: "Sans pavé (TKL)" },
                  { id: "full", label: "Complet 100 %" },
                ].map((l) => (
                  <button key={l.id} onClick={() => setI((x) => { x.layout = l.id; })} className={`rounded-lg border px-3 py-2 text-sm ${io.layout === l.id ? "border-primary bg-primary/15" : "border-line hover:bg-white/5"}`}>{l.label}</button>
                ))}
              </div>
            </Field>
            <Field label="Format" hint="Les lettres suivent la disposition Windows (AZERTY, QWERTY…).">
              <select value={io.iso ? "iso" : "ansi"} onChange={(e) => setI((x) => { x.iso = e.target.value === "iso"; })}>
                <option value="iso">ISO (Europe : touche &lt; à gauche du W, grande touche Entrée)</option>
                <option value="ansi">ANSI (États-Unis)</option>
              </select>
            </Field>
            <div className="space-y-2">
              <Toggle checked={io.show_keyboard} onChange={(v) => setI((x) => { x.show_keyboard = v; })} label="Afficher le clavier" />
              <Toggle checked={io.show_mouse} onChange={(v) => setI((x) => { x.show_mouse = v; })} label={<span className="inline-flex items-center gap-1.5"><MousePointer2 size={13} />Afficher la souris (clics, molette, boutons latéraux)</span>} />
            </div>
          </div>
          <div className="space-y-4">
            <Field label="Position">
              <div className="flex items-start gap-4">
                <PositionPicker value={io.position} onChange={(v) => setI((x) => { x.position = v; })} />
                <div className="flex-1 space-y-2">
                  <Slider label="Décalage horizontal" value={io.offset_x} min={0} max={600} unit=" px" onChange={(v) => setI((x) => { x.offset_x = v; })} />
                  <Slider label="Décalage vertical" value={io.offset_y} min={0} max={600} unit=" px" onChange={(v) => setI((x) => { x.offset_y = v; })} />
                </div>
              </div>
            </Field>
            <div className="flex flex-wrap gap-5">
              <Field label="Touches"><Color value={io.key_color} onChange={(v) => setI((x) => { x.key_color = v; })} /></Field>
              <Field label="Touche appuyée"><Color value={io.pressed_color} onChange={(v) => setI((x) => { x.pressed_color = v; })} /></Field>
              <Field label="Texte"><Color value={io.text_color} onChange={(v) => setI((x) => { x.text_color = v; })} /></Field>
              <Field label="Police">
                <select value={io.font} onChange={(e) => setI((x) => { x.font = e.target.value; })}>{FONTS.map((f) => <option key={f} value={f}>{f}</option>)}</select>
              </Field>
              <Field label="Effet RGB">
                <select value={io.rgb_mode} onChange={(e) => setI((x) => { x.rgb_mode = e.target.value; })}>
                  <option value="off">Aucun</option>
                  <option value="pressed">Touches appuyées en couleur</option>
                  <option value="wave">Vague sur tout le clavier</option>
                </select>
              </Field>
            </div>
            <div className="space-y-2">
              <Toggle checked={io.outline} onChange={(v) => setI((x) => { x.outline = v; })} label="Touches en contour (remplies seulement à l'appui)" />
              <Toggle checked={io.rounded} onChange={(v) => setI((x) => { x.rounded = v; })} label="Coins arrondis" />
            </div>
            <Slider label="Traînée après relâchement" value={io.fade_ms} min={0} max={1000} step={50} unit=" ms" onChange={(v) => setI((x) => { x.fade_ms = v; })} />
            <Slider label="Taille" value={io.scale} min={50} max={200} unit=" %" onChange={(v) => setI((x) => { x.scale = v; })} />
            <Slider label="Opacité" value={io.opacity} min={20} max={100} unit=" %" onChange={(v) => setI((x) => { x.opacity = v; })} />
          </div>
        </div>
      </Card>
    </div>
  );
}

function Gallery({ items, current, onPick }: { items: { id: string; label: string; hint: string; preview: React.ReactNode }[]; current: string; onPick: (id: string) => void }) {
  return (
    <div className="mb-5">
      <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted">
        <Palette size={12} />Thèmes {current === "custom" && <span className="normal-case tracking-normal">· personnalisé</span>}
      </div>
      <div className="grid grid-cols-2 gap-2 md:grid-cols-3 xl:grid-cols-5">
        {items.map((t) => (
          <button key={t.id} onClick={() => onPick(t.id)} title={t.hint} className={`rounded-xl border p-1.5 text-left transition ${current === t.id ? "border-primary bg-primary/10" : "border-line hover:border-white/30"}`}>
            {t.preview}
            <div className="px-1 pt-1.5 text-sm font-medium">{t.label}</div>
            <div className="truncate px-1 text-[11px] text-muted">{t.hint}</div>
          </button>
        ))}
      </div>
    </div>
  );
}
