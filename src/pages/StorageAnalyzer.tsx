// Storage analysis of one drive: biggest folders (navigable), biggest files, duplicates,
// caches to empty. Deleting = Recycle Bin (recoverable); system folders are locked.
import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ArrowLeft, ChevronRight, Copy, File, Folder, FolderSearch, HardDrive, Lock, PieChart, Play, Sparkles, Square, Trash2 } from "lucide-react";
import { Button, Card, Confirm, Empty, Notice, Tabs } from "../components/ui";
import { call, type CleanTarget, type StorageEntry, type StorageProgress, type StorageSummary } from "../lib/api";
import { bytes, dateTime, duration } from "../lib/format";
import { useAction, useLoad } from "../lib/store";
import { useSnap } from "../lib/live";
import { locale, t as tx } from "../lib/i18n";

type Tab = "dirs" | "files" | "dups" | "clean" | "types";

function SizeBar({ v, max }: { v: number; max: number }) {
  return <div className="h-1.5 overflow-hidden rounded-full bg-white/5"><div className="h-full rounded-full bg-gradient-to-r from-primary to-secondary" style={{ width: `${max ? Math.max(1, (v / max) * 100) : 0}%` }} /></div>;
}

function Line({ e, max, checked, onCheck, onOpen }: { e: StorageEntry; max: number; checked: boolean; onCheck: (v: boolean) => void; onOpen?: () => void }) {
  return (
    <div className="group grid grid-cols-[24px_1fr_110px] items-center gap-3 rounded-lg px-2 py-1.5 hover:bg-white/5">
      {e.protected ? <span title={tx("Dossier système : verrouillé")}><Lock size={14} className="text-muted" /></span> : <input type="checkbox" checked={checked} onChange={(x) => onCheck(x.target.checked)} />}
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          {e.is_dir ? <Folder size={15} className="shrink-0 text-primary" /> : <File size={15} className="shrink-0 text-muted" />}
          {e.is_dir && onOpen ? (
            <button className="truncate text-left text-sm hover:underline" onClick={onOpen} title={e.path}>{e.name}</button>
          ) : (
            <span className="truncate text-sm" title={e.path}>{e.name}</span>
          )}
          <button className="hidden shrink-0 text-[11px] text-muted hover:text-fg group-hover:inline" onClick={() => call("reveal_path", { path: e.path })}>{tx("Afficher")}</button>
        </div>
        <div className="mt-1"><SizeBar v={e.size} max={max} /></div>
      </div>
      <div className="text-right text-sm tabular-nums">{bytes(e.size)}</div>
    </div>
  );
}

