import { useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Activity, BarChart3, Download, GitCompare, Timer } from "lucide-react";
import { CartesianGrid, Legend, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Button, Card, Empty, PageHeader, Tabs } from "../components/ui";
import { call, type PlayTime, type Session, type StatPoint } from "../lib/api";
import { dateTime, duration, num } from "../lib/format";
import { useAction, useConfig, useLoad } from "../lib/store";
import { locale, t } from "../lib/i18n";

type Range = "1h" | "24h" | "7d" | "30d";
const RANGES: Record<Range, { ms: number; bucket: number; label: string }> = {
  "1h": { ms: 3600e3, bucket: 30e3, label: t("1 heure") },
  "24h": { ms: 86400e3, bucket: 600e3, label: t("Jour") },
  "7d": { ms: 7 * 86400e3, bucket: 3600e3, label: t("Semaine") },
  "30d": { ms: 30 * 86400e3, bucket: 4 * 3600e3, label: t("Mois") },
};

const METRICS: { key: keyof StatPoint; label: string; color: string; unit: string }[] = [
  { key: "cpu_load", label: "CPU %", color: "#ff3b5c", unit: "%" },
  { key: "gpu_load", label: "GPU %", color: "#7c5cff", unit: "%" },
  { key: "ram_pct", label: "RAM %", color: "#38bdf8", unit: "%" },
  { key: "cpu_temp", label: "CPU °C", color: "#f59e0b", unit: "°C" },
  { key: "gpu_temp", label: "GPU °C", color: "#a3e635", unit: "°C" },
  { key: "cpu_power", label: "CPU W", color: "#fb7185", unit: "W" },
  { key: "gpu_power", label: "GPU W", color: "#c084fc", unit: "W" },
  { key: "vram_mb", label: t("VRAM Mo"), color: "#2dd4bf", unit: t("Mo") },
  { key: "cpu_clock", label: "CPU MHz", color: "#fbbf24", unit: "MHz" },
  { key: "gpu_clock", label: "GPU MHz", color: "#818cf8", unit: "MHz" },
];

