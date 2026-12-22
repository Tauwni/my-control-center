// AMD settings proposed for one game, with the reason for each and what the driver answered last time.
import { Check, Sparkles, TriangleAlert, Wand2 } from "lucide-react";
import { call, type AmdSet, type GameProfileInfo } from "../lib/api";
import { useConfig, useLoad } from "../lib/store";
import { AMD_META } from "./AmdSettings";
import { Button, Card, Field } from "./ui";
import { t } from "../lib/i18n";

const STATE = { applied: t("Appliqué"), refused: t("Refusé par le pilote"), unsupported: t("Non pris en charge") };

export function GameProfile({ id, sets, onUse }: { id: string; sets: AmdSet[]; onUse: (s: AmdSet[]) => Promise<void> }) {
  const { cfg, update } = useConfig();
  const mode = cfg?.games.profile_mode ?? "suggest";
  const [p, , , reload] = useLoad(() => call<GameProfileInfo>("game_profile", { id }), [id, JSON.stringify(sets), mode, cfg?.games.kinds[id]], 10000);
  if (!cfg) return null;
  const setKind = (k: string) => update((c) => { if (k === "auto") delete c.games.kinds[id]; else c.games.kinds[id] = k; }).then(reload);
  const guessed = p && !p.kind_chosen ? (p.kind === "competitive" ? t(" : compétitif") : t(" : inconnu")) : "";

  return (
    <Card className="col-span-12" title={t("Profil conseillé")} icon={<Wand2 size={16} />}
      actions={mode === "suggest" && p && p.choices.length > 1 ? <Button small kind="primary" icon={<Sparkles size={13} />} onClick={() => onUse(p.choices.flatMap((c) => c.sets)).then(reload)}>{t("Tout utiliser")}</Button> : undefined}>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:max-w-3xl">
        <Field label={t("Type de jeu")}>
          <select value={p?.kind_chosen ? p.kind : "auto"} onChange={(e) => setKind(e.target.value)}>
            <option value="auto">{t("Automatique{0}", guessed)}</option>
            <option value="competitive">{t("Compétitif : la réaction d'abord")}</option>
            <option value="solo">{t("Solo : la fluidité et l'image d'abord")}</option>
          </select>
        </Field>
        <Field label={t("Pour tous les jeux")}>
          <select value={mode} onChange={(e) => update((c) => { c.games.profile_mode = e.target.value; }).then(reload)}>
            <option value="off">{t("Désactivé")}</option>
            <option value="suggest">{t("Proposer seulement")}</option>
            <option value="auto">{t("Appliquer automatiquement pendant le jeu")}</option>
          </select>
        </Field>
      </div>

      {mode !== "off" && (
        <div className="mt-4">
          {!p ? <p className="text-sm text-muted">{t("Lecture du pilote…")}</p> : !p.choices.length ? (
            <p className="text-sm text-muted">{sets.length ? t("Rien à ajouter à vos réglages pour ce jeu.") : p.fps == null ? t("Rien à proposer pour l'instant : il faut au moins 10 minutes de FPS mesurés sans limite, ou le type de jeu.") : t("Rien à changer : vos réglages habituels conviennent.")}</p>
          ) : (
            <ul className="divide-y divide-line/60">
              {p.choices.map((c) => {
                const on = c.sets.find((s) => s.field === "enabled")?.value === 1;
                const v = c.sets.find((s) => s.field === "value")?.value;
                return (
                  <li key={c.id} className="flex flex-wrap items-center gap-x-6 gap-y-2 py-2.5">
                    <div className="min-w-0 flex-1 basis-80">
                      <div className="text-sm font-medium">{AMD_META[c.id]?.label ?? c.id} : {v != null ? `${v}${AMD_META[c.id]?.unit ?? ""}` : on ? t("activé") : t("désactivé")}</div>
                      <p className="text-xs text-muted">{c.why}</p>
                    </div>
                    {mode === "suggest" && <Button small onClick={() => onUse(c.sets).then(reload)}>{t("Utiliser")}</Button>}
                  </li>
                );
              })}
            </ul>
          )}
          {mode === "auto" && <p className="mt-2 text-xs text-muted">{t("Appliqué quand le jeu démarre, puis annulé quand il se ferme. Un réglage que vous avez choisi ci-dessous pour ce jeu n'est jamais remplacé.")}</p>}
        </div>
      )}

      {!!p?.last.length && (
        <div className="mt-4 border-t border-line pt-3">
          <div className="mb-2 text-xs text-muted">{t("Au dernier lancement, relu dans le pilote")}</div>
          <div className="flex flex-wrap gap-x-6 gap-y-1.5 text-sm">
            {p.last.map((o) => <span key={o.id} className="flex items-center gap-1.5">{o.state === "applied" ? <Check size={14} className="text-ok" /> : <TriangleAlert size={14} className="text-bad" />}{o.label} : {STATE[o.state]}</span>)}
          </div>
        </div>
      )}
      {p && p.hz > 0 && <p className="mt-3 text-xs text-muted">{t("Écran pris en compte : {0} Hz ({1}).{2}", p.hz, p.hz_seen ? t("celui où le jeu s'est affiché") : t("écran principal, en attendant la prochaine partie"), p.fps != null && ` ${t("FPS moyens mesurés : {0}.", Math.round(p.fps))}`)}</p>}
    </Card>
  );
}
