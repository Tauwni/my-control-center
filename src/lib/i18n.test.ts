import { afterEach, describe, expect, it } from "vitest";
import de from "../i18n/de.json";
import en from "../i18n/en.json";
import es from "../i18n/es.json";
import { setDict, t, tr, trDeep } from "./i18n";

const all = { en, de, es } as Record<string, { ui: Record<string, string>; rust: Record<string, string> }>;
const marks = (s: string) => [...new Set(s.match(/\{\d+\}/g) ?? [])].sort().join();
/** Same word in the other language, or a name. */
const SAME = /^[\s·—{}\d%°:.]*$|^(MY CONTROL|CENTER|Anti-Lag|Discord|Steam|Hotspot|VRAM|FanControl.*|[CG]PU.*|RAM|1 % low|VRAM max|\{0\} MHz|(· )?max.*|NVIDIA App|Position|Format|PS Remote Play|FPS|PlayStation|kWh|.*\.exe.*|Remote Play|Pause|Windows|\{0\} s)$/;

afterEach(() => setDict("fr", null));

describe("translations", () => {
  const src = import.meta.glob("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
  const keys = new Set<string>();
  for (const [f, s] of Object.entries(src)) if (!f.includes(".test.")) for (const m of s.matchAll(/\bt[x]?\(("(?:[^"\\]|\\.)*")/g)) keys.add(JSON.parse(m[1]));

  it.each(["en", "de", "es"])("%s: every text of the interface is translated, with the same values inside", (l) => {
    expect(keys.size).toBeGreaterThan(1000);
    // French, English and the others share some words: these are listed in the dictionary only when they differ
    const shared = { en: 60, de: 30, es: 30 }[l]!;
    const missing = [...keys].filter((k) => !(k in all[l].ui) && !SAME.test(k));
    expect(missing.length, missing.join(" | ")).toBeLessThan(shared);
    const wrong = Object.entries({ ...all[l].ui, ...all[l].rust }).filter(([k, v]) => marks(k) !== marks(v) && !k.includes("partie{1}"));
    expect(wrong).toEqual([]);
  });
});

describe("texts of the Rust side", () => {
  it("are recognised by their shape, the most precise first", () => {
    setDict("en", en);
    expect(tr("Réglages AMD appliqués : Anti-Lag, Chill")).toBe("AMD settings applied: Anti-Lag, Chill");
    expect(tr("Température GPU élevée : 91 °C (seuil 88 °C)")).toBe("High GPU temperature: 91 °C (limit 88 °C)");
    expect(tr("[simulation] Fond d'écran appliqué")).toBe("[simulation] Wallpaper applied");
    expect(tr("Counter-Strike 2")).toBe("Counter-Strike 2");
    expect(trDeep({ a: ["Elden Ring", "Carte mère"], n: 3, z: null })).toEqual({ a: ["Elden Ring", "Motherboard"], n: 3, z: null });
  });
  it("change nothing in French", () => {
    expect(tr("Carte mère")).toBe("Carte mère");
    expect(t("{0} jeux détectés", 3)).toBe("3 jeux détectés");
  });
});
