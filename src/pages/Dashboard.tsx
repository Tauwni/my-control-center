import { Cpu, ExternalLink, Fan, HardDrive, MemoryStick, Network, Thermometer, TriangleAlert, Zap } from "lucide-react";
import type { PageId } from "../App";
import { Bar, Button, Card, Gauge, Notice, Stat, StatusBadge, type Avail } from "../components/ui";
import { Spark } from "../components/Spark";
import { call, type ModuleDiag, openStorage } from "../lib/api";
import { bytes, num, rate, tempColor } from "../lib/format";
import { useSnap } from "../lib/live";
import { useConfig, useLoad, useToast } from "../lib/store";
import { t, tr } from "../lib/i18n";

/** Rounded: a card is drawn again only when what it shows changes. */
const r0 = (v: number | null) => (v == null ? null : Math.round(v));

function Overview() {
  const snap = useSnap((s) => ({
    ok: s.gpu_counters_ok, names: `${s.cpu.name} · ${s.gpu.name || "GPU"}`, cpu: r0(s.cpu.load), gpu: r0(s.gpu.load), ram: r0(s.ram.percent),
    ghz: s.cpu.freq_mhz.length ? num(s.cpu.freq_mhz.reduce((a, b) => a + b, 0) / s.cpu.freq_mhz.length / 1000, 1) : null, clock: s.gpu.core_clock ? num(Math.round(s.gpu.core_clock / 10) * 10) : null,
    ramText: `${bytes(s.ram.used)} / ${bytes(s.ram.total, 0)}`, vram: s.gpu.vram_used_mb !== null && s.gpu.vram_total_mb ? r0((s.gpu.vram_used_mb / s.gpu.vram_total_mb) * 100) : null,
    vramText: s.gpu.vram_used_mb !== null ? `${num(s.gpu.vram_used_mb / 1024, 1)} / ${num((s.gpu.vram_total_mb ?? 0) / 1024, 0)} ${t("Go")}` : undefined,
  }));
  if (!snap) return null;
  return (
    <Card className="col-span-12 xl:col-span-8" title={t("Vue d'ensemble")} icon={<Zap size={16} />} actions={<span className="truncate text-xs text-muted">{snap.names}</span>}>
      <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
        <Gauge value={snap.cpu} label={t("CPU")} sub={snap.ghz ? `${snap.ghz} GHz` : undefined} />
        <Gauge value={snap.gpu} label={t("GPU")} color="var(--secondary)" sub={snap.clock ? `${snap.clock} MHz` : undefined} />
        <Gauge value={snap.ram} label={t("RAM")} color="#38bdf8" sub={snap.ramText} />
        <Gauge value={snap.vram} label={t("VRAM")} color="#a3e635" sub={snap.vramText} />
      </div>
      <div className="mt-6 grid grid-cols-1 gap-4 md:grid-cols-2">
        <div>
          <div className="mb-1 flex justify-between text-xs text-muted"><span>{t("CPU %")}</span><span>{t("10 dernières minutes")}</span></div>
          <Spark k="cpu" max={100} height={70} />
        </div>
        <div>
          <div className="mb-1 flex justify-between text-xs text-muted"><span>{t("GPU %")}</span><span>{snap.ok ? t("compteurs Windows") : t("indisponible")}</span></div>
          <Spark k="gpu" color="var(--secondary)" max={100} height={70} />
        </div>
      </div>
    </Card>
  );
}

