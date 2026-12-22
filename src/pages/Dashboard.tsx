import { Cpu, ExternalLink, Fan, HardDrive, MemoryStick, Network, Thermometer, TriangleAlert, Zap } from "lucide-react";
import type { PageId } from "../App";
import { Bar, Button, Card, Gauge, Notice, Spark, Stat, StatusBadge, type Avail } from "../components/ui";
import { call, type ModuleDiag, openStorage } from "../lib/api";
import { bytes, num, rate, tempColor } from "../lib/format";
import { useConfig, useLive, useLoad, useToast } from "../lib/store";

/** State of the PC, shown on the home page under the last game. */
export default function Dashboard({ go }: { go: (p: PageId) => void }) {
  const { snap, recent } = useLive();
  const { cfg } = useConfig();
  const { push } = useToast();
  const [diag] = useLoad(() => call<ModuleDiag[]>("diagnostics"), [], 30000);

  if (!snap) {
    return <p className="text-sm text-muted">Lecture des capteurs…</p>;
  }
  const cpuTempAlert = cfg?.hardware.cpu_temp_alert ?? 85;
  const gpuTempAlert = cfg?.hardware.gpu_temp_alert ?? 90;
  const avgFreq = snap.cpu.freq_mhz.length ? snap.cpu.freq_mhz.reduce((a, b) => a + b, 0) / snap.cpu.freq_mhz.length : null;
  const vramPct = snap.gpu.vram_used_mb !== null && snap.gpu.vram_total_mb ? (snap.gpu.vram_used_mb / snap.gpu.vram_total_mb) * 100 : null;

  return (
    <>
      {!snap.lhm_ok && (
        <div className="mb-4">
          <Notice kind="warn" title="Températures, consommation et ventilateurs indisponibles">
            Ces capteurs viennent de LibreHardwareMonitor, qui n'est pas joignable ({snap.lhm_error}). La charge CPU/GPU, la RAM, la VRAM, les disques et le réseau restent mesurés par Windows.{" "}
            <button className="underline" onClick={() => go("hardware")}>Configurer dans Matériel</button>
          </Notice>
        </div>
      )}

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12 xl:col-span-8" title="Vue d'ensemble" icon={<Zap size={16} />} actions={<span className="truncate text-xs text-muted">{snap.cpu.name} · {snap.gpu.name || "GPU"}</span>}>
          <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
            <Gauge value={snap.cpu.load} label="CPU" sub={avgFreq ? `${num(avgFreq / 1000, 2)} GHz` : undefined} />
            <Gauge value={snap.gpu.load} label="GPU" color="var(--secondary)" sub={snap.gpu.core_clock ? `${num(snap.gpu.core_clock)} MHz` : undefined} />
            <Gauge value={snap.ram.percent} label="RAM" color="#38bdf8" sub={`${bytes(snap.ram.used)} / ${bytes(snap.ram.total, 0)}`} />
            <Gauge value={vramPct} label="VRAM" color="#a3e635" sub={snap.gpu.vram_used_mb !== null ? `${num((snap.gpu.vram_used_mb ?? 0) / 1024, 1)} / ${num((snap.gpu.vram_total_mb ?? 0) / 1024, 0)} Go` : undefined} />
          </div>
          <div className="mt-6 grid grid-cols-1 gap-4 md:grid-cols-2">
            <div>
              <div className="mb-1 flex justify-between text-xs text-muted"><span>CPU %</span><span>10 dernières minutes</span></div>
              <Spark data={recent as unknown as Record<string, unknown>[]} k="cpu" max={100} height={70} />
            </div>
            <div>
              <div className="mb-1 flex justify-between text-xs text-muted"><span>GPU %</span><span>{snap.gpu_counters_ok ? "compteurs Windows" : "indisponible"}</span></div>
              <Spark data={recent as unknown as Record<string, unknown>[]} k="gpu" color="var(--secondary)" max={100} height={70} />
            </div>
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title="Températures" icon={<Thermometer size={16} />}>
          <div className="grid grid-cols-2 gap-3">
            <Stat label="CPU" value={num(snap.cpu.temp, 0, "°C")} accent={tempColor(snap.cpu.temp, cpuTempAlert - 10, cpuTempAlert)} />
            <Stat label="GPU" value={num(snap.gpu.temp, 0, "°C")} accent={tempColor(snap.gpu.temp, gpuTempAlert - 10, gpuTempAlert)} />
            <Stat label="Hotspot GPU" value={num(snap.gpu.hotspot, 0, "°C")} accent={tempColor(snap.gpu.hotspot, 90, 100)} />
            <Stat label="Mémoire GPU" value={num(snap.gpu.mem_temp, 0, "°C")} />
          </div>
          <div className="mt-4 space-y-2">
            <div className="flex justify-between text-xs text-muted"><span>Consommation CPU</span><span className="text-fg">{num(snap.cpu.power, 0, "W")}</span></div>
            <div className="flex justify-between text-xs text-muted"><span>Consommation GPU</span><span className="text-fg">{num(snap.gpu.power, 0, "W")}</span></div>
            <div className="flex justify-between text-xs text-muted"><span>Tension CPU</span><span className="text-fg">{num(snap.cpu.voltage, 3, "V")}</span></div>
          </div>
          {snap.cpu.temp !== null && (
            <div className="mt-3">
              <Spark data={recent as unknown as Record<string, unknown>[]} k="cpu_temp" color="#f59e0b" height={40} />
            </div>
          )}
        </Card>

        <Card className="col-span-12 md:col-span-6 xl:col-span-4" title="Stockage" icon={<HardDrive size={16} />}>
          <div className="space-y-3">
            {snap.disks.map((d) => {
              const used = d.total - d.free;
              return (
                <button key={d.mount} onClick={() => openStorage(d.mount)} title="Analyser ce disque" className="block w-full rounded-lg p-1.5 text-left transition hover:bg-white/5">
                  <div className="mb-1 flex justify-between text-sm"><span>{d.mount} <span className="text-muted">{d.name}</span></span>{used / d.total > 0.9 ? <span className="flex items-center gap-1.5 text-badtext"><TriangleAlert size={13} />Presque plein : {bytes(d.free, 0)} libres</span> : <span className="text-muted">{bytes(d.free, 0)} libres</span>}</div>
                  <Bar value={used} max={d.total} color={used / d.total > 0.9 ? "var(--danger)" : "var(--primary)"} />
                </button>
              );
            })}
          </div>
        </Card>

        <Card className="col-span-12 md:col-span-6 xl:col-span-4" title="Réseau" icon={<Network size={16} />}>
          <div className="grid grid-cols-3 gap-3">
            <Stat label="Réception" value={rate(snap.net_rx_bps)} />
            <Stat label="Envoi" value={rate(snap.net_tx_bps)} />
            <Stat label="Latence" value={num(snap.latency_ms, 0, "ms")} sub={snap.latency_host || "—"} />
          </div>
          <div className="mt-3">
            <Spark data={recent as unknown as Record<string, unknown>[]} k="rx" color="#38bdf8" height={50} />
          </div>
          <div className="mt-2 text-xs text-muted">{snap.net[0] ? `${snap.net[0].name} · ${snap.net[0].ips.join(", ")}` : ""}</div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title="Ventilateurs" icon={<Fan size={16} />}>
          {snap.fans.length === 0 ? (
            <p className="text-sm text-muted">{snap.lhm_ok ? "Aucun ventilateur exposé par les capteurs." : "Lecture des ventilateurs indisponible sans LibreHardwareMonitor."}</p>
          ) : (
            <div className="grid grid-cols-2 gap-2">
              {snap.fans.slice(0, 8).map((f) => (
                <div key={f.id || f.name + f.hardware} className="flex justify-between rounded-lg bg-panel2/60 px-3 py-2 text-sm"><span className="truncate text-muted">{f.name}</span><span className="tabular-nums">{num(f.value, 0, "RPM")}</span></div>
              ))}
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-8" title="État des modules" icon={<Cpu size={16} />}>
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
            {!diag && <p className="text-sm text-muted">Vérification des modules…</p>}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-4" title="Raccourcis" icon={<MemoryStick size={16} />}>
          <div className="flex flex-wrap gap-2">
            {(cfg?.dashboard_shortcuts ?? []).map((s) => (
              <Button key={s.label + s.target} icon={<ExternalLink size={14} />} onClick={() => call("open_target", { target: s.target }).catch((e) => push("error", String(e)))}>
                {s.label}
              </Button>
            ))}
            <Button kind="ghost" onClick={() => go("settings")}>Modifier…</Button>
          </div>
        </Card>
      </div>
    </>
  );
}
