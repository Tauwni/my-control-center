// Full page for one game: play time, FPS measured by the AMD driver, per-game AMD settings,
// crash analysis with one-click fixes.
import { useState } from "react";
import { Activity, AlertOctagon, ArrowLeft, Bot, Clock, ExternalLink, EyeOff, FolderOpen, Gauge as GaugeIcon, Play, SlidersHorizontal, Star, Trash2, Wrench } from "lucide-react";
import { Button, Card, Field, Notice, StatusBadge } from "../components/ui";
import { BeforeAfter } from "../components/BeforeAfter";
import { GameProfile } from "../components/GameProfile";
import { GameArt } from "../components/GameArt";
import { launchGame } from "../lib/launch";
import { useGameTint } from "../lib/tint";
import { AmdGameOverrides, AMD_META } from "../components/AmdSettings";
import { call, imgSrc, type AdlxSetting, type AmdSet, type CrashAnalysis, type Game, type GameDetail, type Suggestion } from "../lib/api";
import { dateTime, duration, num } from "../lib/format";
import { useAction, useConfig, useGpuVendor, useLoad, useToast } from "../lib/store";
import { t } from "../lib/i18n";

function Big({ label, value, sub, icon }: { label: string; value: string; sub?: string; icon: React.ReactNode }) {
  return (
    <div className="rounded-2xl border border-line bg-panel/70 p-4 backdrop-blur">
      <div className="flex items-center gap-2 text-xs text-muted">{icon}{label}</div>
      <div className="mt-1 font-display text-2xl font-semibold tabular-nums">{value}</div>
      {sub && <div className="text-[11px] text-muted">{sub}</div>}
    </div>
  );
}

function describe(sets: AmdSet[]) {
  return sets
    .filter((s) => s.field === "enabled" || s.field === "value")
    .map((s) => `${AMD_META[s.id]?.label ?? s.id} ${s.field === "enabled" ? (s.value ? t("activé") : t("désactivé")) : `= ${s.value}`}`)
    .join(", ");
}

