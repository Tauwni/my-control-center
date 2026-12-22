// Background colour taken from the cover of the selected game.
import { useEffect } from "react";
import { imgSrc, type Game } from "./api";

export type Rgb = [number, number, number];
const lum = ([r, g, b]: Rgb) => {
  const f = (v: number) => { const x = v / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};

/** Most present vivid colour of an RGBA picture, darkened if needed so that text stays readable. null = grey picture. */
export function mainColor(px: ArrayLike<number>): Rgb | null {
  const bins = Array.from({ length: 12 }, () => ({ w: 0, r: 0, g: 0, b: 0 }));
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b, a] = [px[i], px[i + 1], px[i + 2], px[i + 3]];
    const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
    if (a < 128 || max < 40 || d < 30) continue;
    const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    const w = (d / max) * (d / 255);
    const c = bins[Math.floor(h * 2) % 12];
    c.w += w; c.r += r * w; c.g += g * w; c.b += b * w;
  }
  const best = bins.reduce((x, y) => (y.w > x.w ? y : x));
  if (best.w < px.length / 4 / 100) return null;
  let c: Rgb = [best.r / best.w, best.g / best.w, best.b / best.w];
  while (lum(c) > 0.18) c = c.map((v) => v * 0.92) as Rgb;
  return c.map(Math.round) as Rgb;
}

const known = new Map<string, Promise<Rgb | null>>();
function colorOf(src: string): Promise<Rgb | null> {
  let p = known.get(src);
  if (!p) {
    p = new Promise((ok) => {
      const img = new Image();
      img.crossOrigin = "anonymous";
      img.onload = () => {
        try {
          const c = document.createElement("canvas");
          c.width = c.height = 32;
          const x = c.getContext("2d", { willReadFrequently: true })!;
          x.drawImage(img, 0, 0, 32, 32);
          ok(mainColor(x.getImageData(0, 0, 32, 32).data));
        } catch { ok(null); } // picture that may not be read: no tint
      };
      img.onerror = () => ok(null);
      img.src = src;
    });
    known.set(src, p);
  }
  return p;
}

let clearing: ReturnType<typeof setTimeout> | undefined;
function show(c: Rgb | null) {
  clearTimeout(clearing);
  const el = document.getElementById("tint");
  if (!el) return;
  if (c) el.style.setProperty("--tint", `rgb(${c.join(" ")})`);
  el.style.opacity = c ? "1" : "0";
}

/** While the page is shown, the background takes the colour of this game. */
export function useGameTint(g: Game | null | undefined) {
  const src = imgSrc(g?.cover || g?.icon || "");
  useEffect(() => {
    let alive = true;
    if (src) colorOf(src).then((c) => { if (alive) show(c); });
    // small delay: going from the home page to the page of the same game must not blink
    return () => { alive = false; clearTimeout(clearing); clearing = setTimeout(() => show(null), 120); };
  }, [src]);
}
