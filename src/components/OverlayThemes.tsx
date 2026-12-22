// Ready-made looks for the overlays, with a small live preview of each.
import type { InputOverlayCfg, OverlayCfg } from "../lib/api";
import { t } from "../lib/i18n";

export type StatsTheme = { id: string; label: string; hint: string; set: Partial<OverlayCfg> };
export type InputTheme = { id: string; label: string; hint: string; set: Partial<InputOverlayCfg> };

const FULL = ["fps", "frametime", "gpu_load", "gpu_temp", "cpu_load", "cpu_temp", "ram", "time"];

export const STATS_THEMES: StatsTheme[] = [
  { id: "gaming", label: "Gaming", hint: t("Fond sombre, libellés rouges"), set: { label_color: "#FF3B5C", color: "#FFFFFF", background: true, border: false, rgb_mode: "off", font: "Segoe UI", font_size: 15, layout: "vertical", opacity: 85 } },
  { id: "osd", label: t("OSD classique"), hint: t("Le look des moniteurs de jeu : orange et blanc, sans fond"), set: { label_color: "#FF9F1A", color: "#FFFFFF", background: false, border: false, rgb_mode: "off", font: "Verdana", font_size: 14, layout: "vertical", opacity: 100 } },
  { id: "fps", label: t("Compteur FPS"), hint: t("Juste les FPS, gros et jaunes, dans un coin"), set: { items: ["fps"], label_color: "#FFE600", color: "#FFE600", background: false, border: false, rgb_mode: "off", font: "Impact", font_size: 30, layout: "horizontal", opacity: 100, position: "top_right" } },
  { id: "bar", label: t("Barre d'infos"), hint: t("Tout sur une ligne en haut de l'écran"), set: { items: FULL, label_color: "#8B93A7", color: "#FFFFFF", background: true, border: false, rgb_mode: "off", font: "Segoe UI", font_size: 13, layout: "horizontal", opacity: 85, position: "top_center" } },
  { id: "rgb", label: "RGB", hint: t("Arc-en-ciel animé avec cadre"), set: { background: true, border: true, rgb_mode: "all", font: "Bahnschrift", font_size: 16, layout: "vertical", opacity: 90 } },
  { id: "rgb_soft", label: t("RGB discret"), hint: t("Seuls les libellés changent de couleur"), set: { label_color: "#FFFFFF", color: "#FFFFFF", background: false, border: false, rgb_mode: "labels", font: "Bahnschrift", font_size: 15, layout: "vertical", opacity: 100 } },
  { id: "neon", label: t("Néon"), hint: t("Cyan et rose avec cadre lumineux"), set: { label_color: "#00E5FF", color: "#FF2BD6", background: true, border: true, rgb_mode: "off", font: "Bahnschrift", font_size: 16, layout: "vertical", opacity: 90 } },
  { id: "esport", label: "Esport", hint: t("Blanc et or, police épaisse"), set: { label_color: "#FFFFFF", color: "#FFD400", background: true, border: true, rgb_mode: "off", font: "Arial Black", font_size: 14, layout: "vertical", opacity: 90 } },
  { id: "terminal", label: "Terminal", hint: t("Vert sur noir, police de code"), set: { label_color: "#00FF66", color: "#C8FFD0", background: true, border: true, rgb_mode: "off", font: "Consolas", font_size: 14, layout: "vertical", opacity: 90 } },
  { id: "stealth", label: t("Discret"), hint: t("Petit, gris et transparent"), set: { label_color: "#9AA3B2", color: "#FFFFFF", background: false, border: false, rgb_mode: "off", font: "Segoe UI", font_size: 12, layout: "vertical", opacity: 70 } },
];

export const INPUT_THEMES: InputTheme[] = [
  { id: "dark", label: t("Sombre"), hint: t("Touches sombres, rouge à l'appui"), set: { key_color: "#1E2230", pressed_color: "#FF3B5C", text_color: "#FFFFFF", rgb_mode: "off", outline: false, fade_ms: 0, rounded: true, font: "Segoe UI", opacity: 85 } },
  { id: "rgb_wave", label: t("RGB vague"), hint: t("Tout le clavier en arc-en-ciel animé"), set: { key_color: "#101218", pressed_color: "#FFFFFF", text_color: "#FFFFFF", rgb_mode: "wave", outline: false, fade_ms: 250, rounded: true, font: "Bahnschrift", opacity: 90 } },
  { id: "rgb_keys", label: t("RGB touches"), hint: t("Chaque touche appuyée prend une couleur"), set: { key_color: "#1E2230", pressed_color: "#FF3B5C", text_color: "#FFFFFF", rgb_mode: "pressed", outline: false, fade_ms: 300, rounded: true, font: "Bahnschrift", opacity: 85 } },
  { id: "neon", label: t("Contour néon"), hint: t("Touches en contour cyan, remplies à l'appui"), set: { key_color: "#00E5FF", pressed_color: "#00E5FF", text_color: "#E6FCFF", rgb_mode: "off", outline: true, fade_ms: 200, rounded: true, font: "Bahnschrift", opacity: 95 } },
  { id: "trail", label: t("Traînée"), hint: t("La touche reste allumée un instant après"), set: { key_color: "#1A1A1A", pressed_color: "#FF6A00", text_color: "#FFFFFF", rgb_mode: "off", outline: false, fade_ms: 450, rounded: true, font: "Segoe UI", opacity: 85 } },
  { id: "light", label: t("Clair"), hint: t("Touches blanches, bleu à l'appui"), set: { key_color: "#E9ECF2", pressed_color: "#2F7BFF", text_color: "#111111", rgb_mode: "off", outline: false, fade_ms: 0, rounded: true, font: "Segoe UI", opacity: 90 } },
  { id: "minimal", label: "Minimal", hint: t("Contours blancs fins, transparent"), set: { key_color: "#FFFFFF", pressed_color: "#FFFFFF", text_color: "#FFFFFF", rgb_mode: "off", outline: true, fade_ms: 120, rounded: false, font: "Segoe UI", opacity: 70 } },
  { id: "retro", label: t("Rétro"), hint: t("Touches carrées crème et ambre"), set: { key_color: "#3A2F28", pressed_color: "#F2B33D", text_color: "#F5E6C8", rgb_mode: "off", outline: false, fade_ms: 150, rounded: false, font: "Consolas", opacity: 90 } },
];

