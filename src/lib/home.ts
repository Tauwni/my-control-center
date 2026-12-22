// Home page: which games to show, from what was really recorded on this PC.
import type { Game, GameExtra } from "./api";
import { locale, t } from "./i18n";

export interface Played { game: Game; last: number; totalMs: number }

/** Games of the library already played or launched, most recent first (removed games and applications are left out). */
export function playedGames(games: Game[], extra: Pick<GameExtra, "playtime" | "launches"> | null): Played[] {
  const last = new Map<string, number>();
  const total = new Map<string, number>();
  for (const p of extra?.playtime ?? []) {
    last.set(p.game_id, Math.max(last.get(p.game_id) ?? 0, p.last));
    total.set(p.game_id, p.total_ms);
  }
  for (const [ts, id] of extra?.launches ?? []) last.set(id, Math.max(last.get(id) ?? 0, ts));
  return games
    .filter((g) => g.category !== "Application" && last.has(g.id))
    .map((game) => ({ game, last: last.get(game.id)!, totalMs: total.get(game.id) ?? 0 }))
    .sort((a, b) => b.last - a.last);
}

/** "aujourd'hui à 21:05", "hier à 22:48", "samedi à 14:10", "le 3 décembre". */
export function when(ts: number, now = Date.now()): string {
  const d = new Date(ts);
  const day = (x: Date) => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate()) / 86_400_000;
  const diff = day(new Date(now)) - day(d);
  const h = d.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
  if (diff === 0) return t("aujourd'hui à {0}", h);
  if (diff === 1) return t("hier à {0}", h);
  if (diff > 1 && diff < 7) return t("{0} à {1}", d.toLocaleDateString(locale(), { weekday: "long" }), h);
  return t("le {0}", d.toLocaleDateString(locale(), { day: "numeric", month: "long", ...(d.getFullYear() !== new Date(now).getFullYear() ? { year: "numeric" } : {}) }));
}
