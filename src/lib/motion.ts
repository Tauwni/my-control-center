// Animations of the app: one place decides whether they run (app setting + Windows "reduce motion").
import { flushSync } from "react-dom";

export const reducedMotion = () => document.body.classList.contains("no-anim") || matchMedia("(prefers-reduced-motion: reduce)").matches;

const cover = (id: string) => document.querySelector<HTMLElement>(`[data-cover="${CSS.escape(id)}"]`);
const NAME = "game-cover";

/** Change page while the cover of a game travels from its place in the first page to its place in the second.
 *  Elements taking part carry data-cover={game.id}. Without animation: just changes the page. */
export function morphCover(id: string, change: () => void) {
  const from = cover(id);
  const r = from?.getBoundingClientRect();
  if (!from || !r || r.bottom < 0 || r.top > innerHeight || reducedMotion() || !document.startViewTransition) return change();
  from.style.setProperty("view-transition-name", NAME);
  document.documentElement.classList.add("morphing");
  let to: HTMLElement | null = null;
  const t = document.startViewTransition(async () => {
    from.style.removeProperty("view-transition-name");
    flushSync(change);
    // the next page may still be asking for its games: wait a little, never long
    for (let i = 0; i < 15 && !(to = cover(id)); i++) await new Promise((ok) => setTimeout(ok, 16));
    to?.style.setProperty("view-transition-name", NAME);
  });
  t.finished.catch(() => undefined).finally(() => {
    to?.style.removeProperty("view-transition-name");
    document.documentElement.classList.remove("morphing");
  });
}
