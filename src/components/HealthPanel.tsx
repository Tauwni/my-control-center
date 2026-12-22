// Plain-language view of the LibreHardwareMonitor sensors: one tile per thing that matters,
// with a verdict (OK / à surveiller / trop chaud) and one sentence explaining it.
import type { ReactNode } from "react";
import { Cpu, Fan, HardDrive, MemoryStick, MonitorCog, Zap } from "lucide-react";
import type { Snapshot } from "../lib/api";
import { num } from "../lib/format";
import { t } from "../lib/i18n";

type Level = "ok" | "warn" | "bad" | "none";
const COLORS: Record<Level, string> = { ok: "#22c55e", warn: "var(--warn)", bad: "var(--danger)", none: "#6b7280" };
const WORDS: Record<Level, string> = { ok: t("Tout va bien"), warn: t("À surveiller"), bad: t("Trop chaud"), none: t("Pas de mesure") };

function level(v: number | null | undefined, warn: number, bad: number): Level {
  if (v == null || Number.isNaN(v)) return "none";
  return v >= bad ? "bad" : v >= warn ? "warn" : "ok";
}

function Tile({ icon, title, value, lv, text }: { icon: ReactNode; title: string; value: string; lv: Level; text: string }) {
  return (
    <div className="rounded-xl border border-line bg-panel2/40 p-4" style={{ boxShadow: `inset 3px 0 0 ${COLORS[lv]}` }}>
      <div className="flex items-center gap-2 text-sm text-muted">{icon}{title}</div>
      <div className="mt-1 flex items-baseline gap-3">
        <span className="font-display text-2xl font-semibold tabular-nums">{value}</span>
        <span className="text-xs font-semibold" style={{ color: COLORS[lv] }}>{WORDS[lv]}</span>
      </div>
      <p className="mt-1 text-xs leading-relaxed text-muted">{text}</p>
    </div>
  );
}

export function HealthPanel({ snap }: { snap: Snapshot }) {
  const cpuLv = level(snap.cpu.temp, 80, 90);
  const gpuLv = level(snap.gpu.temp, 80, 90);
  const hotLv = level(snap.gpu.hotspot, 95, 105);
  const vramPct = snap.gpu.vram_used_mb != null && snap.gpu.vram_total_mb ? (snap.gpu.vram_used_mb / snap.gpu.vram_total_mb) * 100 : null;
  const vramLv = level(vramPct, 85, 97);
  const ramLv = level(snap.ram.percent, 85, 95);
  // LHM also lists the drive's own limits ("Critical Temperature" = 94 °C): they are not measurements
  const diskTemps = snap.sensors.filter((s) => s.hw_kind === "storage" && s.group === "Temperatures" && s.value != null && !/warning|critical|limit|threshold/i.test(s.name));
  const diskMax = diskTemps.length ? Math.max(...diskTemps.map((s) => s.value!)) : null;
  const diskLv = level(diskMax, 60, 70);
  const fans = snap.fans.filter((f) => f.value != null);
  const fansOn = fans.filter((f) => (f.value ?? 0) > 100);
  const power = (snap.cpu.power ?? 0) + (snap.gpu.power ?? 0);

  return (
    <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
      <Tile icon={<Cpu size={15} />} title={t("Processeur")} value={num(snap.cpu.temp, 0, "°C")} lv={cpuLv}
        text={cpuLv === "none" ? t("Démarrez LibreHardwareMonitor pour lire la température.") : cpuLv === "ok" ? t("Température normale. Jusqu'à 80 °C en jeu, c'est sans danger.") : cpuLv === "warn" ? t("Chaud : vérifiez que le ventirad et le boîtier respirent bien.") : t("Le processeur va ralentir pour se protéger. Nettoyez la poussière, augmentez la ventilation.")} />
      <Tile icon={<MonitorCog size={15} />} title={t("Carte graphique")} value={num(snap.gpu.temp, 0, "°C")} lv={gpuLv}
        text={gpuLv === "none" ? t("Pas de température GPU.") : gpuLv === "ok" ? t("Température normale pour une carte graphique, même en jeu.") : gpuLv === "warn" ? t("Chaud : une courbe de ventilateur plus agressive aiderait (page Ventilation).") : t("Trop chaud : la carte baisse ses fréquences (moins de FPS).")} />
      <Tile icon={<MonitorCog size={15} />} title={t("Point le plus chaud du GPU")} value={num(snap.gpu.hotspot, 0, "°C")} lv={hotLv}
        text={t("Le « hotspot » est toujours 10 à 20 °C au-dessus de la température GPU. Les cartes récentes le tolèrent jusqu'à 105-110 °C.")} />
      <Tile icon={<Fan size={15} />} title={t("Ventilateurs")} value={fans.length ? t("{0}/{1} actifs", fansOn.length, fans.length) : "—"} lv={fans.length ? "ok" : "none"}
        text={fans.length ? fans.map((f) => t("{0} {1} tr/min", f.name, num(f.value, 0))).slice(0, 4).join(" · ") + ((fans.length - fansOn.length) > 0 ? t(" · un ventilateur à l'arrêt peut être normal au repos (mode 0 RPM).") : "") : t("Aucun ventilateur lu : LibreHardwareMonitor doit tourner en administrateur.")} />
      <Tile icon={<MonitorCog size={15} />} title={t("Mémoire de la carte graphique")} value={num(vramPct, 0, "%")} lv={vramLv}
        text={vramLv === "bad" ? t("VRAM pleine : saccades et crashs possibles. Baissez la qualité des textures.") : t("Quantité de mémoire vidéo utilisée par les jeux (textures). Au-delà de 90 %, risque de saccades.")} />
      <Tile icon={<MemoryStick size={15} />} title={t("Mémoire vive")} value={num(snap.ram.percent, 0, "%")} lv={ramLv}
        text={ramLv === "ok" ? t("Il reste de la place pour les jeux et les programmes.") : t("Beaucoup de programmes ouverts : fermez ceux qui ne servent pas.")} />
      <Tile icon={<HardDrive size={15} />} title={t("Disques")} value={num(diskMax, 0, "°C")} lv={diskLv}
        text={diskLv === "none" ? t("Température des disques indisponible.") : diskLv === "ok" ? t("Les SSD/disques sont à bonne température (moins de 60 °C).") : t("Disque chaud : un SSD NVMe ralentit vers 70 °C. Un radiateur M.2 aide.")} />
      <Tile icon={<Zap size={15} />} title={t("Consommation CPU + GPU")} value={power > 0 ? num(power, 0, "W") : "—"} lv={power > 0 ? "ok" : "none"}
        text={t("Puissance tirée par le processeur et la carte graphique en ce moment (hors écran et reste du PC).")} />
    </div>
  );
}
