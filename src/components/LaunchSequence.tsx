// What really happens after "Jouer". Every line comes from an answer of the app (launch sent, settings read
// back from the driver code, game process seen): nothing is shown before it has happened.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { Check, FlaskConical, Loader2, TriangleAlert } from "lucide-react";
import { isTauri, type Game } from "../lib/api";
import { LAUNCH, type LaunchNews } from "../lib/launch";
import { GameArt } from "./GameArt";
import { Button } from "./ui";
import { t } from "../lib/i18n";

interface State { g: Game; at: number; sent?: string; error?: string; amd?: { ok: boolean; text: string }; running?: boolean; slow?: boolean }

function Step({ kind, children }: { kind: "ok" | "wait" | "bad" | "sim"; children: ReactNode }) {
  const icon = { ok: <Check size={17} className="text-ok" />, wait: <Loader2 size={17} className="animate-spin text-muted" />, bad: <TriangleAlert size={17} className="text-bad" />, sim: <FlaskConical size={17} className="text-violet-300" /> }[kind];
  return <li className={`fade-in flex items-start gap-3 text-sm ${kind === "wait" ? "text-muted" : "text-fg"}`}><span className="mt-0.5 shrink-0">{icon}</span><span>{children}</span></li>;
}

export function LaunchSequence() {
  const [s, setS] = useState<State | null>(null);
  const hide = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const own = (id: string, p: Partial<State>) => setS((x) => (x && x.g.id === id ? { ...x, ...p } : x));
    const h = (e: Event) => {
      const n = (e as CustomEvent<LaunchNews>).detail;
      if ("game" in n) setS({ g: n.game, at: Date.now() });
      else own(n.id, "error" in n ? { error: n.error } : { sent: n.sent });
    };
    window.addEventListener(LAUNCH, h);
    const un = isTauri
      ? [
          listen<{ event: string; id: string }>("game", (e) => { if (e.payload.event === "start") own(e.payload.id, { running: true }); }),
          listen<{ id: string; ok: boolean; text: string }>("game_amd", (e) => own(e.payload.id, { amd: { ok: e.payload.ok, text: e.payload.text } })),
        ]
      : [];
    return () => { window.removeEventListener(LAUNCH, h); un.forEach((p) => p.then((f) => f())); };
  }, []);

  const open = !!s;
  const simulated = !!s?.sent?.startsWith("[simulation]");
  const failed = !!s?.error || (!!s?.amd && !s.amd.ok);
  const done = !!s && !failed && (simulated || !!s.running);
  const at = s?.at;
  useEffect(() => {
    if (!done) return;
    const t = setTimeout(() => setS(null), simulated ? 2200 : 1400);
    return () => clearTimeout(t);
  }, [done, simulated, at]);
  useEffect(() => {
    if (!at) return;
    const t = setTimeout(() => setS((x) => (x && x.at === at && !x.running ? { ...x, slow: true } : x)), 45000);
    return () => clearTimeout(t);
  }, [at]);
  useEffect(() => {
    if (!open) return;
    const before = document.activeElement as HTMLElement | null;
    hide.current?.querySelector("button")?.focus();
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") setS(null); };
    document.addEventListener("keydown", key);
    return () => { document.removeEventListener("keydown", key); before?.focus(); };
  }, [open]);

  if (!s) return null;
  return (
    <div className="launch-bg fixed inset-0 z-[70] grid place-items-center overflow-hidden bg-bg/95" role="dialog" aria-label={t("Lancement de {0}", s.g.name)}>
      <div className="flex items-center gap-9 px-10">
        <div className="launch-cover w-48 shrink-0 overflow-hidden rounded-2xl border border-white/15 shadow-2xl"><GameArt g={s.g} className="aspect-[2/3] w-full" /></div>
        <div className="w-[360px]">
          <h2 className="font-display text-3xl font-bold leading-tight">{s.g.name}</h2>
          <ul className="mt-5 space-y-3" aria-live="polite">
            {s.amd && <Step kind={s.amd.ok ? "ok" : "bad"}>{s.amd.text}</Step>}
            {s.error ? <Step kind="bad"><b>{t("Lancement impossible.")}</b> {s.error}</Step>
              : simulated ? <Step kind="sim">{t("Mode simulation : le jeu n'a pas été lancé.")}</Step>
              : s.sent ? <Step kind="ok">{s.sent}</Step>
              : <Step kind="wait">{t("Envoi de la demande…")}</Step>}
            {s.running && <Step kind="ok">{t("Jeu lancé")}</Step>}
            {!s.error && !simulated && s.sent && !s.running && (
              <Step kind="wait">{s.slow ? t("Le jeu n'est pas encore détecté. {0}", s.g.direct_launch ? "" : t("{0} fait peut-être une mise à jour.", s.g.platform)) : t("En attente du jeu…")}</Step>
            )}
          </ul>
          <div ref={hide} className="mt-7"><Button onClick={() => setS(null)}>{failed ? t("Fermer") : t("Masquer")}</Button></div>
        </div>
      </div>
    </div>
  );
}
