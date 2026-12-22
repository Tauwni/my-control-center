// Home: last game in one click, recent games, favourites, and a small PC status bar.
import { useState, type ReactNode } from "react";
import { Cpu, Gamepad2, Info, LibraryBig, Microchip, Play, Star, Zap } from "lucide-react";
import { Button } from "../components/ui";
import type { PageId } from "../App";
import { call, imgSrc, type Game, type GameDetail, type GameExtra } from "../lib/api";
import { duration, num } from "../lib/format";
import { playedGames, when } from "../lib/home";
import { useAction, useConfig, useLive, useLoad } from "../lib/store";

const FOCUS = "outline-none focus-visible:ring-2 focus-visible:ring-white/80";

/** Cover, or icon + name on a plain background when the store gives no cover. */
function Art({ g, className = "" }: { g: Game; className?: string }) {
  const [broken, setBroken] = useState(false);
  const logo = g.platform === "Xbox";
  if (g.cover && !broken) {
    return <img src={imgSrc(g.cover)} alt="" onError={() => setBroken(true)} draggable={false} loading="lazy" className={`${className} ${logo ? "bg-gradient-to-b from-[#262b39] to-[#141720] object-contain p-[16%]" : "object-cover"}`} />;
  }
  return (
    <div className={`${className} flex flex-col items-center justify-center gap-3 bg-gradient-to-b from-panel2 to-bg p-3 text-center`}>
      {g.icon && <img src={imgSrc(g.icon)} alt="" className="w-1/2 object-contain" draggable={false} />}
      <span className="font-display font-semibold">{g.name}</span>
    </div>
  );
}

/** The cover opens the page, the round button launches: two separate buttons, side by side in the DOM. */
function Tile({ g, sub, running, fixed, onOpen, onPlay }: { g: Game; fixed?: boolean; sub: string; running: boolean; onOpen: () => void; onPlay: () => void }) {
  return (
    <div className={`group relative ${fixed ? "w-36" : ""}`}>
      <button onClick={onOpen} title={`Ouvrir la fiche de ${g.name}`} className={`block w-full rounded-2xl text-left ${FOCUS}`}>
        <div className="overflow-hidden rounded-2xl border border-line transition duration-200 group-hover:border-white/30">
          <Art g={g} className="aspect-[2/3] w-full transition duration-300 group-hover:scale-[1.04]" />
        </div>
        <div className="mt-2 truncate text-sm font-medium">{g.name}</div>
        <div className="truncate text-xs text-muted">{running ? "En cours" : sub}</div>
      </button>
      {!running && (
        <button onClick={onPlay} aria-label={`Jouer à ${g.name}`} title={`Jouer à ${g.name}`} className={`absolute bottom-[3.4rem] right-2.5 grid h-11 w-11 place-items-center rounded-full bg-primary text-white opacity-0 shadow-lg transition hover:scale-110 focus-visible:opacity-100 group-hover:opacity-100 ${FOCUS}`}>
          <Play size={18} className="ml-0.5 fill-white" />
        </button>
      )}
    </div>
  );
}