export default function Statistics() {
  const { cfg } = useConfig();
  const { run, busy } = useAction();
  const [range, setRange] = useState<Range>("24h");
  const [shown, setShown] = useState<string[]>(["cpu_load", "gpu_load", "cpu_temp", "gpu_temp"]);
  const [cmp, setCmp] = useState<number[]>([]);
  const r = RANGES[range];
  const [points] = useLoad(() => { const to = Date.now(); return call<StatPoint[]>("stats_history", { from: to - r.ms, to, bucketMs: r.bucket }); }, [range]);
  const [sessions] = useLoad(() => call<Session[]>("stats_sessions", { limit: 100 }), []);
  const [play] = useLoad(() => call<PlayTime[]>("stats_playtime", { since: Date.now() - r.ms }), [range]);

  const data = useMemo(() => (points ?? []).map((p) => ({ ...p, t: p.ts })), [points]);
  const fmtT = (t: number) => new Date(t).toLocaleString(locale(), range === "1h" || range === "24h" ? { hour: "2-digit", minute: "2-digit" } : { day: "2-digit", month: "2-digit", hour: "2-digit" });
  const avg = (k: keyof StatPoint) => { const v = (points ?? []).map((p) => p[k] as number | null).filter((x): x is number => x !== null); return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null; };
  const max = (k: keyof StatPoint) => { const v = (points ?? []).map((p) => p[k] as number | null).filter((x): x is number => x !== null); return v.length ? Math.max(...v) : null; };

  const exportCsv = async () => {
    const path = await save({ defaultPath: `mcc-stats-${new Date().toISOString().slice(0, 10)}.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (!path) return;
    const to = Date.now();
    run("csv", () => call<number>("stats_export", { from: to - r.ms, to, path }), (n) => t("{0} lignes exportées", n));
  };
  const cmpSessions = (sessions ?? []).filter((s) => cmp.includes(s.id));

  return (
    <>
      <PageHeader
        title={t("Statistiques")}
        subtitle={t("Échantillon toutes les {0} s · conservation {1} jours (SQLite)", cfg?.stats.sample_interval_s ?? "?", cfg?.stats.retention_days ?? "?")}
        icon={<BarChart3 />}
        actions={<Button icon={<Download size={15} />} busy={busy === "csv"} onClick={exportCsv}>{t("Exporter en CSV")}</Button>}
      />
      <Tabs<Range> value={range} onChange={setRange} tabs={(Object.keys(RANGES) as Range[]).map((k) => ({ id: k, label: RANGES[k].label }))} />

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12" title={t("Historique")} icon={<Activity size={16} />}>
          <div className="mb-3 flex flex-wrap gap-2">
            {METRICS.map((m) => (
              <button key={m.key} onClick={() => setShown(shown.includes(m.key) ? shown.filter((x) => x !== m.key) : [...shown, m.key])} className={`rounded-lg border px-2.5 py-1 text-xs ${shown.includes(m.key) ? "border-transparent text-black" : "border-line text-muted"}`} style={shown.includes(m.key) ? { background: m.color } : undefined}>{m.label}</button>
            ))}
          </div>
          {data.length === 0 ? <Empty title={t("Pas encore de données sur cette période")} /> : (
            <div className="h-80">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart data={data} margin={{ top: 5, right: 10, bottom: 0, left: -10 }}>
                  <CartesianGrid stroke="rgba(255,255,255,0.06)" />
                  <XAxis dataKey="t" type="number" domain={["dataMin", "dataMax"]} tickFormatter={fmtT} tick={{ fill: "#8a90a2", fontSize: 11 }} />
                  <YAxis tick={{ fill: "#8a90a2", fontSize: 11 }} />
                  <Tooltip contentStyle={{ background: "#151821", border: "1px solid rgba(255,255,255,.1)", borderRadius: 8 }} labelFormatter={(l) => dateTime(Number(l))} formatter={(v) => (typeof v === "number" ? v.toFixed(1) : String(v))} />
                  <Legend />
                  {METRICS.filter((m) => shown.includes(m.key)).map((m) => (
                    <Line key={m.key} dataKey={m.key} name={m.label} stroke={m.color} dot={false} strokeWidth={1.6} isAnimationActive={false} connectNulls />
                  ))}
                </LineChart>
              </ResponsiveContainer>
            </div>
          )}
          <div className="mt-4 grid grid-cols-2 gap-3 md:grid-cols-5">
            {METRICS.slice(0, 5).map((m) => (
              <div key={m.key} className="rounded-xl bg-panel2/50 p-3 text-sm">
                <div className="text-xs text-muted">{m.label}</div>
                <div>{t("moy.")}{" "}<b>{num(avg(m.key), 0)}</b>{" "}{t("· max")}{" "}<b>{num(max(m.key), 0)}</b></div>
              </div>
            ))}
          </div>
        </Card>

        <Card className="col-span-12 xl:col-span-5" title={t("Temps de jeu — {0}", r.label.toLowerCase())} icon={<Timer size={16} />}>
          {!play?.length ? <Empty title={t("Aucune session de jeu enregistrée")} /> : (
            <div className="space-y-2">
              {play.map((p) => {
                const top = play[0].total_ms || 1;
                return (
                  <div key={p.game_id}>
                    <div className="flex justify-between text-sm"><span>{p.name || p.game_id}</span><span className="text-muted">{t("{0} · {1} session(s)", duration(p.total_ms), p.sessions)}</span></div>
                    <div className="mt-1 h-1.5 rounded-full bg-white/7"><div className="h-full rounded-full bg-primary" style={{ width: `${(p.total_ms / top) * 100}%` }} /></div>
                  </div>
                );
              })}
            </div>
          )}
        </Card>

        <Card className="col-span-12 xl:col-span-7" title={t("Sessions (cochez-en deux pour comparer)")} icon={<GitCompare size={16} />}>
          {!sessions?.length ? <Empty title={t("Aucune session")} /> : (
            <div className="max-h-[380px] overflow-y-auto">
              <table className="w-full text-sm">
                <thead className="sticky top-0 bg-panel text-xs text-muted"><tr className="text-left"><th className="py-1.5"></th><th>{t("Jeu")}</th><th>{t("Début")}</th><th className="text-right">{t("Durée")}</th><th className="text-right">{t("CPU moy.")}</th><th className="text-right">{t("GPU moy.")}</th><th className="text-right">{t("CPU max °C")}</th><th className="text-right">{t("GPU max °C")}</th></tr></thead>
                <tbody>
                  {sessions.map((s) => (
                    <tr key={s.id} className="border-t border-line/60">
                      <td className="py-1.5"><input type="checkbox" checked={cmp.includes(s.id)} onChange={(e) => setCmp(e.target.checked ? [...cmp.slice(-1), s.id] : cmp.filter((x) => x !== s.id))} /></td>
                      <td>{s.name}{s.kind === "remoteplay" && <span className="ml-1 text-xs text-sky-300">{t("Remote Play")}</span>}</td>
                      <td className="text-muted">{dateTime(s.start)}</td>
                      <td className="text-right">{s.end ? duration(s.end - s.start) : t("en cours")}</td>
                      <td className="text-right tabular-nums">{num(s.avg_cpu, 0, "%")}</td><td className="text-right tabular-nums">{num(s.avg_gpu, 0, "%")}</td>
                      <td className="text-right tabular-nums">{num(s.max_cpu_temp, 0)}</td><td className="text-right tabular-nums">{num(s.max_gpu_temp, 0)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {cmpSessions.length === 2 && (
            <div className="mt-4 grid grid-cols-3 gap-2 rounded-xl border border-primary/30 p-3 text-sm">
              <div className="text-muted">{t("Comparaison")}</div><div className="font-medium">{cmpSessions[0].name}</div><div className="font-medium">{cmpSessions[1].name}</div>
              {([[t("Durée"), (s: Session) => (s.end ? duration(s.end - s.start) : "—")], [t("CPU moyen"), (s: Session) => num(s.avg_cpu, 1, "%")], [t("GPU moyen"), (s: Session) => num(s.avg_gpu, 1, "%")], ["CPU max", (s: Session) => num(s.max_cpu_temp, 0, "°C")], ["GPU max", (s: Session) => num(s.max_gpu_temp, 0, "°C")]] as const).map(([l, f]) => (
                <div key={l} className="contents"><div className="text-muted">{l}</div><div>{f(cmpSessions[0])}</div><div>{f(cmpSessions[1])}</div></div>
              ))}
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
