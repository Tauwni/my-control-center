// Electricity used by the PC: live, history, cost, per game, monthly review.
import { useState, type ReactNode } from "react";
import { Bar, BarChart, CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { CalendarDays, ChevronLeft, ChevronRight, Euro, Gamepad2, History, Plug, PlugZap, Plus, Thermometer, Trash2 } from "lucide-react";
import { Button, Card, Empty, Field, Notice, PageHeader, Stat, Tabs } from "../components/ui";
import { Spark } from "../components/Spark";
import { call, type MonthReport, type MonthStats, type PowerCfg, type PowerReport, type PowerSummary, type Snapshot } from "../lib/api";
import { duration, num } from "../lib/format";
import { liveWatts, priceOutdated, validRange } from "../lib/power";
import { useConfig, useLoad } from "../lib/store";
import { useSnap } from "../lib/live";
import { locale, t } from "../lib/i18n";

/** Checked with the colour-blindness validator on the dark panels; the estimated part is also hatched. */
const CPU = "#e5484d", GPU = "#7c6cf0", OTHER = "#2f9e8f";
const PARTS = [
  { key: "cpu", label: t("Processeur (mesuré)"), color: CPU, fill: CPU },
  { key: "gpu", label: t("Carte graphique (mesurée)"), color: GPU, fill: GPU },
  { key: "other", label: t("Reste du PC (estimé)"), color: OTHER, fill: "url(#estimated)" },
] as const;

type Period = "day" | "week" | "month" | "year";
const PERIODS: { id: Period; label: string }[] = [{ id: "day", label: t("24 heures") }, { id: "week", label: t("7 jours") }, { id: "month", label: t("30 jours") }, { id: "year", label: t("12 mois") }];

const kwh = (v: number | null | undefined) => num(v, v != null && v < 10 ? 2 : 1, "kWh");
const euro = (v: number | null | undefined) => (v == null ? "—" : v.toLocaleString(locale(), { style: "currency", currency: "EUR" }));
const bucketName = (ts: number, p: Period, long = false) =>
  new Date(ts).toLocaleString(locale(), p === "day" ? { hour: "2-digit", minute: "2-digit" } : p === "year" ? { month: long ? "long" : "short", ...(long ? { year: "numeric" } : {}) } : long ? { weekday: "long", day: "numeric", month: "long" } : { day: "numeric", month: "short" });

function Swatch({ i }: { i: number }) {
  return <span className="inline-block h-2.5 w-2.5 shrink-0 rounded-sm" style={i === 2 ? { background: `repeating-linear-gradient(45deg, ${OTHER} 0 2px, color-mix(in srgb, ${OTHER} 35%, transparent) 2px 4px)` } : { background: PARTS[i].color }} />;
}

export default function Power() {
  const { cfg } = useConfig();
  const [period, setPeriod] = useState<Period>("day");
  const [r] = useLoad(() => call<PowerReport>("power_report", { period }), [period], 30000);
  const [sum] = useLoad(() => call<PowerSummary>("power_summary"), [cfg?.power.base_w], 60000);
  if (!cfg) return null;
  const total = r ? r.measured_kwh + r.other_kwh : null;

  return (
    <>
      <PageHeader title={t("Consommation")} subtitle={t("Électricité utilisée par la tour. L'écran n'est pas compté.")} icon={<PlugZap />} />
      <Live cfg={cfg.power} />

      <Tabs<Period> value={period} onChange={setPeriod} tabs={PERIODS} />
      <div className="grid grid-cols-12 gap-[var(--gap)]">
        <Card className="col-span-12" title={t("Historique")} icon={<History size={16} />}>
          {!r ? <p className="text-sm text-muted">{t("Chargement…")}</p> : !r.ms ? (
            <Empty title={t("Pas encore de mesure sur cette période")}>
              {r.missing_ms > 0 ? t("Le PC était allumé, mais la puissance du processeur n'était pas lisible : LibreHardwareMonitor doit tourner (page Matériel).") : t("Laissez l'application ouverte, même réduite : elle mesure la consommation toutes les quelques secondes.")}
            </Empty>
          ) : (
            <>
              <div className="mb-5 grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-6">
                <Stat label={t("Énergie")} value={kwh(total)} sub={t("dont {0} mesurés", kwh(r.measured_kwh))} />
                <Stat label={t("Coût")} value={euro(r.cost)} sub={t("{0} mesurées", duration(r.ms))} />
                <Stat label={t("Moyenne")} value={num(r.avg_w, 0, "W")} />
                <Stat label={t("Pic")} value={num(r.peak_w, 0, "W")} />
                <Stat label={t("Au repos")} value={num(r.idle_w, 0, "W")} sub={t("hors jeu, peu utilisé")} />
                <Stat label={t("En jeu")} value={num(r.game_w, 0, "W")} />
              </div>
              <Bars r={r} period={period} />
              {r.missing_ms > 60_000 && <p className="mt-3 text-xs text-muted">{t("{0} d'utilisation sans mesure du processeur (LibreHardwareMonitor arrêté) : non comptées.", duration(r.missing_ms))}</p>}
            </>
          )}
        </Card>

        <Games r={r} />
        <Month />
        <Supply s={sum} cfg={cfg.power} />
        <Price />
        <LongTerm s={sum} />
      </div>
    </>
  );
}

function Live({ cfg }: { cfg: PowerCfg }) {
  const snap = useSnap((s) => ({ cpu: { power: s.cpu.power }, gpu: { power: s.gpu.power } }));
  if (!snap) return null;
  const w = liveWatts(snap as Pick<Snapshot, "cpu" | "gpu">, cfg);
  return (
    <Card className="mb-[var(--gap)]" title={t("En ce moment")} icon={<Plug size={16} />}>
      {!w ? (
        <Notice kind="warn" title={t("Puissance non lisible")}>{snap.cpu.power == null ? t("La puissance du processeur vient de LibreHardwareMonitor, qui ne répond pas. Page Matériel pour le lancer.") : t("La carte graphique ne donne pas sa puissance.")}</Notice>
      ) : (
        <div className="grid grid-cols-1 items-center gap-6 lg:grid-cols-[auto_1fr_1fr]">
          <div>
            <div className="font-display text-5xl font-bold tabular-nums">{num(w.total, 0)}<span className="ml-1 text-2xl text-muted">W</span></div>
            <div className="mt-1 text-xs text-muted">{t("à la prise, environ")}</div>
          </div>
          <div className="space-y-2 text-sm">
            <div className="flex h-3 gap-0.5 overflow-hidden rounded-full" aria-hidden>
              {PARTS.map((p, i) => <div key={p.key} style={{ width: `${(w[p.key] / w.total) * 100}%`, background: i === 2 ? `repeating-linear-gradient(45deg, ${OTHER} 0 3px, color-mix(in srgb, ${OTHER} 35%, transparent) 3px 6px)` : p.color }} />)}
            </div>
            {PARTS.map((p, i) => <div key={p.key} className="flex items-center gap-2"><Swatch i={i} /><span className="flex-1 text-muted">{p.label}</span><span className="tabular-nums">{num(w[p.key], 0, "W")}</span></div>)}
          </div>
          <div>
            <div className="mb-1 flex justify-between text-xs text-muted"><span>{t("Processeur + carte graphique")}</span><span>{t("10 dernières minutes")}</span></div>
            <Spark k="watts" color={GPU} height={80} />
          </div>
        </div>
      )}
    </Card>
  );
}

const tip = { background: "#151821", border: "1px solid rgba(255,255,255,.1)", borderRadius: 8, padding: "8px 12px", fontSize: 12 };

function Bars({ r, period }: { r: PowerReport; period: Period }) {
  return (
    <div>
      <div className="mb-2 flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted">{PARTS.map((p, i) => <span key={p.key} className="flex items-center gap-1.5"><Swatch i={i} />{p.label}</span>)}<span className="ml-auto">{t("kWh")}</span></div>
      <div className="h-64">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={r.buckets} margin={{ top: 5, right: 0, bottom: 0, left: -14 }} barCategoryGap="22%">
            <defs>
              <pattern id="estimated" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill={OTHER} opacity=".35" /><rect width="3" height="6" fill={OTHER} /></pattern>
            </defs>
            <CartesianGrid stroke="rgba(255,255,255,0.06)" vertical={false} />
            <XAxis dataKey="ts" tickFormatter={(t) => bucketName(t, period)} tick={{ fill: "#8a90a2", fontSize: 11 }} axisLine={false} tickLine={false} minTickGap={14} />
            <YAxis tick={{ fill: "#8a90a2", fontSize: 11 }} axisLine={false} tickLine={false} tickFormatter={(v) => num(v, v < 1 && v > 0 ? 2 : 1)} />
            <Tooltip cursor={{ fill: "rgba(255,255,255,.05)" }} content={({ active, payload }) => {
              const b = payload?.[0]?.payload as PowerReport["buckets"][number] | undefined;
              if (!active || !b) return null;
              return (
                <div style={tip} className="space-y-1 shadow-xl">
                  <div className="font-semibold">{bucketName(b.ts, period, true)}</div>
                  {!b.ms ? <div className="text-muted">{t("Aucune mesure")}</div> : <>
                    {PARTS.map((p, i) => <div key={p.key} className="flex items-center gap-2"><Swatch i={i} /><span className="flex-1 pr-4 text-muted">{p.label}</span><span className="tabular-nums">{num(b[p.key], 2)}</span></div>)}
                    <div className="border-t border-line pt-1">{kwh(b.cpu + b.gpu + b.other)} · {euro(b.cost)} · {duration(b.ms)}</div>
                  </>}
                </div>
              );
            }} />
            {PARTS.map((p, i) => <Bar key={p.key} dataKey={p.key} stackId="a" fill={p.fill} stroke="#14171f" strokeWidth={1} radius={i === 2 ? [4, 4, 0, 0] : 0} maxBarSize={34} isAnimationActive={false} />)}
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}

function Games({ r }: { r: PowerReport | null }) {
  return (
    <Card className="col-span-12 xl:col-span-7" title={t("Par jeu")} icon={<Gamepad2 size={16} />}>
      {!r?.games.length ? <Empty title={t("Aucune partie mesurée sur cette période")} /> : (
        <>
          <table className="w-full text-sm">
            <thead><tr className="text-left text-xs text-muted"><th className="pb-2">{t("Jeu")}</th><th className="text-right">{t("Temps")}</th><th className="text-right">{t("Énergie")}</th><th className="text-right">{t("Coût")}</th><th className="text-right">{t("CPU + GPU")}</th><th className="text-right">{t("FPS moyen")}</th><th className="text-right">{t("FPS par watt")}</th></tr></thead>
            <tbody>
              {r.games.map((g) => (
                <tr key={g.game_id} className="border-t border-line/50 tabular-nums">
                  <td className="max-w-44 truncate py-2 pr-3">{g.name}</td><td className="text-right">{duration(g.ms)}</td><td className="text-right">{kwh(g.kwh)}</td><td className="text-right">{euro(g.cost)}</td>
                  <td className="text-right">{num(g.avg_w, 0, "W")}</td><td className="text-right">{num(g.avg_fps, 0)}</td><td className="text-right">{num(g.fps_per_w, 2)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="mt-3 text-xs text-muted">{t("Énergie et coût : tour complète, estimation comprise. FPS par watt : puissance mesurée du processeur et de la carte graphique. Si deux jeux tournent ensemble, l'énergie est partagée.")}</p>
        </>
      )}
    </Card>
  );
}

function Month() {
  const now = new Date();
  const [back, setBack] = useState(0);
  const d = new Date(now.getFullYear(), now.getMonth() - back, 1);
  const [m] = useLoad(() => call<MonthReport>("power_month", { year: d.getFullYear(), month: d.getMonth() + 1 }), [back], 60000);
  const name = (x: Date) => x.toLocaleDateString(locale(), { month: "long", year: "numeric" });
  const prevName = new Date(d.getFullYear(), d.getMonth() - 1, 1).toLocaleDateString(locale(), { month: "long" });
  const diff = (f: (s: MonthStats) => number, has: (s: MonthStats) => boolean) => {
    if (!m || !has(m.cur)) return null;
    if (!has(m.prev) || !f(m.prev)) return t("pas de données en {0}", prevName);
    const p = Math.round((f(m.cur) / f(m.prev) - 1) * 100);
    return t("{0}{1} % par rapport à {2}", p > 0 ? "+" : "", p, prevName);
  };
  const line = (label: string, value: ReactNode, sub?: ReactNode) => <div className="flex items-baseline justify-between gap-4 border-t border-line/50 py-2.5 first:border-0"><span className="text-sm text-muted">{label}</span><span className="min-w-0 text-right"><b className="block truncate">{value}</b>{sub && <span className="text-xs text-muted">{sub}</span>}</span></div>;
  return (
    <Card className="col-span-12 xl:col-span-5" title={t("Bilan : {0}", name(d))} icon={<CalendarDays size={16} />}
      actions={<><Button small kind="ghost" title={t("Mois précédent")} icon={<ChevronLeft size={14} />} onClick={() => setBack(back + 1)} /><Button small kind="ghost" title={t("Mois suivant")} icon={<ChevronRight size={14} />} disabled={back === 0} onClick={() => setBack(back - 1)} /></>}>
      {!m ? <p className="text-sm text-muted">{t("Chargement…")}</p> : !m.cur.play_ms && !m.cur.ms ? <Empty title={t("Rien d'enregistré ce mois-là")} /> : (
        <>
          {line(t("Heures jouées"), duration(m.cur.play_ms), diff((s) => s.play_ms, (s) => s.play_ms > 0))}
          {line(t("Jeu préféré"), m.cur.top_game?.[0] ?? "—", m.cur.top_game && duration(m.cur.top_game[1]))}
          {line(t("Meilleurs FPS moyens"), m.cur.best_fps ? `${num(m.cur.best_fps[1], 0)} FPS` : "—", m.cur.best_fps ? m.cur.best_fps[0] : t("au moins 10 minutes de mesure"))}
          {line(t("Énergie"), m.cur.ms ? kwh(m.cur.kwh) : "—", diff((s) => s.kwh, (s) => s.ms > 0))}
          {line(t("Coût"), m.cur.ms ? euro(m.cur.cost) : "—", diff((s) => s.cost, (s) => s.ms > 0))}
          {m.partial && <p className="mt-2 text-xs text-muted">{t("Mois en cours : comparé à la même durée du mois précédent.")}</p>}
        </>
      )}
    </Card>
  );
}

function Supply({ s, cfg }: { s: PowerSummary | null; cfg: PowerCfg }) {
  const p = s?.psu;
  return (
    <Card className="col-span-12 xl:col-span-5" title={t("Alimentation conseillée")} icon={<PlugZap size={16} />}>
      {!p?.advice_w ? <Empty title={t("Pas encore de mesure")} /> : (
        <>
          <div className="font-display text-3xl font-bold">{p.advice_w} W <span className="text-base font-normal text-muted">{t("ou plus")}</span></div>
          <p className="mt-3 text-sm text-fg/85">{t("Pics mesurés : processeur {0}, carte graphique {1}. Avec {2} pour le reste, il faut {3} si tout arrive en même temps, plus une marge de 50 % pour les pointes très courtes, le bruit et une future carte.", num(p.cpu_peak, 0, "W"), num(p.gpu_peak, 0, "W"), num(cfg.base_w, 0, "W"), num(p.need_w, 0, "W"))}</p>
          {p.game_ms < 3600e3 && <p className="mt-2 text-sm text-amber-300">{t("Moins d'une heure de jeu mesurée : le vrai pic est sans doute plus haut.")}</p>}
          <p className="mt-3 text-xs text-muted">{t("Cela ne dit pas quelle alimentation est dans votre PC : aucun programme ne peut le détecter. C'est écrit sur son étiquette.")}</p>
        </>
      )}
    </Card>
  );
}

function Price() {
  const { cfg, update } = useConfig();
  if (!cfg) return null;
  const c = cfg.power;
  const set = (f: (p: PowerCfg) => void, price = false) => update((d) => { f(d.power); if (price) d.power.price_date = new Date().toLocaleDateString("sv-SE"); });
  const price = (label: string, k: "price_base" | "price_peak" | "price_off_peak") => (
    <Field label={label}><NumberInput value={c[k]} step={0.0001} min={0} max={5} onCommit={(v) => set((p) => { p[k] = v; }, true)} /></Field>
  );
  return (
    <Card className="col-span-12 xl:col-span-7" title={t("Prix et estimation")} icon={<Euro size={16} />}>
      {priceOutdated(c.price_date) && <div className="mb-4"><Notice kind="warn" title={t("Prix à vérifier")}>{t("Le tarif réglementé a été révisé le 1er février 2027. Recopiez le prix de votre facture.")}</Notice></div>}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <Field label={t("Option du contrat")}><select value={c.option} onChange={(e) => set((p) => { p.option = e.target.value; })}><option value="base">{t("Base")}</option><option value="hphc">{t("Heures pleines / creuses")}</option></select></Field>
        {c.option === "hphc" ? <>{price(t("Heures pleines (€/kWh)"), "price_peak")}{price(t("Heures creuses (€/kWh)"), "price_off_peak")}</> : price(t("Prix du kWh (€ TTC)"), "price_base")}
      </div>
      {c.option === "hphc" && (
        <div className="mt-4">
          <div className="mb-1.5 text-xs font-medium text-muted">{t("Plages d'heures creuses (sur votre facture)")}</div>
          <div className="space-y-2">
            {c.off_peak.map((r, i) => (
              <div key={i} className="flex items-center gap-2 text-sm">{t("de")}{" "}<input type="time" aria-label={t("Début")} value={r.from} onChange={(e) => set((p) => { p.off_peak[i].from = e.target.value; })} /> à <input type="time" aria-label={t("Fin")} value={r.to} onChange={(e) => set((p) => { p.off_peak[i].to = e.target.value; })} />
                <Button small kind="ghost" title={t("Supprimer cette plage")} icon={<Trash2 size={13} />} onClick={() => set((p) => { p.off_peak.splice(i, 1); })} />
                {!validRange(r) && <span className="text-xs text-amber-300">{t("plage incomplète, ignorée")}</span>}
              </div>
            ))}
            <Button small icon={<Plus size={13} />} onClick={() => set((p) => { p.off_peak.push({ from: "12:00", to: "14:00" }); })}>{t("Ajouter une plage")}</Button>
          </div>
        </div>
      )}
      <div className="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
        <Field label={t("Reste du PC (W)")} hint={t("Carte mère, mémoire, disques, ventilateurs")}><NumberInput value={c.base_w} step={5} min={0} max={500} onCommit={(v) => set((p) => { p.base_w = v; })} /></Field>
        <Field label={t("Rendement de l'alimentation (%)")} hint={t("Environ 85 à 90 % pour une 80+ Bronze ou Gold")}><NumberInput value={c.psu_efficiency} step={1} min={50} max={100} onCommit={(v) => set((p) => { p.psu_efficiency = v; })} /></Field>
      </div>
      <p className="mt-4 text-xs text-muted">{t("Prix du {0}. Le tarif réglementé français est révisé le 1er février 2027. Un changement ici ne modifie pas les coûts déjà calculés.", new Date(c.price_date + "T12:00").toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" }))}</p>
    </Card>
  );
}

/** Number saved when leaving the field: typing "0,21" must not save 0, then 0.2. */
function NumberInput({ value, step, min, max, onCommit }: { value: number; step: number; min: number; max: number; onCommit: (v: number) => void }) {
  const [t, setT] = useState<string | null>(null);
  const done = () => {
    const v = Number((t ?? "").replace(",", "."));
    if (t !== null && t.trim() && Number.isFinite(v) && v >= min && v <= max && v !== value) onCommit(v);
    setT(null);
  };
  return <input type="number" step={step} min={min} max={max} value={t ?? value} onChange={(e) => setT(e.target.value)} onBlur={done} onKeyDown={(e) => { if (e.key === "Enter") done(); }} />;
}

function LongTerm({ s }: { s: PowerSummary | null }) {
  if (!s) return null;
  const days = s.days.filter((d) => d.gpu_busy != null || d.cpu_busy != null);
  const h = s.heat;
  return (
    <Card className="col-span-12" title={t("Températures sur la durée")} icon={<Thermometer size={16} />}>
      {h.state === "warmer" ? (
        <Notice kind="warn" title={t("La carte graphique chauffe plus qu'avant")}>{t("{0} : {1} en moyenne ces dernières semaines, contre {2} auparavant pour la même puissance. Un dépoussiérage peut aider. La température de la pièce joue aussi.", h.game, num(h.now, 0, "°C"), num(h.before, 0, "°C"))}</Notice>
      ) : (
        <p className="text-sm text-fg/85">{h.state === "stable" ? t("Rien d'anormal : {0} donne {1} en moyenne, contre {2} auparavant pour la même puissance.", h.game, num(h.now, 0, "°C"), num(h.before, 0, "°C")) : t("Pas encore assez de recul pour repérer un PC à dépoussiérer : il faut au moins trois parties du même jeu, à près de deux mois d'écart.")}</p>
      )}
      {days.length >= 2 && (
        <>
          <div className="mb-1 mt-5 flex gap-5 text-xs text-muted"><span className="flex items-center gap-1.5"><Swatch i={0} />{t("Processeur")}</span><span className="flex items-center gap-1.5"><Swatch i={1} />{t("Carte graphique")}</span><span className="ml-auto">{t("°C, carte graphique à plus de 60 %")}</span></div>
          <div className="h-44">
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={days} margin={{ top: 5, right: 8, bottom: 0, left: -18 }}>
                <CartesianGrid stroke="rgba(255,255,255,0.06)" vertical={false} />
                <XAxis dataKey="day" tickFormatter={(d) => bucketName(Date.parse(d + "T12:00"), "month")} tick={{ fill: "#8a90a2", fontSize: 11 }} axisLine={false} tickLine={false} minTickGap={30} />
                <YAxis domain={["dataMin - 5", "dataMax + 5"]} tickFormatter={(v) => num(v, 0)} tick={{ fill: "#8a90a2", fontSize: 11 }} axisLine={false} tickLine={false} />
                <Tooltip contentStyle={tip} labelFormatter={(d) => bucketName(Date.parse(d + "T12:00"), "month", true)} formatter={(v, n) => [num(Number(v), 0, "°C"), n]} />
                <Line dataKey="cpu_busy" name={t("Processeur")} stroke={CPU} strokeWidth={2} dot={false} connectNulls isAnimationActive={false} />
                <Line dataKey="gpu_busy" name={t("Carte graphique")} stroke={GPU} strokeWidth={2} dot={false} connectNulls isAnimationActive={false} />
              </LineChart>
            </ResponsiveContainer>
          </div>
        </>
      )}
      <p className="mt-3 text-xs text-muted">{t("Un résumé par jour est gardé sans limite de temps, même quand les mesures détaillées sont effacées.")}</p>
    </Card>
  );
}
