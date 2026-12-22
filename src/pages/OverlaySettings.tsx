// Gaming Hub > Overlay: in-game statistics and keyboard / mouse display (native windows, see overlay.rs).
import { Keyboard, Monitor, MousePointer2, Palette } from "lucide-react";
import { INPUT_THEMES, InputPreview, STATS_THEMES, StatsPreview } from "../components/OverlayThemes";
import { MyThemes, styleOf } from "../components/MyThemes";
import type { SavedTheme } from "../lib/api";
import { Card, Field, Slider, Toggle } from "../components/ui";
import type { AppConfig, InputOverlayCfg, OverlayCfg } from "../lib/api";
import { useConfig, useGpuVendor } from "../lib/store";
import { t } from "../lib/i18n";

const ITEMS: { id: string; label: string }[] = [
  { id: "fps", label: "FPS" },
  { id: "frametime", label: t("Temps d'image (ms)") },
  { id: "gpu_load", label: t("Charge GPU") },
  { id: "gpu_temp", label: t("Température GPU") },
  { id: "gpu_hotspot", label: t("Hotspot GPU") },
  { id: "gpu_power", label: t("Consommation GPU") },
  { id: "clock", label: t("Fréquence GPU") },
  { id: "vram", label: t("Mémoire vidéo") },
  { id: "cpu_load", label: t("Charge CPU") },
  { id: "cpu_temp", label: t("Température CPU") },
  { id: "ram", label: "RAM" },
  { id: "time", label: t("Heure") },
];

