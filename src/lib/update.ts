// Memory of the last update tried: a version whose installation failed is never retried by itself (no restart loop).
export interface Attempt { version: string; minimized: boolean; told?: boolean }
const KEY = "mcc:update";

export function readAttempt(): Attempt | null {
  try {
    const a = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return a && typeof a.version === "string" ? a : null;
  } catch {
    return null;
  }
}
export function saveAttempt(a: Attempt) {
  try { localStorage.setItem(KEY, JSON.stringify(a)); } catch { /* private storage off: the button still works */ }
}
export const canRetry = (version: string) => readAttempt()?.version !== version;
