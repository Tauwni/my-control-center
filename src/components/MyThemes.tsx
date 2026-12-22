// Personal overlay themes: save the current look, apply, rename, delete, export / import a file.
import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Check, Download, Pencil, Plus, Trash2, Upload, X } from "lucide-react";
import { Button } from "./ui";
import { call, type SavedTheme } from "../lib/api";
import { useAction } from "../lib/store";
import { t as tx } from "../lib/i18n";

/** Settings that belong to the person, not to the look (same list as themes.rs). */
export const EXCLUDED: Record<"stats" | "input", string[]> = {
  stats: ["enabled", "only_in_game", "theme"],
  input: ["enabled", "theme", "layout", "iso", "show_keyboard", "show_mouse"],
};

export function styleOf(kind: "stats" | "input", cfg: object): Record<string, unknown> {
  return Object.fromEntries(Object.entries(cfg).filter(([k]) => !EXCLUDED[kind].includes(k)).map(([k, v]) => [k, structuredClone(v)]));
}

export function MyThemes({
  kind, themes, current, preview, onSave, onApply, onRename, onDelete, onImported,
}: {
  kind: "stats" | "input";
  themes: SavedTheme[];
  current: string;
  preview: (t: SavedTheme) => React.ReactNode;
  onSave: (name: string) => void;
  onApply: (t: SavedTheme) => void;
  onRename: (id: string, name: string) => void;
  onDelete: (id: string) => void;
  onImported: (t: SavedTheme) => void;
}) {
  const { run } = useAction();
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [editName, setEditName] = useState("");
  const mine = themes.filter((t) => t.kind === kind);

  const exportTheme = async (t: SavedTheme) => {
    const path = await save({ defaultPath: `${t.name.replace(/[\\/:*?"<>|]/g, "_")}.mcctheme`, filters: [{ name: tx("Thème MY CONTROL CENTER"), extensions: ["mcctheme"] }] });
    if (path) await run("exp", () => call("theme_export", { path, theme: t }), () => tx("Thème exporté : envoyez ce fichier à qui vous voulez"));
  };
  const importTheme = async () => {
    const path = await open({ multiple: false, filters: [{ name: tx("Thème MY CONTROL CENTER"), extensions: ["mcctheme", "json"] }] });
    if (!path || Array.isArray(path)) return;
    const t = await run("imp", () => call<SavedTheme>("theme_import", { path }));
    if (!t) return;
    if (t.kind !== kind) {
      await run("imp2", () => Promise.reject(kind === "stats" ? tx("Ce fichier est un thème de clavier : importez-le dans la carte « Overlay clavier / souris ».") : tx("Ce fichier est un thème de statistiques : importez-le dans la carte « Overlay de statistiques ».")));
      return;
    }
    onImported(t);
  };

  return (
    <div className="mb-5">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div className="text-xs font-semibold uppercase tracking-wide text-muted">{tx("Mes thèmes")}</div>
        <div className="flex gap-2">
          {naming ? (
            <form className="flex gap-1.5" onSubmit={(e) => { e.preventDefault(); if (name.trim()) { onSave(name.trim()); setName(""); setNaming(false); } }}>
              <input autoFocus type="text" maxLength={40} placeholder={tx("Nom du thème")} value={name} onChange={(e) => setName(e.target.value)} className="w-48" />
              <Button small submit kind="primary" icon={<Check size={13} />} disabled={!name.trim()}>{tx("Enregistrer")}</Button>
              <Button small kind="ghost" icon={<X size={13} />} onClick={() => setNaming(false)}>{tx("Annuler")}</Button>
            </form>
          ) : (
            <Button small kind="primary" icon={<Plus size={13} />} onClick={() => setNaming(true)}>{tx("Enregistrer le style actuel")}</Button>
          )}
          <Button small icon={<Upload size={13} />} onClick={importTheme}>{tx("Importer un fichier")}</Button>
        </div>
      </div>
      {mine.length === 0 ? (
        <p className="rounded-lg border border-dashed border-line p-3 text-xs text-muted">{tx("Réglez l'overlay comme vous voulez (thème de départ + couleurs, police, options avancées), puis « Enregistrer le style actuel ». Vous pourrez l'exporter en fichier .mcctheme pour le partager, et importer ceux des autres.")}</p>
      ) : (
        <div className="grid grid-cols-2 gap-2 md:grid-cols-3 xl:grid-cols-5">
          {mine.map((t) => (
            <div key={t.id} className={`rounded-xl border p-1.5 ${current === t.id ? "border-primary bg-primary/10" : "border-line"}`}>
              <button className="block w-full text-left" onClick={() => onApply(t)} title={tx("Appliquer")}>{preview(t)}</button>
              {editing === t.id ? (
                <form className="mt-1.5 flex gap-1" onSubmit={(e) => { e.preventDefault(); if (editName.trim()) onRename(t.id, editName.trim()); setEditing(null); }}>
                  <input autoFocus type="text" maxLength={40} value={editName} onChange={(e) => setEditName(e.target.value)} className="min-w-0 flex-1 !py-0.5 text-sm" />
                  <button className="text-emerald-300" title={tx("Valider")}><Check size={14} /></button>
                </form>
              ) : (
                <div className="mt-1 flex items-center gap-1 px-1">
                  <span className="min-w-0 flex-1 truncate text-sm font-medium" title={t.author ? tx("par {0}", t.author) : undefined}>{t.name}</span>
                  <button className="text-muted hover:text-fg" title={tx("Renommer")} onClick={() => { setEditing(t.id); setEditName(t.name); }}><Pencil size={13} /></button>
                  <button className="text-muted hover:text-fg" title={tx("Exporter en fichier")} onClick={() => exportTheme(t)}><Download size={13} /></button>
                  <button className="text-muted hover:text-badtext" title={tx("Supprimer")} onClick={() => onDelete(t.id)}><Trash2 size={13} /></button>
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
