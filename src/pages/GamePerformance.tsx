// Gaming Hub > Performances: play time, per-game FPS and temperatures, and settings advice
// computed from what was measured on this PC (no generic database).
import { useState } from "react";
import { Bar, BarChart, ResponsiveContainer, Tooltip, XAxis } from "recharts";
import { AlertOctagon, Check, Clock, Cpu, Flame, Gauge as GaugeIcon, Lightbulb, Trophy } from "lucide-react";
import { Button, Card, Empty } from "../components/ui";
import { call, type AmdSet, type GameAgg, type GamesOverview, type StaticInfo, type WinInfo } from "../lib/api";
import { dateTime, duration, num } from "../lib/format";
import { useConfig, useLoad } from "../lib/store";
import { useAdlx } from "../components/AmdSettings";
import { applyCap, undoCap } from "../lib/advice";
import { t } from "../lib/i18n";

export interface Ctx { vendor: string; vramMb: number | null; hz: number }
/** cap: FPS limit (AMD driver setting) that answers this advice */
export interface Advice { level: "info" | "warn"; text: string; cap?: number }

/** Advice from the sessions measured for this game (all thresholds documented inline). */
export function adviseGame(g: GameAgg, ctx: Ctx): Advice[] {
  const out: Advice[] = [];
  const up = ctx.vendor === "amd" ? t("FSR ou Radeon Super Resolution") : ctx.vendor === "nvidia" ? t("DLSS (mode Qualité)") : "FSR / XeSS";
  if (g.crashes > 0) out.push({ level: "warn", text: t("{0} crash(s) enregistré(s) : ouvrez la page du jeu > « Analyser les crashs » pour les réglages à changer.", g.crashes) });
  if (g.max_vram != null && ctx.vramMb && g.max_vram / ctx.vramMb >= 0.9)
    out.push({ level: "warn", text: t("Mémoire vidéo pleine ({0} %) : baissez Textures d'un cran (Ultra → Élevé). C'est la cause n°1 des saccades et des crashs.", num((g.max_vram / ctx.vramMb) * 100, 0)) });
  if ((g.max_hotspot ?? 0) >= 100 || (g.max_gpu_temp ?? 0) >= 85)
    out.push({ level: "warn", text: t("Carte graphique très chaude ({0} °C) : limitez les FPS ou renforcez la ventilation (page Ventilation).", num(g.max_hotspot ?? g.max_gpu_temp, 0)), cap: ctx.hz && (g.avg_fps ?? 0) > ctx.hz ? ctx.hz - 3 : undefined });
  if ((g.max_cpu_temp ?? 0) >= 90) out.push({ level: "warn", text: t("Processeur à {0} °C : vérifiez le ventirad et la courbe de ventilation.", num(g.max_cpu_temp, 0)) });
  if (g.avg_fps != null) {
    if (g.avg_fps < 50) {
      if ((g.avg_gpu ?? 0) >= 90) out.push({ level: "info", text: t("{0} FPS en moyenne avec la carte graphique à fond : activez {1}, puis baissez Ombres et Éclairage volumétrique (les plus gourmands pour le moins de différence visible).", num(g.avg_fps, 0), up) });
      else if ((g.avg_cpu ?? 0) >= 70 || (g.avg_gpu ?? 100) < 70) out.push({ level: "info", text: t("{0} FPS alors que la carte graphique n'est pas à fond : le processeur limite. Baissez Distance d'affichage, Densité de foule / PNJ et Physique ; l'upscaling aidera peu.", num(g.avg_fps, 0)) });
    } else if (ctx.hz && g.avg_fps > ctx.hz * 1.25) {
      out.push({ level: "info", text: t("{0} FPS pour un écran {1} Hz : limitez à {2} FPS (moins de chaleur, de bruit et une image plus régulière) ou montez la qualité.", num(g.avg_fps, 0), ctx.hz, ctx.hz - 3), cap: ctx.hz - 3 });
    }
    if (g.low_fps != null && g.avg_fps > 0 && g.low_fps / g.avg_fps < 0.5)
      out.push({ level: "info", text: t("Gros écart entre la moyenne ({0}) et les moments lents ({1}) : des saccades. Fermez les programmes en arrière-plan, et limitez les FPS juste sous la moyenne pour lisser.", num(g.avg_fps, 0), num(g.low_fps, 0)), cap: g.avg_fps >= 40 && !(ctx.hz && g.avg_fps > ctx.hz * 1.25) ? Math.floor(g.avg_fps * 0.95) : undefined });
  }
  // one button at most: the first limit proposed is the one that matters
  const first = out.findIndex((a) => a.cap);
  out.forEach((a, i) => { if (i !== first) delete a.cap; });
  if (!out.length && g.avg_fps != null) out.push({ level: "info", text: t("Rien à signaler : les réglages actuels conviennent à votre PC.") });
  return out;
}