function Temps() {
  const { cfg } = useConfig();
  const snap = useSnap((s) => ({ cpu: { temp: r0(s.cpu.temp), power: r0(s.cpu.power), voltage: s.cpu.voltage == null ? null : Math.round(s.cpu.voltage * 100) / 100 }, gpu: { temp: r0(s.gpu.temp), hotspot: r0(s.gpu.hotspot), mem_temp: r0(s.gpu.mem_temp), power: r0(s.gpu.power) } }));
  const cpuTempAlert = cfg?.hardware.cpu_temp_alert ?? 85;
  const gpuTempAlert = cfg?.hardware.gpu_temp_alert ?? 90;
  if (!snap) return null;
  return (
    <Card className="col-span-12 xl:col-span-4" title={t("Températures")} icon={<Thermometer size={16} />}>
      <div className="grid grid-cols-2 gap-3">
        <Stat label={t("CPU")} value={num(snap.cpu.temp, 0, "°C")} accent={tempColor(snap.cpu.temp, cpuTempAlert - 10, cpuTempAlert)} />
        <Stat label={t("GPU")} value={num(snap.gpu.temp, 0, "°C")} accent={tempColor(snap.gpu.temp, gpuTempAlert - 10, gpuTempAlert)} />
        <Stat label={t("Hotspot GPU")} value={num(snap.gpu.hotspot, 0, "°C")} accent={tempColor(snap.gpu.hotspot, 90, 100)} />
        <Stat label={t("Mémoire GPU")} value={num(snap.gpu.mem_temp, 0, "°C")} />
      </div>
      <div className="mt-4 space-y-2">
        <div className="flex justify-between text-xs text-muted"><span>{t("Consommation CPU")}</span><span className="text-fg">{num(snap.cpu.power, 0, "W")}</span></div>
        <div className="flex justify-between text-xs text-muted"><span>{t("Consommation GPU")}</span><span className="text-fg">{num(snap.gpu.power, 0, "W")}</span></div>
        <div className="flex justify-between text-xs text-muted"><span>{t("Tension CPU")}</span><span className="text-fg">{num(snap.cpu.voltage, 3, "V")}</span></div>
      </div>
      {snap.cpu.temp !== null && (
        <div className="mt-3">
          <Spark k="cpu_temp" color="#f59e0b" height={40} />
        </div>
      )}
    </Card>
  );
}

function Disks() {
  // to the nearest 100 MB: the free space moves all the time
  const snap = useSnap((s) => ({ disks: s.disks.map((d) => ({ mount: d.mount, name: d.name, total: d.total, free: Math.round(d.free / 1e8) * 1e8 })) }));
  if (!snap) return null;
  return (
    <Card className="col-span-12 md:col-span-6 xl:col-span-4" title={t("Stockage")} icon={<HardDrive size={16} />}>
      <div className="space-y-3">
        {snap.disks.map((d) => {
          const used = d.total - d.free;
          return (
            <button key={d.mount} onClick={() => openStorage(d.mount)} title={t("Analyser ce disque")} className="block w-full rounded-lg p-1.5 text-left transition hover:bg-white/5">
              <div className="mb-1 flex justify-between text-sm"><span>{d.mount} <span className="text-muted">{d.name}</span></span>{used / d.total > 0.9 ? <span className="flex items-center gap-1.5 text-badtext"><TriangleAlert size={13} />{t("Presque plein : {0} libres", bytes(d.free, 0))}</span> : <span className="text-muted">{t("{0} libres", bytes(d.free, 0))}</span>}</div>
              <Bar value={used} max={d.total} color={used / d.total > 0.9 ? "var(--danger)" : "var(--primary)"} />
            </button>
          );
        })}
      </div>
    </Card>
  );
}

function Net() {
  const snap = useSnap((s) => ({ net_rx_bps: s.net_rx_bps, net_tx_bps: s.net_tx_bps, latency_ms: r0(s.latency_ms), latency_host: s.latency_host, net: s.net.slice(0, 1).map((n) => ({ name: n.name, ips: n.ips })) }));
  if (!snap) return null;
  return (
    <Card className="col-span-12 md:col-span-6 xl:col-span-4" title={t("Réseau")} icon={<Network size={16} />}>
      <div className="grid grid-cols-3 gap-3">
        <Stat label={t("Réception")} value={rate(snap.net_rx_bps)} />
        <Stat label={t("Envoi")} value={rate(snap.net_tx_bps)} />
        <Stat label={t("Latence")} value={num(snap.latency_ms, 0, "ms")} sub={snap.latency_host || "—"} />
      </div>
      <div className="mt-3">
        <Spark k="rx" color="#38bdf8" height={50} />
      </div>
      <div className="mt-2 text-xs text-muted">{snap.net[0] ? `${snap.net[0].name} · ${snap.net[0].ips.join(", ")}` : ""}</div>
    </Card>
  );
}