function Row({ title, action, children, className = "" }: { title: string; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={className}>
      <div className="mb-3 flex h-7 items-center justify-between">
        <h2 className="font-display text-base font-semibold">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}

/** Alone in its component: only this bar is redrawn every second, not the covers. */
function PcBar({ go }: { go: (p: PageId) => void }) {
  const { snap } = useLive();
  const { cfg } = useConfig();
  const c = snap?.cpu, g = snap?.gpu;
  const watts = c?.power != null && g?.power != null ? c.power + g.power : null;
  const hot = (t: number | null | undefined, limit: number) => (t != null && t >= limit ? "text-warn" : "text-fg");
  const item = (icon: ReactNode, label: string, values: ReactNode) => (
    <span className="flex items-center gap-2"><span className="text-muted">{icon}</span><span className="text-muted">{label}</span>{values}</span>
  );
  return (
    <button onClick={() => go("dashboard")} title="Ouvrir la surveillance du PC" className={`sticky bottom-3 mt-7 flex w-full flex-wrap items-center gap-x-8 gap-y-1 rounded-2xl border border-line bg-[#12151d] px-5 py-3 text-sm tabular-nums transition hover:border-white/20 ${FOCUS}`}>
      {item(<Cpu size={15} />, "Processeur", <><b className={`font-medium ${hot(c?.temp, cfg?.hardware.cpu_temp_alert ?? 85)}`}>{num(c?.temp ?? null, 0, "°C")}</b><span>{num(c?.load ?? null, 0, "%")}</span></>)}
      {item(<Microchip size={15} />, "Carte graphique", <><b className={`font-medium ${hot(g?.temp, cfg?.hardware.gpu_temp_alert ?? 90)}`}>{num(g?.temp ?? null, 0, "°C")}</b><span>{num(g?.load ?? null, 0, "%")}</span></>)}
      {item(<Zap size={15} />, "Consommation des deux", <b className="font-medium">{num(watts, 0, "W")}</b>)}
      <span className="ml-auto text-xs text-muted">Surveillance</span>
    </button>
  );
}

const GRID = "grid grid-cols-[repeat(auto-fill,minmax(136px,1fr))] gap-4";

export default function Home({ go, openGame }: { go: (p: PageId) => void; openGame: (id: string) => void }) {
  const { update } = useConfig();
  const { run, busy } = useAction();
  const [games, , , reload] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [extra] = useLoad(() => call<GameExtra>("games_extra"), [], 5000);
  const played = playedGames(games ?? [], extra);
  const last = played[0];
  const [detail] = useLoad(() => (last ? call<GameDetail>("game_detail", { id: last.game.id }) : Promise.resolve(null)), [last?.game.id]);
  if (!games || !extra) return <p className="text-sm text-muted">Chargement de vos jeux…</p>;

  const running = new Set(extra.running);
  const play = (g: Game) => run(`play:${g.id}`, () => call<string>("game_launch", { id: g.id }));
  const setFav = (g: Game) =>
    call("game_update", { id: g.id, favorite: !g.favorite, category: null, hidden: null }).then(() => {
      update((d) => { d.games.favorites = d.games.favorites.filter((x) => x !== g.id); if (!g.favorite) d.games.favorites.push(g.id); });
      reload();
    });
  const tile = (g: Game, sub: string, fixed = false) => <Tile key={g.id} g={g} fixed={fixed} sub={sub} running={running.has(g.id)} onOpen={() => openGame(g.id)} onPlay={() => play(g)} />;

  const recent = played.slice(1, 7);
  const favs = games.filter((g) => g.favorite && g.id !== last?.game.id);
  const shown = new Set([last?.game.id, ...recent.map((p) => p.game.id), ...favs.map((g) => g.id)]);
  const others = games.filter((g) => g.category !== "Application" && !shown.has(g.id));
  const compact = recent.length + favs.length > 0 && recent.length + favs.length <= 3;
  const lastSession = detail?.history.find((s) => s.end != null);

  return (
    <div className="flex min-h-[calc(100vh-5.75rem)] flex-col">
      <h1 className="sr-only">Accueil</h1>
      {last ? (
        <div className="relative overflow-hidden rounded-3xl border border-line">
          {last.game.hero ? (
            <img src={imgSrc(last.game.hero)} alt="" className="absolute inset-0 h-full w-full object-cover object-[70%_30%]" draggable={false} />
          ) : last.game.cover ? (
            <img src={imgSrc(last.game.cover)} alt="" className="absolute inset-0 h-full w-full scale-125 object-cover opacity-45 blur-3xl" draggable={false} />
          ) : null}
          <div className="absolute inset-0 bg-gradient-to-r from-bg via-bg/80 to-bg/10" />
          <div className="absolute inset-0 bg-gradient-to-t from-bg/80 to-transparent" />
          <div className="relative flex min-h-[260px] items-end gap-8 p-6 xl:min-h-[340px] xl:p-8">
            <button onClick={() => openGame(last.game.id)} title={`Ouvrir la fiche de ${last.game.name}`} className={`w-36 xl:w-44 shrink-0 overflow-hidden rounded-2xl border border-white/15 shadow-2xl ${FOCUS}`}>
              <Art g={last.game} className="aspect-[2/3] w-full" />
            </button>
            <div className="min-w-0 pb-1">
              <p className="text-sm text-fg/75">{running.has(last.game.id) ? "En cours" : `Dernier lancement ${when(last.last)}`}</p>
              <h2 className="mt-1 font-display text-4xl xl:text-5xl font-bold leading-tight tracking-tight">{last.game.name}</h2>
              <p className="mt-2 flex flex-wrap gap-x-5 text-sm text-fg/75">
                <span>{last.game.platform}</span>
                {last.totalMs > 0 && <span>{duration(last.totalMs)} de jeu</span>}
                {lastSession?.avg_fps != null && <span>{num(lastSession.avg_fps, 0)} FPS en moyenne la dernière fois</span>}
              </p>
              <div className="mt-6 flex flex-wrap items-center gap-3">
                <button
                  onClick={() => play(last.game)}
                  disabled={running.has(last.game.id) || busy !== ""}
                  className={`inline-flex h-14 items-center gap-3 rounded-2xl bg-primary px-9 font-display text-lg font-semibold text-white shadow-[var(--glow)] transition hover:brightness-110 active:scale-[.98] disabled:opacity-50 ${FOCUS}`}
                >
                  <Play size={22} className="fill-white" />{running.has(last.game.id) ? "En cours" : "Jouer"}
                </button>
                <Button icon={<Info size={15} />} onClick={() => openGame(last.game.id)}>Fiche du jeu</Button>
                <Button icon={<Star size={15} className={last.game.favorite ? "fill-yellow-400 text-yellow-400" : ""} />} onClick={() => setFav(last.game)}>{last.game.favorite ? "Favori" : "Ajouter aux favoris"}</Button>
              </div>
            </div>
          </div>
        </div>
      ) : (
        <div className="flex min-h-[280px] flex-col items-start justify-end rounded-3xl border border-line bg-gradient-to-br from-panel2 to-bg p-8">
          <Gamepad2 size={34} className="mb-4 text-primary" />
          <h2 className="font-display text-3xl font-bold">{games.length ? "À quoi jouez-vous ?" : "Aucun jeu trouvé sur ce PC"}</h2>
          <p className="mt-2 max-w-lg text-sm text-muted">{games.length ? "Lancez un jeu ci-dessous. Il apparaîtra ici la prochaine fois, prêt à relancer en un clic." : "Les jeux Steam, Epic, Xbox, Ubisoft, EA, Battle.net et Riot sont détectés automatiquement. Vous pouvez aussi en ajouter un à la main."}</p>
          <div className="mt-5"><Button kind="primary" icon={<LibraryBig size={15} />} onClick={() => go("gaming")}>{games.length ? "Voir tous mes jeux" : "Ajouter un jeu"}</Button></div>
        </div>
      )}

      {/* short lists share one line with the rest of the library, long ones get their own */}
      <div className={`mt-6 flex-1 ${compact ? "flex gap-10" : "space-y-7"}`}>
        {recent.length > 0 && <Row title="Joués récemment" className={compact ? "shrink-0" : ""}><div className={compact ? "flex gap-4" : GRID}>{recent.map((p) => tile(p.game, when(p.last), compact))}</div></Row>}
        {favs.length > 0 && <Row title="Favoris" className={compact ? "shrink-0" : ""}><div className={compact ? "flex gap-4" : GRID}>{favs.map((g) => tile(g, g.platform, compact))}</div></Row>}
        {others.length > 0 && (
          <Row className="min-w-0 flex-1" title={played.length ? "Pas encore joués ici" : "Vos jeux"} action={<Button small kind="ghost" onClick={() => go("gaming")}>Voir les {games.length} jeux</Button>}>
            <div className={GRID}>{others.slice(0, 12).map((g) => tile(g, g.platform))}</div>
          </Row>
        )}
      </div>
      <PcBar go={go} />
    </div>
  );
}