export default function GamePage({ g, running, onBack, backLabel = t("Mes jeux"), onPatch, onRule, onRemoved }: {
  g: Game;
  running: boolean;
  onBack: () => void;
  backLabel?: string;
  onPatch: (p: { favorite?: boolean; category?: string; hidden?: boolean }) => void;
  onRule: () => void;
  onRemoved: () => void;
}) {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const { push } = useToast();
  const [d] = useLoad(() => call<GameDetail>("game_detail", { id: g.id }), [g.id], 10000);
  const [an, setAn] = useState<CrashAnalysis | null>(null);
  const [fav, setFav] = useState(g.favorite);
  const vendor = useGpuVendor();
  useGameTint(g);
  if (!cfg) return null;
  const overrides = cfg.games.amd?.[g.id] ?? [];
  const setOverrides = (v: AmdSet[]) => update((c) => { c.games.amd = { ...(c.games.amd ?? {}) }; if (v.length) c.games.amd[g.id] = v; else delete c.games.amd[g.id]; });
  const cover = imgSrc(g.cover);
  const hasFps = (d?.fps_samples ?? 0) > 0;

  const analyse = () => run("crash", () => call<CrashAnalysis>("game_crash_analysis", { id: g.id, days: 14 }), () => undefined).then((r) => r && setAn(r));

  const doSuggestion = async (s: Suggestion, scope: "game" | "global") => {
    if (s.action === "amd") {
      if (scope === "game") {
        const rest = overrides.filter((o) => !s.amd.some((x) => x.id === o.id && x.field === o.field));
        setOverrides([...rest, ...s.amd]);
        push("ok", t("Pour {0} : {1} (appliqué à chaque lancement du jeu)", g.name, describe(s.amd)));
      } else {
        await run("sg:" + s.title, async () => {
          for (const x of [...s.amd].sort((a, b) => (a.field === "enabled" ? 0 : 1) - (b.field === "enabled" ? 0 : 1))) await call<AdlxSetting>("adlx_set", { id: x.id, field: x.field, value: x.value });
          return t("{0} — réglage global appliqué", describe(s.amd));
        });
      }
    }
    if (s.action === "shader_cache") await run("sg:" + s.title, () => call<string>("adlx_reset_shader_cache"));
    if (s.action === "open_adrenalin") await run("sg:" + s.title, () => call("amd_open_adrenalin"), () => t("AMD Software ouvert"));
    if (s.action === "open_nvidia") await run("sg:" + s.title, () => call("nv_open_app"), () => t("NVIDIA App ouvert"));
  };

  return (
    <div>
      {/* hero */}
      <div className="relative mb-[var(--gap)] overflow-hidden rounded-3xl border border-line">
        {cover && <img src={cover} className="absolute inset-0 h-full w-full scale-110 object-cover opacity-40 blur-2xl" draggable={false} />}
        <div className="absolute inset-0 bg-gradient-to-r from-bg via-bg/80 to-bg/30" />
        <div className="relative flex gap-6 p-6">
          <div data-cover={g.id} className="hidden w-40 shrink-0 overflow-hidden rounded-2xl border border-white/10 shadow-2xl sm:block">
            <GameArt g={g} className="aspect-[2/3] w-full" />
          </div>
          <div className="flex min-w-0 flex-1 flex-col">
            <button onClick={onBack} className="mb-3 flex w-fit items-center gap-1.5 text-sm text-muted hover:text-fg"><ArrowLeft size={15} />{backLabel}</button>
            <h1 className="font-display text-3xl font-bold">{g.name}</h1>
            <div className="mt-2 flex flex-wrap gap-2">
              <StatusBadge status="ok">{g.platform}</StatusBadge>
              {running && <StatusBadge status="ok">{t("En cours")}</StatusBadge>}
              {!g.direct_launch && <StatusBadge status="partial">{t("S'ouvre via {0}", g.platform)}</StatusBadge>}
              {overrides.length > 0 && <StatusBadge status="experimental">{t("Réglages AMD dédiés")}</StatusBadge>}
            </div>
            <div className="mt-auto flex flex-wrap gap-2 pt-5">
              <Button kind="primary" icon={<Play size={16} />} busy={busy === "launch"} disabled={running} onClick={() => run("launch", () => launchGame(g))}>{t("Jouer")}</Button>
              <Button icon={<Star size={15} className={fav ? "fill-yellow-400 text-yellow-400" : ""} />} onClick={() => { onPatch({ favorite: !fav }); setFav(!fav); }}>{fav ? t("Favori") : t("Ajouter aux favoris")}</Button>
              <Button icon={<Bot size={15} />} onClick={onRule}>{t("Profil automatique")}</Button>
              <Button kind="ghost" icon={<FolderOpen size={15} />} onClick={() => call("open_target", { target: g.install_dir })}>{t("Dossier")}</Button>
              {g.platform === "Manuel" ? (
                <Button kind="ghost" icon={<Trash2 size={15} />} onClick={() => call("game_remove_manual", { id: g.id }).then(onRemoved)}>{t("Supprimer")}</Button>
              ) : (
                <Button kind="ghost" icon={<EyeOff size={15} />} onClick={() => { onPatch({ hidden: true }); onBack(); }}>{t("Masquer")}</Button>
              )}
            </div>
          </div>
        </div>
      </div>

      {/* stats */}
      <div className="mb-[var(--gap)] grid grid-cols-2 gap-3 lg:grid-cols-5">
        <Big icon={<Clock size={14} />} label={t("Temps de jeu")} value={d ? duration(d.total_ms) : "—"} sub={t("mesuré par MY CONTROL CENTER")} />
        <Big icon={<Activity size={14} />} label={t("Sessions")} value={String(d?.sessions ?? 0)} />
        <Big icon={<Clock size={14} />} label={t("Dernière session")} value={d?.last ? dateTime(d.last) : "—"} />
        <Big icon={<GaugeIcon size={14} />} label={t("FPS moyen")} value={hasFps ? num(d!.avg_fps, 0) : "—"} sub={hasFps ? t("mesuré par le pilote AMD") : vendor === "amd" ? t("mesuré à la prochaine partie") : t("mesure disponible sur carte AMD")} />
        <Big icon={<GaugeIcon size={14} />} label={t("1 % low")} value={hasFps ? num(d!.low_fps, 0) : "—"} sub={t("les moments les plus lents")} />
      </div>

      <div className="grid grid-cols-12 gap-[var(--gap)]">
        {vendor === "amd" && <GameProfile id={g.id} sets={overrides} onUse={(s) => setOverrides([...overrides.filter((o) => !s.some((x) => x.id === o.id)), ...s])} />}
        {vendor === "amd" ? (
          <Card className="col-span-12 2xl:col-span-7" title={t("Réglages AMD pour ce jeu")} icon={<SlidersHorizontal size={16} />}>
            <p className="mb-3 text-xs text-muted">{t("« Global » = ne touche à rien. Le reste est appliqué quand le jeu démarre ; vos réglages habituels reviennent quand il se ferme.")}</p>
            <AmdGameOverrides value={overrides} onChange={setOverrides} />
          </Card>
        ) : vendor === "nvidia" ? (
          <Card className="col-span-12 2xl:col-span-7" title={t("Réglages NVIDIA pour ce jeu")} icon={<SlidersHorizontal size={16} />}>
            <p className="mb-3 text-sm text-muted">{t("DLSS, Reflex, limiteur d'images et filtres se règlent jeu par jeu dans NVIDIA App (onglet Graphismes > Paramètres du programme).")}</p>
            <Button icon={<ExternalLink size={14} />} onClick={() => run("nv", () => call("nv_open_app"), () => t("NVIDIA App ouvert"))}>{t("Ouvrir NVIDIA App")}</Button>
          </Card>
        ) : null}

        <Card className="col-span-12 2xl:col-span-5" title={t("Crashs et optimisation")} icon={<AlertOctagon size={16} />}
          actions={<Button small kind="primary" icon={<Wrench size={13} />} busy={busy === "crash"} onClick={analyse}>{t("Analyser les crashs")}</Button>}>
          {!an ? (
            <p className="text-sm text-muted">{t("Lit le journal de Windows (14 derniers jours) : plantages du jeu, du pilote graphique, et ce qui a été mesuré pendant vos parties. Propose ensuite des réglages du pilote graphique et du jeu.")}</p>
          ) : (
            <div className="space-y-3">
              <Notice kind={an.crashes.length || an.pc_gpu_resets.length ? "warn" : "info"}>{an.diagnosis}</Notice>
              {[...an.crashes, ...an.pc_gpu_resets].slice(0, 5).map((c, i) => (
                <div key={i} className="flex justify-between gap-3 text-xs"><span className="text-muted">{dateTime(c.ts)}</span><span className="truncate text-right">{c.summary}</span></div>
              ))}
              {an.suggestions.map((s) => (
                <div key={s.title} className="rounded-xl border border-line bg-panel2/40 p-3">
                  <div className="font-medium">{s.title}</div>
                  <p className="mt-0.5 text-xs leading-relaxed text-muted">{s.why}</p>
                  {s.action !== "info" && (
                    <div className="mt-2 flex flex-wrap gap-2">
                      {s.action === "amd" && <Button small kind="primary" onClick={() => doSuggestion(s, "game")}>{t("Pour ce jeu seulement")}</Button>}
                      {s.action === "amd" && <Button small busy={busy === "sg:" + s.title} onClick={() => doSuggestion(s, "global")}>{t("Pour tous les jeux")}</Button>}
                      {s.action === "shader_cache" && <Button small busy={busy === "sg:" + s.title} onClick={() => doSuggestion(s, "global")}>{t("Vider le cache")}</Button>}
                      {s.action === "open_adrenalin" && <Button small onClick={() => doSuggestion(s, "global")}>{t("Ouvrir AMD Software")}</Button>}
                      {s.action === "open_nvidia" && <Button small onClick={() => doSuggestion(s, "global")}>{t("Ouvrir NVIDIA App")}</Button>}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </Card>

        {vendor === "amd" && d && <BeforeAfter history={d.history} />}

        <Card className="col-span-12" title={t("Dernières sessions")} icon={<Activity size={16} />}>
          {!d?.history.length ? (
            <p className="text-sm text-muted">{t("Aucune partie enregistrée : les sessions sont mesurées dès que le jeu tourne avec MY CONTROL CENTER ouvert (même réduit).")}</p>
          ) : (
            <table className="w-full text-sm">
              <thead><tr className="text-left text-xs text-muted"><th className="pb-2">{t("Début")}</th><th>{t("Durée")}</th><th>{t("FPS moyen")}</th><th>{t("1 % low")}</th><th>{t("GPU max")}</th><th>{t("Point chaud max")}</th><th>{t("VRAM max")}</th><th>{t("Énergie")}</th><th>{t("Coût")}</th><th></th></tr></thead>
              <tbody>
                {d.history.map((s) => (
                  <tr key={s.id} className="border-t border-line/50">
                    <td className="py-1.5">{dateTime(s.start)}</td>
                    <td>{s.end ? duration(s.end - s.start) : t("en cours")}</td>
                    <td className="tabular-nums">{num(s.avg_fps, 0)}</td>
                    <td className="tabular-nums">{num(s.low_fps, 0)}</td>
                    <td className="tabular-nums">{num(s.max_gpu_temp, 0, "°C")}</td>
                    <td className="tabular-nums">{num(s.max_hotspot, 0, "°C")}</td>
                    <td className="tabular-nums">{s.max_vram != null ? `${num(s.max_vram / 1024, 1)} ${t("Go")}` : "—"}</td>
                    <td className="tabular-nums">{num(s.kwh, 2, "kWh")}</td>
                    <td className="tabular-nums">{num(s.cost, 2, "€")}</td>
                    <td>{s.crashed && <StatusBadge status="error">{t("Crash")}</StatusBadge>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <div className="mt-4 max-w-sm">
            <Field label={t("Catégorie")}>
              <input type="text" defaultValue={g.category} placeholder={t("ex. FPS, Coop, Course…")} onBlur={(e) => onPatch({ category: e.target.value.trim() })} />
            </Field>
          </div>
          <div className="mt-2 truncate text-xs text-muted selectable" title={g.install_dir}>{g.install_dir}</div>
        </Card>
      </div>
    </div>
  );
}