const POSITIONS: { id: string; label: string }[] = [
  { id: "top_left", label: t("Haut gauche") },
  { id: "top_center", label: t("Haut centre") },
  { id: "top_right", label: t("Haut droite") },
  { id: "bottom_left", label: t("Bas gauche") },
  { id: "bottom_center", label: t("Bas centre") },
  { id: "bottom_right", label: t("Bas droite") },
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
  type Kind = "stats" | "input";
  const target = (d: AppConfig, k: Kind) => (k === "stats" ? d.overlay : d.input_overlay) as unknown as Record<string, unknown>;
  const themeProps = (k: Kind) => ({
    kind: k,
    themes: cfg.overlay_themes ?? [],
    current: k === "stats" ? o.theme : io.theme,
    preview: (t: SavedTheme) => (k === "stats" ? <StatsPreview c={{ ...o, ...(t.data as Partial<OverlayCfg>) }} /> : <InputPreview c={{ ...io, ...(t.data as Partial<InputOverlayCfg>) }} />),
    onSave: (name: string) => update((d) => {
      const id = `t${Date.now()}`;
      d.overlay_themes = [...(d.overlay_themes ?? []), { id, name, kind: k, author: "", created: Date.now(), data: styleOf(k, k === "stats" ? d.overlay : d.input_overlay) }];
      target(d, k).theme = id;
    }),
    onApply: (t: SavedTheme) => update((d) => { Object.assign(target(d, k), structuredClone(t.data)); target(d, k).theme = t.id; }),
    onRename: (id: string, name: string) => update((d) => { d.overlay_themes = d.overlay_themes.map((x) => (x.id === id ? { ...x, name } : x)); }),
    onDelete: (id: string) => update((d) => { d.overlay_themes = d.overlay_themes.filter((x) => x.id !== id); }),
    onImported: (t: SavedTheme) => update((d) => { d.overlay_themes = [...(d.overlay_themes ?? []), t]; Object.assign(target(d, k), structuredClone(t.data)); target(d, k).theme = t.id; }),
  });
  const FONTS = ["Segoe UI", "Bahnschrift", "Consolas", "Verdana", "Arial Black", "Impact", "Trebuchet MS"];
  const toggleItem = (id: string) =>
    setO((x) => {
      x.items = x.items.includes(id) ? x.items.filter((i) => i !== id) : ITEMS.map((i) => i.id).filter((i) => i === id || x.items.includes(i));
    });

  return (
    <div className="space-y-[var(--gap)]">
      <div className="rounded-xl border border-line bg-panel2/40 p-3 text-sm text-muted">{t("Fenêtres Windows natives dessinées par MY CONTROL CENTER : rien n'est injecté dans les jeux (aucun risque avec les anti-triche), les clics passent à travers, mémoire utilisée quasi nulle (quelques centaines de Ko). Visible dans les jeux en")}{" "}<b className="text-fg">{t("plein écran fenêtré / sans bordure")}</b>{" "}{t("; un jeu en plein écran exclusif le cache, comme tous les overlays externes. Raccourcis :")}{" "}<b className="text-fg">{t("Ctrl+Maj+F10")}</b>{" "}{t("affiche / masque les statistiques,")}{" "}<b className="text-fg">{t("Ctrl+Maj+F11")}</b>{" "}{t("le clavier.")}</div>

      <Card title={t("Overlay de statistiques")} icon={<Monitor size={16} />} actions={<Toggle name={t("Overlay de statistiques")} checked={o.enabled} onChange={(v) => setO((x) => { x.enabled = v; }, true)} />}>
        <Gallery
          current={o.theme}
          items={STATS_THEMES.map((t) => ({ id: t.id, label: t.label, hint: t.hint, preview: <StatsPreview c={{ ...o, ...t.set }} /> }))}
          onPick={(id) => { const t = STATS_THEMES.find((x) => x.id === id)!; setO((x) => { Object.assign(x, t.set); x.theme = id; }, true); }}
        />
        <MyThemes {...themeProps("stats")} />
        <div className="grid gap-5 lg:grid-cols-2">
          <div>
            <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted">{t("Valeurs affichées (dans l'ordre)")}</div>
            <div className="grid grid-cols-2 gap-1.5">
              {ITEMS.map((it) => (
                <label key={it.id} className="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1 text-sm hover:bg-white/5">
                  <input type="checkbox" checked={o.items.includes(it.id)} onChange={() => toggleItem(it.id)} />
                  {it.label}
                </label>
              ))}
            </div>
            {vendor !== "amd" && (o.items.includes("fps") || o.items.includes("frametime")) && (
              <p className="mt-2 text-xs text-amber-300">{t("Les FPS sont fournis par le pilote AMD : avec votre carte ils s'affichent « n/d ».")}</p>
            )}
            <div className="mt-4 space-y-2">
              <Toggle checked={o.only_in_game} onChange={(v) => setO((x) => { x.only_in_game = v; })} label={t("Seulement pendant un jeu (détecté par le Gaming Hub ou PS Remote Play)")} />
              <Toggle checked={o.alert_colors} onChange={(v) => setO((x) => { x.alert_colors = v; })} label={t("Couleur d'alerte quand une température est élevée")} />
              <Toggle checked={o.background} onChange={(v) => setO((x) => { x.background = v; })} label={t("Fond sombre (sinon texte détouré)")} />
              <Toggle checked={o.border} onChange={(v) => setO((x) => { x.border = v; })} label={t("Cadre coloré autour du fond")} />
            </div>
          </div>
          <div className="space-y-4">
            <Field label={t("Position")}>
              <div className="flex items-start gap-4">
                <PositionPicker value={o.position} onChange={(v) => setO((x) => { x.position = v; })} />
                <div className="flex-1 space-y-2">
                  <Slider label={t("Décalage horizontal")} value={o.offset_x} min={0} max={400} unit=" px" onChange={(v) => setO((x) => { x.offset_x = v; })} />
                  <Slider label={t("Décalage vertical")} value={o.offset_y} min={0} max={400} unit=" px" onChange={(v) => setO((x) => { x.offset_y = v; })} />
                </div>
              </div>
            </Field>
            <Field label={t("Disposition")}>
              <select value={o.layout} onChange={(e) => setO((x) => { x.layout = e.target.value; })}>
                <option value="vertical">{t("Une valeur par ligne")}</option>
                <option value="horizontal">{t("Tout sur une ligne")}</option>
              </select>
            </Field>
            <div className="flex flex-wrap gap-5">
              <Field label={t("Valeurs")}><Color value={o.color} onChange={(v) => setO((x) => { x.color = v; })} /></Field>
              <Field label={t("Libellés")}><Color value={o.label_color} onChange={(v) => setO((x) => { x.label_color = v; })} /></Field>
              <Field label={t("Police")}>
                <select value={o.font} onChange={(e) => setO((x) => { x.font = e.target.value; })}>{FONTS.map((f) => <option key={f} value={f}>{f}</option>)}</select>
              </Field>
              <Field label={t("Effet RGB")}>
                <select value={o.rgb_mode} onChange={(e) => setO((x) => { x.rgb_mode = e.target.value; })}>
                  <option value="off">{t("Aucun")}</option>
                  <option value="labels">{t("Libellés arc-en-ciel")}</option>
                  <option value="all">{t("Tout en arc-en-ciel")}</option>
                </select>
              </Field>
            </div>
            <Slider label={t("Taille du texte")} value={o.font_size} min={10} max={32} unit=" px" onChange={(v) => setO((x) => { x.font_size = v; })} />
            <Slider label={t("Opacité")} value={o.opacity} min={20} max={100} unit=" %" onChange={(v) => setO((x) => { x.opacity = v; })} />
          </div>
        </div>
        <Advanced>
          <div className="grid gap-5 lg:grid-cols-2">
            <div className="space-y-4">
              <div className="flex flex-wrap gap-5">
                <Field label={t("Fond")}><Color value={o.bg_color} onChange={(v) => setO((x) => { x.bg_color = v; x.background = true; })} /></Field>
                <Field label={t("Cadre")}>
                  <div className="flex items-center gap-2">
                    <Color value={o.border_color || o.label_color} onChange={(v) => setO((x) => { x.border_color = v; x.border = true; })} />
                    {o.border_color && <button className="text-xs text-muted hover:text-fg" onClick={() => setO((x) => { x.border_color = ""; })}>{t("comme les libellés")}</button>}
                  </div>
                </Field>
                <Field label={t("Alerte chaude")}><Color value={o.warm_color} onChange={(v) => setO((x) => { x.warm_color = v; })} /></Field>
                <Field label={t("Alerte brûlante")}><Color value={o.hot_color} onChange={(v) => setO((x) => { x.hot_color = v; })} /></Field>
              </div>
              <Slider label={t("Épaisseur du cadre")} value={o.border_width} min={1} max={8} unit=" px" onChange={(v) => setO((x) => { x.border_width = v; })} />
              <Slider label={t("Arrondi des coins")} value={o.radius} min={0} max={20} onChange={(v) => setO((x) => { x.radius = v; })} />
              <Slider label={t("Marge intérieure")} value={o.padding} min={2} max={30} unit=" px" onChange={(v) => setO((x) => { x.padding = v; })} />
              <Slider label={t("Espacement des lignes")} value={o.line_spacing} min={80} max={200} unit=" %" onChange={(v) => setO((x) => { x.line_spacing = v; })} />
              <div className="space-y-2">
                <Toggle checked={o.show_labels} onChange={(v) => setO((x) => { x.show_labels = v; })} label={t("Afficher les libellés (FPS, GPU…)")} />
                <Toggle checked={o.text_outline} onChange={(v) => setO((x) => { x.text_outline = v; })} label={t("Contour noir autour du texte quand il n'y a pas de fond")} />
              </div>
            </div>
            <div>
              <div className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted">{t("Renommer les libellés")}</div>
              <div className="grid grid-cols-2 gap-2">
                {["FPS", "GPU", "CPU", "VRAM", "RAM", "Hotspot", t("Heure")].map((k) => (
                  <label key={k} className="flex items-center gap-2 text-sm">
                    <span className="w-16 shrink-0 text-muted">{k}</span>
                    <input type="text" maxLength={16} placeholder={k} value={o.labels?.[k] ?? ""} onChange={(e) => setO((x) => { x.labels = { ...(x.labels ?? {}), [k]: e.target.value }; })} className="min-w-0 flex-1" />
                  </label>
                ))}
              </div>
            </div>
          </div>
        </Advanced>
      </Card>

      <Card title={t("Overlay clavier / souris")} icon={<Keyboard size={16} />} actions={<Toggle name={t("Overlay clavier / souris")} checked={io.enabled} onChange={(v) => setI((x) => { x.enabled = v; }, true)} />}>
        <p className="mb-4 text-xs text-muted">{t("Pour les streams et tutos : les touches s'allument quand vous appuyez. Les touches sont seulement lues pour l'affichage : rien n'est enregistré ni envoyé.")}</p>
        <Gallery
          current={io.theme}
          items={INPUT_THEMES.map((t) => ({ id: t.id, label: t.label, hint: t.hint, preview: <InputPreview c={{ ...io, ...t.set }} /> }))}
          onPick={(id) => { const t = INPUT_THEMES.find((x) => x.id === id)!; setI((x) => { Object.assign(x, t.set); x.theme = id; }, true); }}
        />
        <MyThemes {...themeProps("input")} />
        <div className="grid gap-5 lg:grid-cols-2">
          <div className="space-y-4">
            <Field label={t("Clavier")}>
              <div className="grid grid-cols-2 gap-1.5">
                {[
                  { id: "movement", label: t("Déplacements (ZQSD)") },
                  { id: "60", label: t("Clavier 60 %") },
                  { id: "tkl", label: t("Sans pavé (TKL)") },
                  { id: "full", label: t("Complet 100 %") },
                ].map((l) => (
                  <button key={l.id} onClick={() => setI((x) => { x.layout = l.id; })} className={`rounded-lg border px-3 py-2 text-sm ${io.layout === l.id ? "border-primary bg-primary/15" : "border-line hover:bg-white/5"}`}>{l.label}</button>
                ))}
              </div>
            </Field>
            <Field label={t("Format")} hint={t("Les lettres suivent la disposition Windows (AZERTY, QWERTY…).")}>
              <select value={io.iso ? "iso" : "ansi"} onChange={(e) => setI((x) => { x.iso = e.target.value === "iso"; })}>
                <option value="iso">{t("ISO (Europe : touche < à gauche du W, grande touche Entrée)")}</option>
                <option value="ansi">{t("ANSI (États-Unis)")}</option>
              </select>
            </Field>
            <div className="space-y-2">
              <Toggle checked={io.show_keyboard} onChange={(v) => setI((x) => { x.show_keyboard = v; })} label={t("Afficher le clavier")} />
              <Toggle checked={io.show_mouse} onChange={(v) => setI((x) => { x.show_mouse = v; })} label={<span className="inline-flex items-center gap-1.5"><MousePointer2 size={13} />{t("Afficher la souris (clics, molette, boutons latéraux)")}</span>} />
            </div>
          </div>
          <div className="space-y-4">
            <Field label={t("Position")}>
              <div className="flex items-start gap-4">
                <PositionPicker value={io.position} onChange={(v) => setI((x) => { x.position = v; })} />
                <div className="flex-1 space-y-2">
                  <Slider label={t("Décalage horizontal")} value={io.offset_x} min={0} max={600} unit=" px" onChange={(v) => setI((x) => { x.offset_x = v; })} />
                  <Slider label={t("Décalage vertical")} value={io.offset_y} min={0} max={600} unit=" px" onChange={(v) => setI((x) => { x.offset_y = v; })} />
                </div>
              </div>
            </Field>
            <div className="flex flex-wrap gap-5">
              <Field label={t("Touches")}><Color value={io.key_color} onChange={(v) => setI((x) => { x.key_color = v; })} /></Field>
              <Field label={t("Touche appuyée")}><Color value={io.pressed_color} onChange={(v) => setI((x) => { x.pressed_color = v; })} /></Field>
              <Field label={t("Texte")}><Color value={io.text_color} onChange={(v) => setI((x) => { x.text_color = v; })} /></Field>
              <Field label={t("Police")}>
                <select value={io.font} onChange={(e) => setI((x) => { x.font = e.target.value; })}>{FONTS.map((f) => <option key={f} value={f}>{f}</option>)}</select>
              </Field>
              <Field label={t("Effet RGB")}>
                <select value={io.rgb_mode} onChange={(e) => setI((x) => { x.rgb_mode = e.target.value; })}>
                  <option value="off">{t("Aucun")}</option>
                  <option value="pressed">{t("Touches appuyées en couleur")}</option>
                  <option value="wave">{t("Vague sur tout le clavier")}</option>
                </select>
              </Field>
            </div>
            <div className="space-y-2">
              <Toggle checked={io.outline} onChange={(v) => setI((x) => { x.outline = v; })} label={t("Touches en contour (remplies seulement à l'appui)")} />
              <Toggle checked={io.rounded} onChange={(v) => setI((x) => { x.rounded = v; })} label={t("Coins arrondis")} />
            </div>
            <Slider label={t("Traînée après relâchement")} value={io.fade_ms} min={0} max={1000} step={50} unit=" ms" onChange={(v) => setI((x) => { x.fade_ms = v; })} />
            <Slider label={t("Taille")} value={io.scale} min={50} max={200} unit=" %" onChange={(v) => setI((x) => { x.scale = v; })} />
            <Slider label={t("Opacité")} value={io.opacity} min={20} max={100} unit=" %" onChange={(v) => setI((x) => { x.opacity = v; })} />
          </div>
        </div>
        <Advanced>
          <div className="grid gap-5 lg:grid-cols-2">
            <div className="space-y-4">
              <Slider label={t("Espace entre les touches")} value={io.key_gap} min={0} max={20} unit=" %" onChange={(v) => setI((x) => { x.key_gap = v; })} />
              <Slider label={t("Taille du texte des touches")} value={io.text_scale} min={50} max={200} unit=" %" onChange={(v) => setI((x) => { x.text_scale = v; })} />
              <Toggle checked={io.show_labels} onChange={(v) => setI((x) => { x.show_labels = v; })} label={t("Afficher les lettres sur les touches")} />
            </div>
            <div className="flex flex-wrap gap-5">
              <Field label={t("Bordure des touches")}>
                <div className="flex items-center gap-2">
                  <Color value={io.border_color || "#FFFFFF"} onChange={(v) => setI((x) => { x.border_color = v; })} />
                  {io.border_color && <button className="text-xs text-muted hover:text-fg" onClick={() => setI((x) => { x.border_color = ""; })}>{t("aucune")}</button>}
                </div>
              </Field>
              <Field label={t("Corps de la souris")}>
                <div className="flex items-center gap-2">
                  <Color value={io.mouse_color || io.key_color} onChange={(v) => setI((x) => { x.mouse_color = v; })} />
                  {io.mouse_color && <button className="text-xs text-muted hover:text-fg" onClick={() => setI((x) => { x.mouse_color = ""; })}>{t("comme les touches")}</button>}
                </div>
              </Field>
            </div>
          </div>
        </Advanced>
      </Card>
    </div>
  );
}

function Gallery({ items, current, onPick }: { items: { id: string; label: string; hint: string; preview: React.ReactNode }[]; current: string; onPick: (id: string) => void }) {
  return (
    <div className="mb-5">
      <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted">
        <Palette size={12} />{t("Thèmes")}{" "}{current === "custom" && <span className="normal-case tracking-normal">{t("· personnalisé")}</span>}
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

function Advanced({ children }: { children: React.ReactNode }) {
  return (
    <details className="mt-5 rounded-xl border border-line bg-panel2/30 p-3 [&_summary]:cursor-pointer">
      <summary className="text-sm font-medium">{t("Réglages avancés")}</summary>
      <div className="mt-4">{children}</div>
    </details>
  );
}