function Fans() {
  const snap = useSnap((s) => ({ lhm_ok: s.lhm_ok, fans: s.fans.slice(0, 8).map((f) => ({ ...f, value: f.value == null ? null : Math.round(f.value / 10) * 10 })) }));
  if (!snap) return null;
  return (
    <Card className="col-span-12 xl:col-span-4" title={t("Ventilateurs")} icon={<Fan size={16} />}>
      {snap.fans.length === 0 ? (
        <p className="text-sm text-muted">{snap.lhm_ok ? t("Aucun ventilateur exposé par les capteurs.") : t("Lecture des ventilateurs indisponible sans LibreHardwareMonitor.")}</p>
      ) : (
        <div className="grid grid-cols-2 gap-2">
          {snap.fans.slice(0, 8).map((f) => (
            <div key={f.id || f.name + f.hardware} className="flex justify-between rounded-lg bg-panel2/60 px-3 py-2 text-sm"><span className="truncate text-muted">{f.name}</span><span className="tabular-nums">{num(f.value, 0, "RPM")}</span></div>
          ))}
        </div>
      )}
    </Card>
  );
}

/** State of the PC, shown on the home page under the last game. */
export default function Dashboard({ go }: { go: (p: PageId) => void }) {
  const lhm = useSnap((s) => ({ ok: s.lhm_ok, error: s.lhm_error }));
  const { cfg } = useConfig();
  const { push } = useToast();
  const [diag] = useLoad(() => call<ModuleDiag[]>("diagnostics"), [], 30000);
  if (!lhm) return <p className="text-sm text-muted">{t("Lecture des capteurs…")}</p>;

  return (
    <>
      {!lhm.ok && (
        <div className="mb-4">
          <Notice kind="warn" title={t("Températures, consommation et ventilateurs indisponibles")}>{t("Ces capteurs viennent de LibreHardwareMonitor, qui n'est pas joignable ({0}). La charge CPU/GPU, la RAM, la VRAM, les disques et le réseau restent mesurés par Windows.", lhm.error)}{" "}<button className="underline" onClick={() => go("hardware")}>{t("Configurer dans Matériel")}</button>
          </Notice>
        </div>
      )}

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Overview />
        <Temps />
        <Disks />
        <Net />
        <Fans />

        <Card className="col-span-12 xl:col-span-8" title={t("État des modules")} icon={<Cpu size={16} />}>
          <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
            {(diag ?? []).map((d) => (
              <div key={d.module} className="flex items-start justify-between gap-3 rounded-lg bg-panel2/50 px-3 py-2">
                <div className="min-w-0">
                  <div className="text-sm">{d.module}</div>
                  <div className="truncate text-xs text-muted" title={d.detail}>{d.detail}</div>
                </div>
                <StatusBadge status={d.status as Avail} />
              </div>
            ))}
            {!diag && <p className="text-sm text-muted">{t("Vérification des modules…")}</p>}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title={t("Raccourcis")} icon={<MemoryStick size={16} />}>
          <div className="flex flex-wrap gap-2">
            {(cfg?.dashboard_shortcuts ?? []).map((s) => (
              <Button key={s.label + s.target} icon={<ExternalLink size={14} />} onClick={() => call("open_target", { target: s.target }).catch((e) => push("error", String(e)))}>
                {tr(s.label)}
              </Button>
            ))}
            <Button kind="ghost" onClick={() => go("settings")}>{t("Modifier…")}</Button>
          </div>
        </Card>
      </div>
    </>
  );
}
