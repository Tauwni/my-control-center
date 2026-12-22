// Launch of a game with its on-screen sequence (components/LaunchSequence.tsx).
import { call, type Game } from "./api";

export type LaunchNews = { game: Game } | { id: string; sent: string } | { id: string; error: string };
export const LAUNCH = "mcc:launch";
const tell = (detail: LaunchNews) => window.dispatchEvent(new CustomEvent<LaunchNews>(LAUNCH, { detail }));

export async function launchGame(g: Game): Promise<void> {
  tell({ game: g });
  try {
    tell({ id: g.id, sent: await call<string>("game_launch", { id: g.id }) });
  } catch (e) {
    tell({ id: g.id, error: String(e) });
  }
}