export default function StorageAnalyzer({ root, onBack }: { root: string; onBack: () => void }) {
  const disks = useSnap((s) => s.disks);
  const { run, busy } = useAction();
  const [prog, setProg] = useState<StorageProgress | null>(null);
  const [sum, setSum] = useState<StorageSummary | null>(null);
  const [tab, setTab] = useState<Tab>("dirs");
  const [path, setPath] = useState<string[]>([root]);
  const [kids, setKids] = useState<StorageEntry[] | null>(null);
  const [sel, setSel] = useState<Map<string, number>>(new Map());
  const [targets, , , reloadTargets] = useLoad(() => call<CleanTarget[]>("storage_clean_targets"), []);
  const disk = disks?.find((d) => d.mount.toLowerCase() === root.toLowerCase());
  const cwd = path[path.length - 1];
  const mine = sum && sum.root.toLowerCase() === root.toLowerCase() ? sum : null;

  const refresh = () => call<{ progress: StorageProgress; summary: StorageSummary | null }>("storage_state").then((r) => { if (r) { setProg(r.progress); setSum(r.summary); } });
  useEffect(() => {
    refresh();
    const un = listen<StorageProgress>("storage", (e) => { setProg(e.payload); if (!e.payload.running) refresh(); });
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => {
    if (!mine) return setKids(null);
    if (cwd === root) return setKids(mine.top_dirs);
    call<StorageEntry[]>("storage_children", { dir: cwd }).then((r) => setKids(r ?? []));
  }, [cwd, mine]);

  const running = prog?.running && prog.root.toLowerCase() === root.toLowerCase();
  const otherRunning = prog?.running && !running;
  const start = () => run("scan", () => call("storage_scan", { root }), () => undefined).then(() => { setPath([root]); setSel(new Map()); });
  const toggle = (p: string, size: number, v: boolean) => setSel((m) => { const n = new Map(m); if (v) n.set(p, size); else n.delete(p); return n; });
  const selBytes = [...sel.values()].reduce((a, b) => a + b, 0);
  const recycle = () => run("rec", () => call<string>("storage_recycle", { paths: [...sel.keys()] })).then(() => {
    setSel(new Map());
    refresh();
    if (cwd !== root) call<StorageEntry[]>("storage_children", { dir: cwd }).then((r) => setKids(r ?? []));
  });
  const maxKid = useMemo(() => Math.max(1, ...(kids ?? []).map((k) => k.size)), [kids]);
  const cleanTotal = (targets ?? []).reduce((a, t) => a + t.size, 0);

  return (
    <div>
      <button onClick={onBack} className="mb-3 flex items-center gap-1.5 text-sm text-muted hover:text-fg"><ArrowLeft size={15} />{tx("Retour")}</button>
      <div className="mb-[var(--gap)] flex flex-wrap items-end justify-between gap-4">
        <div className="flex items-center gap-4">
          <div className="grid h-14 w-14 place-items-center rounded-2xl bg-primary/15 text-primary"><HardDrive size={28} /></div>
          <div>
            <h1 className="font-display text-2xl font-bold">{tx("Analyse du disque {0}", root.replace(/\\$/, ""))}</h1>
            <div className="text-sm text-muted">{disk ? tx("{0} utilisés sur {1} · {2} libres", bytes(disk.total - disk.free), bytes(disk.total, 0), bytes(disk.free)) : ""}{mine ? ` ${tx("· analysé le {0} en {1}", dateTime(mine.ts), duration(mine.elapsed_ms))}` : ""}</div>
          </div>
        </div>
        {running ? (
          <Button kind="danger" icon={<Square size={15} />} onClick={() => call("storage_cancel")}>{tx("Arrêter")}</Button>
        ) : (
          <Button kind="primary" icon={<Play size={15} />} disabled={!!otherRunning} busy={busy === "scan"} onClick={start}>{mine ? tx("Relancer l'analyse") : tx("Analyser le disque")}</Button>
        )}
      </div>

      {running && prog && (
        <Card className="mb-[var(--gap)]">
          <div className="flex justify-between text-sm"><span>{prog.phase}</span><span className="tabular-nums text-muted">{tx("{0} fichiers · {1}", prog.files.toLocaleString(locale()), bytes(prog.bytes))}</span></div>
          <div className="my-2 h-2 overflow-hidden rounded-full bg-white/5"><div className="h-full rounded-full bg-primary transition-all" style={{ width: `${disk ? Math.min(100, (prog.bytes / Math.max(1, disk.total - disk.free)) * 100) : 30}%` }} /></div>
          <div className="truncate text-xs text-muted">{prog.current}</div>
        </Card>
      )}
      {otherRunning && <div className="mb-[var(--gap)]"><Notice kind="info">{tx("Analyse de {0} en cours : attendez la fin pour lancer celle-ci.", prog?.root)}</Notice></div>}

      {!mine && !running ? (
        <Card>
          <Empty title={tx("Pas encore analysé")} icon={<FolderSearch size={32} />}>
            <p className="max-w-md text-sm">{tx("L'analyse lit tout le disque (environ une minute pour 1 To), sans rien modifier. Vous verrez ensuite ce qui prend de la place, les fichiers en double et les caches à vider.")}</p>
          </Empty>
        </Card>
      ) : mine && (
        <>
          <div className="mb-[var(--gap)] grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div className="card p-4"><div className="text-xs text-muted">{tx("Fichiers analysés")}</div><div className="font-display text-2xl font-semibold">{mine.files.toLocaleString(locale())}</div><div className="text-[11px] text-muted">{bytes(mine.bytes)}{mine.denied ? ` ${tx("· {0} dossiers protégés non lus", mine.denied)}` : ""}</div></div>
            <div className="card p-4"><div className="text-xs text-muted">{tx("Plus gros dossier")}</div><div className="truncate font-display text-2xl font-semibold">{mine.top_dirs[0] ? bytes(mine.top_dirs[0].size) : "—"}</div><div className="truncate text-[11px] text-muted">{mine.top_dirs[0]?.name}</div></div>
            <div className="card p-4"><div className="text-xs text-muted">{tx("Doublons récupérables")}</div><div className="font-display text-2xl font-semibold">{bytes(mine.dup_waste)}</div><div className="text-[11px] text-muted">{tx("{0} groupes de fichiers identiques", mine.duplicates.length)}</div></div>
            <div className="card p-4"><div className="text-xs text-muted">{tx("Caches à vider")}</div><div className="font-display text-2xl font-semibold">{bytes(cleanTotal)}</div><div className="text-[11px] text-muted">{tx("reconstruits automatiquement")}</div></div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <Tabs<Tab> value={tab} onChange={setTab} tabs={[
              { id: "dirs", label: tx("Dossiers"), icon: <Folder size={14} /> },
              { id: "files", label: tx("Plus gros fichiers"), icon: <File size={14} /> },
              { id: "dups", label: tx("Doublons"), icon: <Copy size={14} /> },
              { id: "clean", label: tx("Nettoyage"), icon: <Sparkles size={14} /> },
              { id: "types", label: tx("Types"), icon: <PieChart size={14} /> },
            ]} />
            {sel.size > 0 && (
              <div className="mb-4 flex items-center gap-2">
                <span className="text-sm text-muted">{tx("{0} sélectionné(s) · {1}", sel.size, bytes(selBytes))}</span>
                <Button small kind="ghost" onClick={() => setSel(new Map())}>{tx("Désélectionner")}</Button>
                <Confirm text={tx("Mettre {0} élément(s) ({1}) à la corbeille ? Vous pourrez les restaurer depuis la corbeille ; l'espace est libéré quand vous la videz.", sel.size, bytes(selBytes))} onConfirm={recycle}>
                  {(o) => <Button small kind="danger" icon={<Trash2 size={13} />} busy={busy === "rec"} onClick={o}>{tx("Mettre à la corbeille")}</Button>}
                </Confirm>
              </div>
            )}
          </div>

          {tab === "dirs" && (
            <Card>
              <div className="mb-3 flex flex-wrap items-center gap-1 text-sm">
                {path.map((p, i) => (
                  <span key={p} className="flex items-center gap-1">
                    {i > 0 && <ChevronRight size={14} className="text-muted" />}
                    <button className={i === path.length - 1 ? "font-medium" : "text-muted hover:text-fg"} onClick={() => setPath(path.slice(0, i + 1))}>{i === 0 ? root.replace(/\\$/, "") : p.split("\\").pop()}</button>
                  </span>
                ))}
              </div>
              {!kids ? <p className="text-sm text-muted">{tx("Chargement…")}</p> : kids.length === 0 ? <p className="text-sm text-muted">{tx("Dossier vide.")}</p> : (
                <div>{kids.map((k) => <Line key={k.path} e={k} max={maxKid} checked={sel.has(k.path)} onCheck={(v) => toggle(k.path, k.size, v)} onOpen={() => setPath([...path, k.path])} />)}</div>
              )}
              <p className="mt-3 text-xs text-muted"><Lock size={11} className="mr-1 inline" />{tx("Windows, Program Files, ProgramData et votre dossier utilisateur sont verrouillés : désinstallez les programmes et jeux depuis Windows ou leur lanceur.")}</p>
            </Card>
          )}

          {tab === "files" && (
            <Card>
              {mine.top_files.slice(0, 150).map((f) => (
                <div key={f.path}>
                  <Line e={f} max={mine.top_files[0]?.size ?? 1} checked={sel.has(f.path)} onCheck={(v) => toggle(f.path, f.size, v)} />
                  <div className="-mt-1 mb-1 truncate pl-9 text-[11px] text-muted">{f.path.slice(0, f.path.length - f.name.length)}{f.modified ? ` ${tx("· modifié le {0}", dateTime(f.modified))}` : ""}</div>
                </div>
              ))}
            </Card>
          )}

          {tab === "dups" && (
            <Card>
              {mine.duplicates.length === 0 ? <Empty title={tx("Aucun doublon de plus de 1 Mo")} icon={<Copy size={28} />} /> : (
                <>
                  <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                    <p className="text-xs text-muted">{tx("Vos fichiers personnels identiques (vidéos, images, musique, archives, documents), vérifiés octet par octet. Les fichiers de programmes, launchers, jeux et pilotes ne sont jamais proposés : deux programmes peuvent avoir besoin de la même copie.")}</p>
                    <Button small onClick={() => setSel(() => { const n = new Map<string, number>(); mine.duplicates.filter((g) => !g.risky).forEach((g) => g.paths.slice(1).forEach((p) => n.set(p, g.size))); return n; })}>{tx("Cocher les copies (garder 1 exemplaire)")}</Button>
                  </div>
                  <div className="space-y-3">
                    {mine.duplicates.slice(0, 120).map((g, i) => (
                      <div key={i} className={`rounded-xl border p-3 ${g.risky ? "border-amber-500/40 bg-amber-500/5" : "border-line bg-panel2/40"}`}>
                        <div className="mb-1 text-sm font-medium">{g.paths[0].split("\\").pop()} <span className="text-muted">· {bytes(g.size)} × {g.paths.length}</span></div>
                        {g.risky && <div className="mb-1 text-xs text-amber-300">{tx("Prudence : une copie est rangée avec un programme, qui en a peut-être besoin. Non cochée automatiquement.")}</div>}
                        {g.paths.map((p) => (
                          <label key={p} className="flex cursor-pointer items-center gap-2 py-0.5 text-xs">
                            <input type="checkbox" checked={sel.has(p)} onChange={(e) => toggle(p, g.size, e.target.checked)} />
                            <span className="truncate text-muted" title={p}>{p}</span>
                            <button className="shrink-0 text-muted hover:text-fg" onClick={(e) => { e.preventDefault(); call("reveal_path", { path: p }); }}>{tx("Afficher")}</button>
                          </label>
                        ))}
                      </div>
                    ))}
                  </div>
                </>
              )}
            </Card>
          )}

          {tab === "clean" && (
            <Card>
              <div className="space-y-2">
                {(targets ?? []).map((t) => (
                  <div key={t.id} className="flex items-center justify-between gap-4 rounded-xl border border-line bg-panel2/40 p-3">
                    <div className="min-w-0">
                      <div className="font-medium">{t.label} <span className="ml-1 text-sm text-muted">{bytes(t.size)}</span></div>
                      <div className="text-xs text-muted">{t.why}</div>
                    </div>
                    <Confirm text={tx("Vider « {0} » ({1}) ? Ces fichiers sont supprimés définitivement (pas de corbeille) ; ils seront recréés si besoin. Les fichiers en cours d'utilisation sont ignorés.", t.label, bytes(t.size))} onConfirm={() => run("cl:" + t.id, () => call<string>("storage_clean", { id: t.id })).then(reloadTargets)}>
                      {(o) => <Button small busy={busy === "cl:" + t.id} disabled={t.size < 1024 * 1024} onClick={o}>{tx("Vider")}</Button>}
                    </Confirm>
                  </div>
                ))}
              </div>
              <p className="mt-3 text-xs text-muted">{tx("Windows Update et les dossiers système peuvent demander les droits administrateur : ce qui est refusé est simplement ignoré.")}</p>
            </Card>
          )}

          {tab === "types" && (
            <Card>
              {mine.types.map((t) => (
                <div key={t.kind} className="grid grid-cols-[200px_1fr_120px] items-center gap-3 py-1.5 text-sm">
                  <span>{t.kind}</span>
                  <SizeBar v={t.bytes} max={mine.types[0]?.bytes ?? 1} />
                  <span className="text-right tabular-nums">{bytes(t.bytes)} <span className="text-xs text-muted">({t.count.toLocaleString(locale())})</span></span>
                </div>
              ))}
            </Card>
          )}
        </>
      )}
    </div>
  );
}
