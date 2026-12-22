// End of the startup animation (public/boot.css): when the first page has its data, the logo flies to its place in the menu.
const MIN_MS = 1150; // one full rev of the gauge
const MAX_MS = 5000; // never hide the app longer than this, even if a sensor does not answer

const missing = new Set(["games", "sensors"]);
let ending = false;

/** The home page needs its games and the first sensor reading. */
export function splashReady(what: "games" | "sensors") {
  if (missing.delete(what)) performance.mark(`mcc:${what}`);
  if (!missing.size) schedule();
}

const still = () => document.documentElement.classList.contains("boot-still") || matchMedia("(prefers-reduced-motion: reduce)").matches;

function schedule() {
  if (ending) return;
  ending = true;
  setTimeout(finish, still() ? 0 : Math.max(0, MIN_MS - performance.now()));
}

function finish() {
  const splash = document.getElementById("splash");
  if (!splash) return;
  const logo = splash.querySelector<HTMLElement>(".logo");
  const place = document.getElementById("app-logo");
  const target = place?.getBoundingClientRect();
  if (still() || !logo || !place || !target) { splash.remove(); return; }
  splash.style.pointerEvents = "none";
  place.style.visibility = "hidden"; // one logo at a time
  const from = logo.getBoundingClientRect();
  const needle = splash.querySelector<HTMLElement>(".needle")!;
  const angle = getComputedStyle(needle).transform;
  needle.style.animation = "none";
  const o: KeyframeAnimationOptions = { duration: 350, easing: "cubic-bezier(.5, 0, .15, 1)", fill: "forwards" };
  needle.animate([{ transform: angle }, { transform: "none" }], o);
  splash.querySelectorAll(".ring, .name").forEach((e) => e.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 150, fill: "forwards" }));
  splash.querySelector(".bg")!.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 350, easing: "ease-in", fill: "forwards" });
  const fly = logo.animate([{ transform: "none" }, { transform: `translate(${target.left - from.left}px, ${target.top - from.top}px) scale(${target.width / from.width})` }], o);
  fly.finished.finally(() => { place.style.visibility = ""; splash.remove(); });
}

/** Remembered for the next start, before the settings file is read. */
export function rememberLook(look: { primary: string; secondary: string; bg: string; animations: boolean }) {
  try { localStorage.setItem("mcc:boot", JSON.stringify(look)); } catch { /* not essential */ }
}

setTimeout(schedule, MAX_MS);
