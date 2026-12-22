// "Envoyer un rapport de diagnostic": the user sees the whole anonymous report, then opens a
// pre-filled GitHub issue that they submit themselves. The app never sends anything on its own.
import { useState } from "react";
import { Copy, ExternalLink, FileSearch } from "lucide-react";
import { Button, Card, Modal } from "./ui";
import { call, type DiagReport } from "../lib/api";
import { useAction, useToast } from "../lib/store";
import { t as tx } from "../lib/i18n";

export const STATUS_STYLE: Record<string, { label: string; cls: string }> = {
  ok: { label: "OK", cls: "bg-emerald-500/15 text-emerald-300" },
  missing: { label: tx("Absent"), cls: "bg-amber-500/15 text-amber-300" },
  error: { label: tx("Erreur"), cls: "bg-bad/15 text-badtext" },
  na: { label: "N/A", cls: "bg-white/5 text-muted" },
};

export function DiagReportCard() {
  const { run, busy } = useAction();
  const { push } = useToast();
  const [rep, setRep] = useState<DiagReport | null>(null);
  const [comment, setComment] = useState("");

  return (
    <Card title={tx("Rapport de diagnostic")} icon={<FileSearch size={16} />}>
      <p className="text-sm text-muted">{tx("Quelque chose ne marche pas avec votre carte graphique ou vos capteurs ? Créez un rapport : il liste ce qui fonctionne et ce qui échoue sur ce PC, sans informations personnelles (dossier utilisateur, noms et adresses IP retirés). Vous le relisez en entier, puis vous l'envoyez vous-même sur la page GitHub du projet. Rien n'est envoyé automatiquement.")}</p>
      <div className="mt-3">
        <Button kind="primary" icon={<FileSearch size={15} />} busy={busy === "diag"} onClick={() => run("diag", () => call<DiagReport>("diag_report")).then((r) => r && setRep(r))}>{tx("Créer un rapport")}</Button>
      </div>

      <Modal open={!!rep} onClose={() => setRep(null)} title={tx("Rapport de diagnostic")} width={720}>
        {rep && (
          <div className="space-y-3">
            <div className="text-sm">
              <b>{rep.gpu_name || rep.gpu_vendor}</b>{" "}{tx("· pilote {0} · {1} · {2} · MY CONTROL CENTER {3}", rep.gpu_driver || "?", rep.cpu, rep.os, rep.app_version)}</div>
            <div className="max-h-72 space-y-1 overflow-y-auto pr-1">
              {rep.checks.map((c) => {
                const s = STATUS_STYLE[c.status] ?? STATUS_STYLE.na;
                return (
                  <div key={c.id} className="flex items-center justify-between gap-3 rounded-lg bg-panel2/50 px-3 py-1.5 text-sm">
                    <span>{c.label}{c.detail && <span className="ml-2 text-xs text-muted selectable">{c.detail}</span>}</span>
                    <span className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] ${s.cls}`}>{s.label}</span>
                  </div>
                );
              })}
            </div>
            {rep.errors.length > 0 && (
              <div>
                <div className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted">{tx("Dernières erreurs (anonymisées)")}</div>
                <div className="max-h-28 overflow-y-auto rounded-lg bg-panel2/50 p-2 font-mono text-[11px] selectable">{rep.errors.map((e, i) => <div key={i}>{e}</div>)}</div>
              </div>
            )}
            <textarea rows={2} className="w-full" placeholder={tx("Décrivez le problème (facultatif)")} value={comment} onChange={(e) => setComment(e.target.value)} />
            <p className="text-xs text-muted">{tx("« Ouvrir sur GitHub » ouvre une page pré-remplie dans votre navigateur ; il faut un compte GitHub (gratuit) pour la publier. Sans compte : copiez le rapport et envoyez-le au développeur.")}</p>
            <div className="flex justify-end gap-2">
              <Button icon={<Copy size={14} />} onClick={async () => { const t = await call<string>("diag_issue_text", { report: rep, comment }); await navigator.clipboard.writeText(t); push("ok", tx("Rapport copié")); }}>{tx("Copier")}</Button>
              <Button kind="primary" icon={<ExternalLink size={14} />} onClick={() => run("open", () => call("diag_open_issue", { report: rep, comment }))}>{tx("Ouvrir sur GitHub")}</Button>
            </div>
          </div>
        )}
      </Modal>
    </Card>
  );
}
