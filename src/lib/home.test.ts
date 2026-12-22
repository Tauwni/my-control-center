import { describe, expect, it } from "vitest";
import type { Game } from "./api";
import { playedGames, when } from "./home";

const g = (id: string, category = "") => ({ id, name: id, category }) as Game;
const p = (game_id: string, last: number) => ({ game_id, name: game_id, total_ms: 1000, sessions: 1, last });

describe("playedGames", () => {
  it("sorts by last play or launch, and leaves out removed games and applications", () => {
    const r = playedGames([g("a"), g("b"), g("c"), g("wall", "Application")], { playtime: [p("a", 10), p("b", 20), p("removed", 99), p("wall", 98)], launches: [[30, "a", "a"]] });
    expect(r.map((x) => [x.game.id, x.last])).toEqual([["a", 30], ["b", 20]]);
  });
  it("is empty when nothing was played", () => {
    expect(playedGames([g("a")], null)).toEqual([]);
  });
});

describe("when", () => {
  const now = new Date(2026, 11, 22, 1, 0).getTime();
  it("uses calendar days, not 24 h blocks", () => {
    expect(when(new Date(2026, 11, 22, 0, 10).getTime(), now)).toBe("aujourd'hui à 00:10");
    expect(when(new Date(2026, 11, 21, 23, 50).getTime(), now)).toBe("hier à 23:50");
    expect(when(new Date(2026, 11, 1, 12, 0).getTime(), now)).toBe("le 1 décembre");
  });
});
