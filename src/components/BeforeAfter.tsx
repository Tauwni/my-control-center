// Did the last change of AMD settings help? Sessions of the same game before and after it.
import { GitCompare } from "lucide-react";
import type { GameSession } from "../lib/api";
import { num } from "../lib/format";
import { compareSettings, type Side } from "../lib/power";
import { AMD_META } from "./AmdSettings";
import { Card } from "./ui";
import { t } from "../lib/i18n";

export function BeforeAfter({ history }: { history: GameSession[] }) {
  const c = compareSettings(history);
  const names = c.state === "none" ? "" : [...new Set(c.changes.map((k) => k.split(".")[0]))].map((id) => AMD_META[id]?.label ?? id).join(", ");
  const rows: [string, keyof Side, string, boolean][] = [[t("FPS moyens"), "fps", "", true], ["1 % low", "low", "", true], [t("Température de la carte"), "temp", "°C", false], [t("Processeur + carte graphique"), "watts", "W", false]];
  return (
    <Card className="col-span-12" title={t("Avant / après le dernier changement de réglages")} icon={<GitCompare size={16} />}>
      {c.state === "none" ? (
        <p className="text-sm text-muted">{t("Rien à comparer pour l'instant. Jouez avec d'autres réglages AMD : les parties d'avant et d'après seront comparées ici.")}</p>
      ) : c.state === "short" ? (
        <p className="text-sm text-muted">{t("Changé : {0}. Données insuffisantes pour comparer : {1} min de FPS mesurés avant, {2} min après. Il en faut 10 de chaque côté.", names, num(c.before, 0), num(c.after, 0))}</p>
      ) : (
        <>
          <p className="mb-3 text-sm">{t("Changé :")}{" "}<b>{names}</b></p>
          <table className="w-full max-w-2xl text-sm">
            <thead><tr className="text-xs text-muted"><th className="pb-2 text-left"></th><th className="text-right">{t("Avant ({0} partie{1})", c.before.sessions, c.before.sessions > 1 ? "s" : "")}</th><th className="text-right">{t("Après ({0} partie{1})", c.after.sessions, c.after.sessions > 1 ? "s" : "")}</th><th className="text-right">{t("Écart")}</th></tr></thead>
            <tbody>
              {rows.map(([label, k, unit]) => {
                const a = c.before[k], b = c.after[k];
                const d = a != null && b != null ? b - a : null;
                return <tr key={k} className="border-t border-line/50 tabular-nums"><td className="py-1.5 text-muted">{label}</td><td className="text-right">{num(a, 0, unit)}</td><td className="text-right">{num(b, 0, unit)}</td><td className="text-right">{d == null ? "—" : `${d > 0 ? "+" : ""}${num(d, 0, unit)}`}</td></tr>;
              })}
            </tbody>
          </table>
          <p className="mt-3 text-xs text-muted">{c.sure ? t("Les parties ne sont jamais identiques (carte, joueurs, mise à jour du jeu) : un écart de quelques pour cent ne veut rien dire.") : t("Une seule partie d'un des deux côtés : à confirmer avant de conclure.")}</p>
        </>
      )}
    </Card>
  );
}
