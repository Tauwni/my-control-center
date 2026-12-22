import { useMemo, useState } from "react";
import { Cpu, HardDrive, HeartPulse, MemoryStick, MonitorCog, Network, Play, Search } from "lucide-react";
import { Bar, Button, Card, KV, PageHeader, Stat, Toggle } from "../components/ui";
import { Spark } from "../components/Spark";
import { HealthPanel } from "../components/HealthPanel";
import { call, openStorage, type Snapshot, type StaticInfo } from "../lib/api";
import { bytes, num, rate, tempColor } from "../lib/format";
import { useAction, useConfig, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

export default function Hardware() {
  // everything, raw sensors included: only this page needs them
  const [snap] = useLoad(() => call<Snapshot>("get_snapshot").then((s) => (s.ts ? s : null)), [], 2000);
  const { cfg } = useConfig();
  const { run, busy } = useAction();
  const [si] = useLoad(() => call<StaticInfo>("get_static_info"), []);
  const [filter, setFilter] = useState("");
  const [expert, setExpert] = useState(false);
  const [bg, , , reloadBg] = useLoad(() => call<{ enabled: boolean; task: boolean; running: boolean; exe: string; outdated: boolean }>("lhm_background_status"), [], 15000);

  const groups = useMemo(() => {
    const m = new Map<string, NonNullable<typeof snap>["sensors"]>();
    for (const s of snap?.sensors ?? []) {
      if (filter && !`${s.hardware} ${s.group} ${s.name}`.toLowerCase().includes(filter.toLowerCase())) continue;
      const k = s.hardware;
      if (!m.has(k)) m.set(k, []);
      m.get(k)!.push(s);
    }
    return [...m.entries()];
  }, [snap, filter]);

  if (!snap) return <PageHeader title={t("Matériel")} subtitle={t("Lecture des capteurs…")} icon={<Cpu />} />;
  const storageSensors = snap.sensors.filter((s) => s.hw_kind === "storage" && (s.group === "Temperatures" || s.group === "Levels"));

  return (
    <>
      <PageHeader title={t("Matériel")} subtitle={t("Surveillance matérielle en temps réel")} icon={<Cpu />} />

      <Card className="mb-[var(--gap)]" title={t("Santé du PC")} icon={<HeartPulse size={16} />}
        actions={<span className={`text-xs ${snap.lhm_ok ? "text-ok" : "text-warn"}`}>{snap.lhm_ok ? t("Capteurs connectés ({0})", snap.sensors.length) : t("Capteurs détaillés non connectés")}</span>}>
        <HealthPanel snap={snap} />
        <div className="mt-4 flex flex-wrap items-center justify-between gap-4 rounded-xl bg-panel2/40 p-3">
          <div className="min-w-0 text-sm">
            <div className="font-medium">{t("LibreHardwareMonitor en arrière-plan")}</div>
            <div className="text-xs text-muted">
              {bg?.task
                ? bg.outdated
                  ? t("Activé, mais à mettre à jour : la nouvelle version redémarre LibreHardwareMonitor tout seul quand sa fenêtre affiche une erreur (bug connu de LHM après une mise en veille).")
                  : t("Activé : démarre caché avec Windows, se relance seul s'il est fermé ou s'il affiche une erreur.{0}", bg.running ? "" : t(" (pas lancé pour l'instant)"))
                : t("Lit les températures et les ventilateurs. Une seule demande administrateur, puis il tourne caché, sans fenêtre.")}
            </div>
          </div>
          <div className="flex items-center gap-2">
            {bg?.outdated && <Button kind="primary" busy={busy === "lhmup"} onClick={() => run("lhmup", () => call<string>("lhm_background_set", { enable: true }), () => t("Tâche mise à jour")).then(reloadBg)}>{t("Mettre à jour")}</Button>}
            {!snap.lhm_ok && !bg?.task && <Button icon={<Play size={15} />} busy={busy === "lhm"} onClick={() => run("lhm", () => call<string>("lhm_start"))}>{t("Lancer une fois")}</Button>}
            <Toggle checked={!!bg?.task} disabled={busy === "lhmbg" || !cfg?.hardware.lhm_path} onChange={(v) => run("lhmbg", () => call<string>("lhm_background_set", { enable: v }), (m) => String(m)).then(reloadBg)} label={t("En continu")} />
          </div>
        </div>
      </Card>

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-7" title={t("Processeur — {0}", snap.cpu.name)} icon={<Cpu size={16} />}>
          <div className="grid grid-cols-4 gap-3">
            <Stat label={t("Utilisation")} value={num(snap.cpu.load, 0, "%")} />
            <Stat label={t("Température")} value={num(snap.cpu.temp, 1, "°C")} accent={tempColor(snap.cpu.temp)} />
            <Stat label={t("Consommation")} value={num(snap.cpu.power, 1, "W")} />
            <Stat label={t("Tension")} value={num(snap.cpu.voltage, 3, "V")} />
          </div>
          <div className="mt-4 text-xs text-muted">{t("{0} cœurs / {1} threads — utilisation et fréquence par cœur logique", snap.cpu.cores, snap.cpu.threads)}</div>
          <div className="mt-2 grid grid-cols-6 gap-2">
            {snap.cpu.per_core.map((v, i) => (
              <div key={i} className="rounded-lg bg-panel2/60 p-2">
                <div className="flex justify-between text-[11px] text-muted"><span>#{i}</span><span>{t("{0} MHz", num(snap.cpu.freq_mhz[i]))}</span></div>
                <div className="my-1 text-sm font-semibold tabular-nums">{num(v, 0, "%")}</div>
                <Bar value={v} />
              </div>
            ))}
          </div>
          <div className="mt-4"><Spark k="cpu" max={100} height={60} /></div>
        </Card>

        <Card className="col-span-12 xl:col-span-5" title={t("Carte graphique — {0}", snap.gpu.name)} icon={<MonitorCog size={16} />}>
          <KV
            rows={[
              [t("Charge"), num(snap.gpu.load, 0, "%")],
              [t("Température"), <span style={{ color: tempColor(snap.gpu.temp) }}>{num(snap.gpu.temp, 1, "°C")}</span>],
              ["Hotspot", <span style={{ color: tempColor(snap.gpu.hotspot, 90, 100) }}>{num(snap.gpu.hotspot, 1, "°C")}</span>],
              [t("Fréquence GPU"), num(snap.gpu.core_clock, 0, "MHz")],
              [t("Fréquence mémoire"), num(snap.gpu.mem_clock, 0, "MHz")],
              [t("VRAM utilisée"), `${num((snap.gpu.vram_used_mb ?? NaN) / 1024, 2)} / ${num((snap.gpu.vram_total_mb ?? NaN) / 1024, 0)} ${t("Go")}`],
              [t("Consommation"), num(snap.gpu.power, 1, "W")],
              [t("Ventilateur"), `${num(snap.gpu.fan_rpm, 0, "RPM")} · ${num(snap.gpu.fan_percent, 0, "%")}`],
              [t("Pilote"), `${si?.gpu_driver ?? ""} (${si?.gpu_driver_date ?? ""})`],
              [t("État"), snap.gpu_counters_ok ? t("Actif") : t("Compteurs indisponibles")],
            ]}
          />
          <div className="mt-4"><Spark k="gpu" color="var(--secondary)" max={100} height={60} /></div>
        </Card>

        <Card className="col-span-12 md:col-span-6 xl:col-span-4" title={t("Mémoire vive")} icon={<MemoryStick size={16} />}>
          <KV
            rows={[
              [t("Totale"), bytes(snap.ram.total)],
              [t("Utilisée"), bytes(snap.ram.used)],
              [t("Disponible"), bytes(snap.ram.available)],
              [t("Utilisation"), num(snap.ram.percent, 1, "%")],
              [t("Vitesse configurée"), num(snap.ram.speed_mhz, 0, "MT/s")],
            ]}
          />
          <div className="mt-3"><Bar value={snap.ram.percent} color="#38bdf8" /></div>
        </Card>

        <Card className="col-span-12 md:col-span-6 xl:col-span-4" title={t("Stockage")} icon={<HardDrive size={16} />}>
          <div className="space-y-3">
            {snap.disks.map((d) => (
              <button key={d.mount} onClick={() => openStorage(d.mount)} title={t("Analyser ce disque")} className="block w-full rounded-lg bg-panel2/50 p-3 text-left transition hover:bg-white/10">
                <div className="flex justify-between text-sm"><span className="font-medium">{d.mount} {d.name}</span><span className="text-muted">{d.kind} · {d.fs}</span></div>
                <div className="my-1.5"><Bar value={d.total - d.free} max={d.total} /></div>
                <div className="flex justify-between text-xs text-muted"><span>{t("{0} utilisés", bytes(d.total - d.free))}</span><span>{t("{0} libres / {1} · Analyser →", bytes(d.free), bytes(d.total, 0))}</span></div>
              </button>
            ))}
            {storageSensors.length > 0 ? (
              <div className="space-y-1 pt-1 text-xs">
                <div className="text-muted">{t("Santé et températures (LibreHardwareMonitor / SMART)")}</div>
                {storageSensors.map((s) => (
                  <div key={s.hardware + s.name} className="flex justify-between"><span className="truncate text-muted">{s.hardware} · {s.name}</span><span>{num(s.value, 0, s.unit)}</span></div>
                ))}
              </div>
            ) : (
              <p className="text-xs text-muted">{t("Température et état SMART des disques : disponibles via LibreHardwareMonitor (stockage activé).")}</p>
            )}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title={t("Réseau")} icon={<Network size={16} />}>
          <div className="mb-3 grid grid-cols-3 gap-2">
            <Stat label="↓" value={rate(snap.net_rx_bps)} />
            <Stat label="↑" value={rate(snap.net_tx_bps)} />
            <Stat label={t("Latence")} value={num(snap.latency_ms, 0, "ms")} sub={snap.latency_host} />
          </div>
          <div className="space-y-2">
            {snap.net.map((n) => (
              <div key={n.name} className="flex justify-between gap-2 text-sm">
                <span className="truncate">{n.name} <span className="text-muted">{n.ips.join(", ")}</span></span>
                <span className="shrink-0 text-xs tabular-nums text-muted">↓ {rate(n.rx_bps)} ↑ {rate(n.tx_bps)}</span>
              </div>
            ))}
          </div>
        </Card>

        <Card
          className="col-span-12"
          title={t("Tous les capteurs (mode expert)")}
          icon={<Search size={16} />}
          actions={
            <div className="flex items-center gap-3">
              {expert && <input type="text" placeholder={t("Filtrer…")} value={filter} onChange={(e) => setFilter(e.target.value)} className="w-56" />}
              <Toggle checked={expert} onChange={setExpert} label={t("Afficher")} />
            </div>
          }
        >
          {!expert ? (
            <p className="text-sm text-muted">{t("Les valeurs brutes de chaque puce (tensions, fréquences, charges…). Inutile au quotidien : la carte « Santé du PC » résume l'essentiel.")}</p>
          ) : !snap.lhm_ok ? (
            <p className="text-sm text-muted">{t("Aucun capteur détaillé : LibreHardwareMonitor n'est pas connecté.")}</p>
          ) : (
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 2xl:grid-cols-3">
              {groups.map(([hw, list]) => (
                <div key={hw} className="rounded-xl bg-panel2/40 p-3">
                  <div className="mb-2 text-sm font-semibold">{hw}</div>
                  <table className="w-full text-xs">
                    <tbody>
                      {list.map((s, i) => (
                        <tr key={i} className="border-t border-line/50">
                          <td className="py-1 text-muted">{s.group}</td>
                          <td className="py-1">{s.name}</td>
                          <td className="py-1 text-right tabular-nums">{num(s.value, s.unit === "°C" || s.unit === "W" ? 1 : 0, s.unit)}</td>
                          <td className="py-1 pl-2 text-right text-muted tabular-nums">{t("max {0}", num(s.max, 0))}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ))}
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
