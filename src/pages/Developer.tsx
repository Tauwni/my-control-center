import { locale } from "../lib/i18n";
// Developer page (shown only on a PC that has the "developer" file in the data folder):
// sums up the diagnostic reports people chose to post on the project's GitHub page.
import { useMemo, useState } from "react";
import { Code2, ExternalLink, RefreshCw } from "lucide-react";
import { Button, Card, Empty, PageHeader } from "../components/ui";
import { STATUS_STYLE } from "../components/DiagReport";
import { call, type DevReport } from "../lib/api";
import { useLoad } from "../lib/store";

const VENDORS = [
  { id: "", label: "Toutes" },
  { id: "nvidia", label: "NVIDIA" },
  { id: "amd", label: "AMD" },
  { id: "intel", label: "Intel" },
  { id: "other", label: "Autres" },
];

export default function Developer() {
  const [list, loading, err, reload] = useLoad(() => call<DevReport[]>("dev_reports"), []);
  const [vendor, setVendor] = useState("nvidia");
  const [openOnly, setOpenOnly] = useState(false);
  const rows = useMemo(() => (list ?? []).filter((r) => (!vendor || r.report.gpu_vendor === vendor) && (!openOnly || r.state === "open")), [list, vendor, openOnly]);

  // per check: how many reports say ok / missing / error
  const table = useMemo(() => {
    const m = new Map<string, { label: string; ok: number; missing: number; error: number; na: number }>();
    for (const r of rows)
      for (const c of r.report.checks) {
        const e = m.get(c.id) ?? { label: c.label, ok: 0, missing: 0, error: 0, na: 0 };
        e[(c.status as "ok" | "missing" | "error" | "na") in e ? (c.status as "ok") : "na"]++;
        m.set(c.id, e);
      }
    return [...m.entries()].sort((a, b) => b[1].error + b[1].missing - (a[1].error + a[1].missing));
  }, [rows]);

  return (
    <>
      <PageHeader title="Développeur" subtitle="Rapports de diagnostic publiés par les utilisateurs sur GitHub" icon={<Code2 />} actions={<Button icon={<RefreshCw size={15} />} busy={loading} onClick={reload}>Actualiser</Button>} />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        {VENDORS.map((v) => (
          <button key={v.id} onClick={() => setVendor(v.id)} className={`rounded-lg px-3 py-1 text-sm ${vendor === v.id ? "bg-primary/20 text-fg" : "text-muted hover:text-fg"}`}>{v.label}</button>
        ))}
        <label className="ml-3 flex items-center gap-2 text-sm text-muted"><input type="checkbox" checked={openOnly} onChange={(e) => setOpenOnly(e.target.checked)} />Seulement les rapports ouverts</label>
      </div>
      {err && <p className="mb-3 text-sm text-badtext">{String(err)}</p>}
      {!rows.length ? (
        <Card><Empty title="Aucun rapport pour l'instant" icon={<Code2 size={30} />}><p className="text-sm">Les rapports apparaissent ici quand quelqu'un utilise Paramètres &gt; Diagnostics &gt; « Créer un rapport » puis le publie sur GitHub.</p></Empty></Card>
      ) : (
        <div className="space-y-[var(--gap)]">
          <Card title={`Ce qui marche et ce qui échoue (${rows.length} rapport${rows.length > 1 ? "s" : ""})`}>
            <div className="space-y-1">
              {table.map(([id, e]) => {
                const total = e.ok + e.missing + e.error || 1;
                return (
                  <div key={id} className="grid grid-cols-[1fr_220px_150px] items-center gap-3 text-sm">
                    <span className="truncate" title={id}>{e.label}</span>
                    <div className="flex h-2 overflow-hidden rounded-full bg-white/5">
                      <div className="bg-emerald-500" style={{ width: `${(e.ok / total) * 100}%` }} />
                      <div className="bg-amber-500" style={{ width: `${(e.missing / total) * 100}%` }} />
                      <div className="bg-bad" style={{ width: `${(e.error / total) * 100}%` }} />
                    </div>
                    <span className="text-xs text-muted tabular-nums">{e.ok} ok · {e.missing} absent · {e.error} erreur</span>
                  </div>
                );
              })}
            </div>
          </Card>
          <Card title="Rapports">
            <div className="space-y-2">
              {rows.map((r) => {
                const bad = r.report.checks.filter((c) => c.status === "error" || c.status === "missing");
                return (
                  <div key={r.number} className="rounded-xl border border-line bg-panel2/40 p-3">
                    <div className="flex flex-wrap items-baseline justify-between gap-2">
                      <span className="font-medium">#{r.number} · {r.report.gpu_name || r.report.gpu_vendor} <span className="text-xs text-muted">pilote {r.report.gpu_driver} · v{r.report.app_version} · {new Date(r.created_at).toLocaleDateString(locale())} · {r.state === "open" ? "ouvert" : "fermé"}</span></span>
                      <Button small icon={<ExternalLink size={13} />} onClick={() => call("open_target", { target: r.url })}>GitHub</Button>
                    </div>
                    <div className="mt-2 flex flex-wrap gap-1">
                      {bad.length ? bad.map((c) => <span key={c.id} className={`rounded-full px-2 py-0.5 text-[11px] ${STATUS_STYLE[c.status].cls}`}>{c.label}</span>) : <span className="text-xs text-emerald-300">Tout fonctionne</span>}
                    </div>
                    {r.report.errors.length > 0 && <div className="mt-2 max-h-24 overflow-y-auto font-mono text-[11px] text-muted selectable">{r.report.errors.map((e, i) => <div key={i}>{e}</div>)}</div>}
                  </div>
                );
              })}
            </div>
          </Card>
        </div>
      )}
    </>
  );
}
