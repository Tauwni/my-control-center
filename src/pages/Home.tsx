// Home: last game in one click, then the state of the PC. The library stays on its own page.
import { useEffect } from "react";
import { Gamepad2, Info, LibraryBig, Play, Star } from "lucide-react";
import Dashboard from "./Dashboard";
import { GameArt } from "../components/GameArt";
import { Button } from "../components/ui";
import type { PageId } from "../App";
import { call, imgSrc, type Game, type GameDetail, type GameExtra } from "../lib/api";
import { duration, num } from "../lib/format";
import { playedGames, when } from "../lib/home";
import { launchGame } from "../lib/launch";
import { useGameTint } from "../lib/tint";
import { splashReady } from "../lib/splash";
import { useAction, useConfig, useLoad } from "../lib/store";
import { t } from "../lib/i18n";

export default function Home({ go, openGame }: { go: (p: PageId) => void; openGame: (id: string) => void }) {
  const { update } = useConfig();
  const { run, busy } = useAction();
  const [games, , , reload] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [extra] = useLoad(() => call<GameExtra>("games_extra"), [], 5000);
  const played = playedGames(games ?? [], extra);
  const last = played[0];
  useGameTint(last?.game);
  const [detail] = useLoad(() => (last ? call<GameDetail>("game_detail", { id: last.game.id }) : Promise.resolve(null)), [last?.game.id]);
  const ready = !!games && !!extra;
  useEffect(() => { if (ready) splashReady("games"); }, [ready]);
  if (!games || !extra) return <p className="text-sm text-muted">{t("Chargement de vos jeux…")}</p>;

  const running = new Set(extra.running);
  const play = (g: Game) => run(`play:${g.id}`, () => launchGame(g));
  const setFav = (g: Game) =>
    call("game_update", { id: g.id, favorite: !g.favorite, category: null, hidden: null }).then(() => {
      update((d) => { d.games.favorites = d.games.favorites.filter((x) => x !== g.id); if (!g.favorite) d.games.favorites.push(g.id); });
      reload();
    });
  const lastSession = detail?.history.find((s) => s.end != null);

  return (
    <div>
      <h1 className="sr-only">{t("Accueil")}</h1>
      {last ? (
        <div className="relative overflow-hidden rounded-3xl border border-line">
          {last.game.hero ? (
            <img src={imgSrc(last.game.hero)} alt="" className="absolute inset-0 h-full w-full object-cover object-[70%_30%]" draggable={false} />
          ) : last.game.cover ? (
            <img src={imgSrc(last.game.cover)} alt="" className="absolute inset-0 h-full w-full scale-125 object-cover opacity-45 blur-3xl" draggable={false} />
          ) : null}
          <div className="absolute inset-0 bg-gradient-to-r from-bg via-bg/80 to-bg/10" />
          <div className="absolute inset-0 bg-gradient-to-t from-bg/80 to-transparent" />
          <div className="relative flex items-end gap-7 p-6">
            <button data-cover={last.game.id} onClick={() => openGame(last.game.id)} title={t("Ouvrir la fiche de {0}", last.game.name)} className="w-36 shrink-0 overflow-hidden rounded-2xl border border-white/15 shadow-2xl">
              <GameArt g={last.game} className="aspect-[2/3] w-full" />
            </button>
            <div className="min-w-0 pb-1">
              <p className="text-sm text-fg/75">{running.has(last.game.id) ? t("En cours") : t("Dernier lancement {0}", when(last.last))}</p>
              <h2 className="mt-1 font-display text-4xl font-bold leading-tight tracking-tight">{last.game.name}</h2>
              <p className="mt-2 flex flex-wrap gap-x-5 text-sm text-fg/75">
                <span>{last.game.platform}</span>
                {last.totalMs > 0 && <span>{t("{0} de jeu", duration(last.totalMs))}</span>}
                {lastSession?.avg_fps != null && <span>{t("{0} FPS en moyenne la dernière fois", num(lastSession.avg_fps, 0))}</span>}
              </p>
              <div className="mt-5 flex flex-wrap items-center gap-3">
                <button
                  onClick={() => play(last.game)}
                  disabled={running.has(last.game.id) || busy !== ""}
                  className="inline-flex h-14 items-center gap-3 rounded-2xl bg-primary px-9 font-display text-lg font-semibold text-white shadow-[var(--glow)] transition hover:brightness-110 active:scale-[.98] disabled:opacity-50"
                >
                  <Play size={22} className="fill-white" />{running.has(last.game.id) ? t("En cours") : t("Jouer")}
                </button>
                <Button icon={<Info size={15} />} onClick={() => openGame(last.game.id)}>{t("Fiche du jeu")}</Button>
                <Button icon={<Star size={15} className={last.game.favorite ? "fill-yellow-400 text-yellow-400" : ""} />} onClick={() => setFav(last.game)}>{last.game.favorite ? t("Favori") : t("Ajouter aux favoris")}</Button>
              </div>
            </div>
          </div>
        </div>
      ) : (
        <div className="flex flex-col items-start rounded-3xl border border-line bg-gradient-to-br from-panel2 to-bg p-8">
          <Gamepad2 size={34} className="mb-4 text-primary" />
          <h2 className="font-display text-3xl font-bold">{games.length ? t("À quoi jouez-vous ?") : t("Aucun jeu trouvé sur ce PC")}</h2>
          <p className="mt-2 max-w-lg text-sm text-muted">{games.length ? t("Lancez un jeu depuis Mes jeux. Il apparaîtra ici la prochaine fois, prêt à relancer en un clic.") : t("Les jeux Steam, Epic, Xbox, Ubisoft, EA, Battle.net et Riot sont détectés automatiquement. Vous pouvez aussi en ajouter un à la main.")}</p>
          <div className="mt-5"><Button kind="primary" icon={<LibraryBig size={15} />} onClick={() => go("gaming")}>{games.length ? t("Voir tous mes jeux") : t("Ajouter un jeu")}</Button></div>
        </div>
      )}

      <div className="mt-[var(--gap)]"><Dashboard go={go} /></div>
    </div>
  );
}