const RAINBOW = "linear-gradient(90deg,#ff3b3b,#ffb000,#3bff6a,#00c8ff,#b43bff,#ff3b3b)";

export function StatsPreview({ c }: { c: OverlayCfg }) {
  const rgb = c.rgb_mode !== "off";
  const labelStyle = rgb ? { backgroundImage: RAINBOW, backgroundSize: "200% 100%", WebkitBackgroundClip: "text", color: "transparent", animation: "mcc-rgb 4s linear infinite" } : { color: c.label_color };
  const valueStyle = c.rgb_mode === "all" ? labelStyle : { color: c.color };
  const shadow = c.background || c.text_outline === false ? undefined : "0 0 2px #000, 0 0 2px #000";
  const lab = (k: string) => (c.labels?.[k]?.trim() || k);
  const rows: [string, string][] = c.items.includes("fps") && c.items.length === 1 ? [[lab("FPS"), "144"]] : [[lab("FPS"), "144"], [lab("GPU"), "97 %  66 °C"], [lab("CPU"), "41 %  58 °C"]];
  const showLabels = c.show_labels ?? true;
  return (
    <div className="flex h-24 items-center justify-center overflow-hidden rounded-lg" style={{ background: "linear-gradient(135deg,#2b4a6b,#6b4a2b 60%,#3a5a3a)" }}>
      <div
        className={`${c.layout === "horizontal" ? "flex gap-2" : showLabels ? "grid grid-cols-[auto_auto] gap-x-2" : "grid"}`}
        style={{
          fontFamily: c.font, fontWeight: 700, fontSize: Math.min(c.font_size, 22) * 0.8, textShadow: shadow, opacity: c.opacity / 100,
          lineHeight: (c.line_spacing ?? 100) / 100 * 1.2,
          padding: c.background ? `${Math.round((c.padding ?? 8) / 2)}px ${c.padding ?? 8}px` : 0, borderRadius: (c.radius ?? 10) * 0.7,
          background: c.background ? `${c.bg_color ?? "#111721"}e6` : undefined,
          border: c.background && c.border ? `${Math.max(1, Math.min(c.border_width ?? 2, 4))}px solid ${rgb ? "#b43bff" : c.border_color || c.label_color}` : undefined,
        }}
      >
        {rows.map(([l, v]) => (
          <span key={l} className="contents">{showLabels && <span style={labelStyle}>{l}</span>}<span style={valueStyle}>{v}</span></span>
        ))}
      </div>
    </div>
  );
}

export function InputPreview({ c }: { c: InputOverlayCfg }) {
  const keys = ["A", "Z", "E", "Q", "S", "D"];
  const rainbow = ["#ff3b3b", "#ffb000", "#3bff6a", "#00c8ff", "#b43bff", "#ff3b9d"];
  return (
    <div className="flex h-24 items-center justify-center rounded-lg" style={{ background: "linear-gradient(135deg,#2b4a6b,#6b4a2b 60%,#3a5a3a)" }}>
      <div className="grid grid-cols-3" style={{ opacity: c.opacity / 100, fontFamily: c.font, gap: Math.max(1, (c.key_gap ?? 6) / 2) }}>
        {keys.map((k, i) => {
          const down = k === "Z" || k === "D";
          const hue = rainbow[i];
          const on = c.rgb_mode === "off" ? c.pressed_color : hue;
          const idle = c.rgb_mode === "wave" ? `color-mix(in srgb, ${c.key_color} 55%, ${hue})` : c.key_color;
          const bg = down ? on : c.outline ? "transparent" : idle;
          const border = !down && c.outline ? `2px solid ${c.rgb_mode === "wave" ? hue : c.pressed_color}` : c.border_color ? `2px solid ${c.border_color}` : "2px solid transparent";
          return (
            <div key={k} className="flex h-7 w-7 items-center justify-center font-bold" style={{ fontSize: 12 * (c.text_scale ?? 100) / 100, background: bg, border, borderRadius: c.rounded ? 6 : 1, color: down && c.pressed_color.toUpperCase() === c.text_color.toUpperCase() ? "#111" : c.text_color, boxShadow: down && c.fade_ms > 0 ? `0 0 10px ${on}` : undefined }}>{(c.show_labels ?? true) ? k : ""}</div>
          );
        })}
      </div>
    </div>
  );
}