export default function GamePerformance({ known, onOpen }: { known: Set<string>; onOpen: (gameId: string) => void }) {
  const [days, setDays] = useState(30);
  const [ov] = useLoad(() => call<GamesOverview>("games_overview", { days }), [days], 30000);
  const [si] = useLoad(() => call<StaticInfo>("get_static_info"), []);
  const [win] = useLoad(() => call<WinInfo>("win_info"), []);
  const hz = win?.displays.find((d) => d.primary)?.hz ?? 0;
  const ctx: Ctx = { vendor: si?.gpu_vendor ?? "", vramMb: si?.gpu_vram_mb ?? null, hz };
  if (!ov) return <p className="text-sm text-muted">{t("Chargement…")}</p>;
  const top = ov.games[0];
  const withFps = ov.games.filter((g) => g.avg_fps != null);
  const fpsAvg = withFps.length ? withFps.reduce((a, g) => a + (g.avg_fps ?? 0), 0) / withFps.length : null;
  const crashes = ov.games.reduce((a, g) => a + g.crashes, 0);
  const chart = ov.per_day.map(([d, m]) => ({ d: d.slice(8, 10) + "/" + d.slice(5, 7), m: Math.round(m) }));

  return (
    <div>
      <div className="mb-4 flex gap-1">
        {[7, 30, 90, 365].map((d) => (
          <button key={d} onClick={() => setDays(d)} className={`rounded-lg px-3 py-1 text-sm ${days === d ? "bg-primary/20 text-fg" : "text-muted hover:text-fg"}`}>{d === 365 ? t("1 an") : t("{0} jours", d)}</button>
        ))}
      </div>
      {ov.sessions === 0 ? (
        <Card>
          <Empty title={t("Pas encore de parties enregistrées")} icon={<GaugeIcon size={30} />}>
            <p className="max-w-lg text-sm">{t("Laissez MY CONTROL CENTER ouvert (ou réduit dans la barre des tâches) pendant que vous jouez : il mesure le temps de jeu, les FPS (carte AMD), les températures et les crashs, puis vous conseille les bons réglages pour chaque jeu.")}</p>
          </Empty>
        </Card>
      ) : (
        <>
          <div className="mb-[var(--gap)] grid grid-cols-2 gap-3 lg:grid-cols-4">
            <Tile icon={<Clock size={14} />} label={t("Temps de jeu")} value={duration(ov.total_ms)} sub={t("{0} sessions", ov.sessions)} />
            <Tile icon={<Trophy size={14} />} label={t("Jeu le plus joué")} value={top?.name ?? "—"} sub={top ? duration(top.total_ms) : ""} />
            <Tile icon={<GaugeIcon size={14} />} label={t("FPS moyen (tous jeux)")} value={fpsAvg != null ? num(fpsAvg, 0) : "—"} sub={fpsAvg != null ? t("{0} jeu(x) mesuré(s)", withFps.length) : ctx.vendor === "amd" ? t("mesuré à la prochaine partie") : t("mesure sur carte AMD")} />
            <Tile icon={<AlertOctagon size={14} />} label={t("Crashs")} value={String(crashes)} sub={crashes ? t("voir les jeux concernés") : t("aucun")} />
          </div>

          <Card className="mb-[var(--gap)]" title={t("Temps de jeu par jour")} icon={<Clock size={16} />}>
            <div style={{ height: 160 }}>
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={chart} margin={{ top: 5, right: 0, bottom: 0, left: 0 }}>
                  <XAxis dataKey="d" tick={{ fill: "#8b93a7", fontSize: 10 }} axisLine={false} tickLine={false} interval="preserveStartEnd" />
                  <Tooltip cursor={{ fill: "rgba(255,255,255,.05)" }} contentStyle={{ background: "#151821", border: "1px solid rgba(255,255,255,.1)", borderRadius: 8 }} formatter={(v) => [duration(Number(v) * 60000), t("Temps de jeu")]} />
                  <Bar dataKey="m" fill="var(--primary)" radius={[4, 4, 0, 0]} isAnimationActive={false} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </Card>

          <div className="space-y-3">
            {ov.games.map((g) => {
              const adv = adviseGame(g, { ...ctx, hz: g.hz ?? hz });
              return (
                <div key={g.game_id} className="card p-4">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <button className="font-display text-lg font-semibold hover:underline" onClick={() => onOpen(g.game_id)}>{g.name}</button>
                    <span className="text-xs text-muted">{t("{0} · dernière partie {1}", g.platform, dateTime(g.last))}</span>
                  </div>
                  <div className="mt-2 grid grid-cols-3 gap-3 text-sm md:grid-cols-6">
                    <Kv k={t("Temps")} v={duration(g.total_ms)} />
                    <Kv k={t("Sessions")} v={String(g.sessions)} />
                    <Kv k={t("FPS moyen")} v={num(g.avg_fps, 0)} />
                    <Kv k="1 % low" v={num(g.low_fps, 0)} />
                    <Kv k="GPU max" v={g.max_gpu_temp != null ? `${num(g.max_gpu_temp, 0)} °C` : "—"} icon={<Flame size={11} />} />
                    <Kv k="CPU / GPU" v={g.avg_cpu != null ? `${num(g.avg_cpu, 0)} / ${num(g.avg_gpu, 0)} %` : "—"} icon={<Cpu size={11} />} />
                  </div>
                  {adv.length > 0 && (
                    <div className="mt-3 space-y-1.5 border-t border-line pt-3">
                      <div className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-muted"><Lightbulb size={12} />{t("Réglages conseillés")}</div>
                      {adv.map((a, i) => (
                        <div key={i} className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
                          <p className={`min-w-0 flex-1 basis-80 text-sm ${a.level === "warn" ? "text-amber-300" : "text-fg/90"}`}>{a.text}</p>
                          {a.cap && ctx.vendor === "amd" && known.has(g.game_id) && <ApplyCap gameId={g.game_id} cap={a.cap} />}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}

/** Previous settings of the games changed from here, to put them back ("Annuler"). */
const before = new Map<string, AmdSet[]>();

/** "Apply to this game": writes the FPS limit in the settings of this game only (applied at its next launch). */
function ApplyCap({ gameId, cap }: { gameId: string; cap: number }) {
  const { cfg, update } = useConfig();
  const [adlx] = useAdlx();
  const frtc = adlx?.settings.find((s) => s.id === "frtc");
  if (!cfg || !frtc?.supported) return null;
  const sets = cfg.games.amd?.[gameId] ?? [];
  const value = Math.max(frtc.min, Math.min(frtc.max, cap));
  const get = (id: string, field: string) => sets.find((s) => s.id === id && s.field === field)?.value;
  const save = (v: AmdSet[]) => update((c) => { c.games.amd = { ...(c.games.amd ?? {}) }; if (v.length) c.games.amd[gameId] = v; else delete c.games.amd[gameId]; });
  if (get("frtc", "enabled"))
    return (
      <span className="flex items-center gap-3 text-sm">
        <span className="flex items-center gap-1.5 text-green-300"><Check size={15} />{t("Limite de {0} FPS au prochain lancement", get("frtc", "value") ?? "—")}</span>
        <Button small onClick={() => { save(undoCap(sets, before.get(gameId))); before.delete(gameId); }}>{t("Annuler")}</Button>
      </span>
    );
  // Chill already drives the FPS of this game: two limiters would fight
  if (get("chill", "enabled")) return <span className="text-xs text-muted">{t("Radeon Chill règle déjà les FPS de ce jeu.")}</span>;
  return <Button small kind="primary" onClick={() => { before.set(gameId, sets); save(applyCap(sets, value)); }}>{t("Appliquer à ce jeu ({0} FPS)", value)}</Button>;
}

function Tile({ icon, label, value, sub }: { icon: React.ReactNode; label: string; value: string; sub?: string }) {
  return (
    <div className="card p-4">
      <div className="flex items-center gap-1.5 text-xs text-muted">{icon}{label}</div>
      <div className="mt-1 truncate font-display text-2xl font-semibold">{value}</div>
      {sub && <div className="truncate text-[11px] text-muted">{sub}</div>}
    </div>
  );
}

function Kv({ k, v, icon }: { k: string; v: string; icon?: React.ReactNode }) {
  return <div><div className="flex items-center gap-1 text-[11px] text-muted">{icon}{k}</div><div className="tabular-nums">{v}</div></div>;
}
