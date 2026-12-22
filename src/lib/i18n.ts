// Languages of the interface. The French text is the key: French needs no dictionary, a missing translation stays readable.
// The language is known before the interface loads (main.tsx), and a change reloads the window.
export type Lang = "fr" | "en" | "de" | "es";
export const LANGS: [Lang, string][] = [["fr", "Français"], ["en", "English"], ["de", "Deutsch"], ["es", "Español"]];

interface Dict { ui: Record<string, string>; rust: Record<string, string> }
const files: Record<Exclude<Lang, "fr">, () => Promise<{ default: Dict }>> = {
  en: () => import("../i18n/en.json"),
  de: () => import("../i18n/de.json"),
  es: () => import("../i18n/es.json"),
};

let lang: Lang = "fr";
let dict: Dict | null = null;
let patterns: [RegExp, string, number[]][] = [];
const seen = new Map<string, string>();

export type Arg = string | number | boolean | null | undefined;
const show = (v: Arg) => (v == null || typeof v === "boolean" ? "" : String(v));
const fill = (s: string, args: Arg[]) => s.replace(/\{(\d+)\}/g, (_, i) => show(args[Number(i)]));

/** Text of the interface. `{0}`, `{1}`… receive the arguments. */
export function t(key: string, ...args: Arg[]): string {
  const s = dict?.ui[key] ?? key;
  return args.length ? fill(s, args) : s;
}

/** Text written by the Rust side (messages, errors, advice): recognised by its shape. Unknown texts come back unchanged. */
export function tr(text: string): string {
  if (!dict || !text) return text;
  const known = seen.get(text);
  if (known !== undefined) return known;
  const sim = "[simulation] ";
  let out = text.startsWith(sim) ? sim + tr(text.slice(sim.length)) : dict.rust[text] ?? dict.ui[text];
  if (out === undefined) {
    out = text;
    for (const [re, to, order] of patterns) {
      const m = re.exec(text);
      if (m) {
        const args: string[] = [];
        order.forEach((n, i) => { args[n] = tr(m[i + 1]); });
        out = fill(to, args);
        break;
      }
    }
  }
  if (out === text && text.includes(" · ")) out = text.split(" · ").map(tr).join(" · ");
  if (seen.size > 500) seen.clear();
  seen.set(text, out);
  return out;
}

/** Same as `tr` on every text of an answer that is only displayed. */
export function trDeep<T>(v: T): T {
  if (!dict) return v;
  if (typeof v === "string") return tr(v) as T;
  if (Array.isArray(v)) return v.map(trDeep) as T;
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, trDeep(x)])) as T;
  return v;
}

const DEFAULT_LOCALE: Record<Lang, string> = { fr: "fr-FR", en: "en-GB", de: "de-DE", es: "es-ES" };
/** Format of dates and numbers: the user's own regional variant when it is the same language. */
export function locale(): string {
  const own = typeof navigator !== "undefined" ? navigator.language : "";
  return lang !== "fr" && own.toLowerCase().startsWith(lang + "-") ? own : DEFAULT_LOCALE[lang];
}

export const currentLang = () => lang;

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

export function setDict(l: Lang, d: Dict | null) {
  lang = l;
  dict = d;
  seen.clear();
  patterns = Object.entries(d?.rust ?? {})
    .filter(([k]) => /\{\d+\}/.test(k) && k.replace(/\{\d+\}/g, "").trim().length > 3)
    // the most precise sentences first: "{0} installé (…)" before "{0} installé"
    .sort((a, b) => b[0].replace(/\{\d+\}/g, "").length - a[0].replace(/\{\d+\}/g, "").length)
    .map(([k, v]) => [new RegExp(`^${k.split(/\{\d+\}/).map(escape).join("([\\s\\S]*?)")}$`), v, [...k.matchAll(/\{(\d+)\}/g)].map((m) => Number(m[1]))]);
}

export async function initLang(wanted: string) {
  const l = LANGS.some(([x]) => x === wanted) ? (wanted as Lang) : "fr";
  document.documentElement.lang = l;
  setDict(l, l === "fr" ? null : (await files[l]()).default);
}
