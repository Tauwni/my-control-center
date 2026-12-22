// NVIDIA GPUs: live readings from the driver (NVML, read-only) + shortcuts to NVIDIA App.
import { ExternalLink, Gauge as GaugeIcon, Info, Zap } from "lucide-react";
import { Button, Card, Gauge, KV, Notice, PageHeader } from "../components/ui";
import { Spark } from "../components/Spark";
import { call } from "../lib/api";
import { num, tempColor } from "../lib/format";
import { useAction, useLoad } from "../lib/store";
import { useSnap } from "../lib/live";
import { t } from "../lib/i18n";

interface NvStatus { available: boolean; error: string; name: string; driver: string; nvidia_app: string }

export default function NvidiaCenter() {
  const g = useSnap((s) => s.gpu);
  const lhm = useSnap((s) => s.lhm_ok);
  const { run } = useAction();
  const [st] = useLoad(() => call<NvStatus>("nv_status"), []);
  return (
    <>
      <PageHeader
        title={t("Carte NVIDIA")}
        subtitle={st?.name || g?.name || "GeForce"}
        icon={<Zap />}
        actions={<Button kind="primary" icon={<ExternalLink size={15} />} onClick={() => run("nv", () => call("nv_open_app"), () => (st?.nvidia_app ? t("NVIDIA App ouvert") : t("Page de téléchargement de NVIDIA App ouverte")))}>{st?.nvidia_app ? t("Ouvrir NVIDIA App") : t("Installer NVIDIA App")}</Button>}
      />
      {st && !st.available && <div className="mb-[var(--gap)]"><Notice kind="warn" title={t("Pilote NVIDIA non joignable")}>{t("{0}. Installez ou réinstallez le pilote GeForce depuis NVIDIA App.", st.error)}</Notice></div>}
      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-8" title={t("GeForce en temps réel")} icon={<GaugeIcon size={16} />}>
          <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
            <Gauge value={g?.load} label={t("Utilisation")} color="var(--secondary)" />
            <Gauge value={g?.temp} max={100} unit="°" label={t("Température")} color={tempColor(g?.temp, 80, 88)} />
            <Gauge value={g?.fan_percent} label={t("Ventilateur")} color="#38bdf8" />
            <Gauge value={g?.vram_used_mb != null && g?.vram_total_mb ? (g.vram_used_mb / g.vram_total_mb) * 100 : null} label={t("VRAM")} color="#a3e635" sub={g?.vram_used_mb != null ? `${num(g.vram_used_mb / 1024, 1)} ${t("Go")}` : undefined} />
          </div>
          <div className="mt-5 grid grid-cols-2 gap-6">
            <KV rows={[[t("Fréquence GPU"), num(g?.core_clock, 0, "MHz")], [t("Fréquence mémoire"), num(g?.mem_clock, 0, "MHz")], [t("Consommation"), num(g?.power, 1, "W")]]} />
            <KV rows={[["VRAM", g?.vram_total_mb ? `${num((g.vram_used_mb ?? 0) / 1024, 1)} / ${num(g.vram_total_mb / 1024, 0)} ${t("Go")}` : "—"], [t("Pilote"), st?.driver || "—"], [t("Source capteurs"), lhm ? t("LHM + pilote NVIDIA") : g?.temp != null ? t("Pilote NVIDIA (NVML)") : t("Windows (charge, VRAM)")]]} />
          </div>
          <div className="mt-4"><Spark k="gpu" color="var(--secondary)" max={100} height={60} /></div>
        </Card>
        <Card className="col-span-12 xl:col-span-4" title={t("Réglages graphiques NVIDIA")} icon={<Info size={16} />}>
          <div className="space-y-3 text-sm text-muted">
            <p>{t("Les réglages du pilote (DLSS, Reflex, limiteur d'images, G-SYNC, filtres) se règlent dans")}{" "}<b className="text-fg">{t("NVIDIA App")}</b>{t(", globalement ou jeu par jeu.")}</p>
            <p>{t("MY CONTROL CENTER lit les capteurs de la carte via la bibliothèque officielle de NVIDIA, sans jamais modifier fréquences, ventilateurs ou limite de puissance.")}</p>
            <p>{t("Les analyses de crash de chaque jeu (Mes jeux) donnent des conseils adaptés aux cartes NVIDIA.")}</p>
          </div>
        </Card>
      </div>
    </>
  );
}
