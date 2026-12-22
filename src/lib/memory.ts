// Page state kept while the app is open: pages are unmounted when another one is shown.
import { useCallback, useLayoutEffect, useState } from "react";

const store = new Map<string, unknown>();

/** useState that finds its value again when the page comes back. */
export function useRemembered<T>(key: string, init: T): [T, (v: T) => void] {
  const [v, setV] = useState<T>(() => (store.has(key) ? (store.get(key) as T) : init));
  const set = useCallback((x: T) => { store.set(key, x); setV(x); }, [key]);
  return [v, set];
}

export const scroller = () => document.getElementById("page-scroll");

/** Remember and restore the scroll position of the page (key null = nothing to remember: go to the top). */
export function useScrollMemory(key: string | null, ready: boolean) {
  useLayoutEffect(() => {
    const el = scroller();
    if (!el || !ready) return;
    if (key === null) { el.scrollTop = 0; return; }
    const target = (store.get(`scroll:${key}`) as number) ?? 0;
    let restoring = target > 0;
    const apply = () => {
      if (!restoring) return;
      el.scrollTop = target;
      if (Math.abs(el.scrollTop - target) < 2) restoring = false;
    };
    el.scrollTop = target;
    apply();
    // content that loads later makes the page taller: try again until the position exists
    const ro = new ResizeObserver(apply);
    if (el.firstElementChild) ro.observe(el.firstElementChild);
    const stop = () => { restoring = false; };
    const timer = setTimeout(stop, 2500);
    const save = () => { if (!restoring) store.set(`scroll:${key}`, el.scrollTop); };
    el.addEventListener("scroll", save, { passive: true });
    el.addEventListener("wheel", stop, { passive: true });
    return () => { ro.disconnect(); clearTimeout(timer); el.removeEventListener("scroll", save); el.removeEventListener("wheel", stop); };
  }, [key, ready]);
}
