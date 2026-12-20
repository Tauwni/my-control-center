import { useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Bot, EyeOff, FolderOpen, Gamepad2, Heart, Play, Plus, RefreshCw, Search, Star, Trash2 } from "lucide-react";
import { Button, Card, Empty, Field, Modal, PageHeader, StatusBadge } from "../components/ui";
import { call, imgSrc, type Game, type GameExtra } from "../lib/api";
import { dateTime, duration } from "../lib/format";
import { useAction, useConfig, useLoad, useToast } from "../lib/store";

const PLATFORM_COLORS: Record<string, string> = {
  Steam: "#1b2838", "Epic Games": "#2a2a2a", Xbox: "#107c10", "Ubisoft Connect": "#0070ff", "EA App": "#ff4747", "Battle.net": "#148eff", Riot: "#d13639", Manuel: "#555",
};

function Cover({ g, running, onClick }: { g: Game; running: boolean; onClick: () => void }) {
  const [broken, setBroken] = useState(false);
  const src = imgSrc(g.cover);
  const isLogo = g.platform === "Xbox";
  return (
    <button onClick={onClick} className="group relative aspect-[2/3] overflow-hidden rounded-2xl border border-line bg-panel2 text-left transition hover:-translate-y-1 hover:border-primary/60 hover:shadow-[var(--glow)]">
      {src && !broken ? (
        <img src={src} onError={() => setBroken(true)} className={`h-full w-full ${isLogo ? "object-contain p-8" : "object-cover"}`} style={isLogo ? { background: PLATFORM_COLORS.Xbox } : undefined} loading="lazy" draggable={false} />
      ) : (
        <div className="grid h-full w-full place-items-center p-4 text-center" style={{ background: `linear-gradient(160deg, ${PLATFORM_COLORS[g.platform] ?? "#333"}, #0b0d12)` }}>
          <span className="font-display text-lg font-semibold">{g.name}</span>
        </div>
      )}
      <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/90 to-transparent p-3 pt-10">
        <div className="truncate text-sm font-semibold">{g.name}</div>
        <div className="text-[11px] text-white/60">{g.platform}{g.category ? ` · ${g.category}` : ""}</div>
      </div>
      {g.favorite && <Star size={16} className="absolute right-2 top-2 fill-yellow-400 text-yellow-400" />}
      {running && <span className="absolute left-2 top-2 rounded-md bg-ok px-2 py-0.5 text-[10px] font-bold text-black">EN COURS</span>}
      <div className="absolute inset-0 grid place-items-center bg-black/40 opacity-0 transition group-hover:opacity-100">
        <Play size={42} className="fill-white text-white drop-shadow-lg" />
      </div>
    </button>
  );
}

export default function GamingHub() {
  const { cfg, update } = useConfig();
  const { push } = useToast();
  const { run, busy } = useAction();
  const [games, loading, , reload] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [extra, , , reloadExtra] = useLoad(() => call<GameExtra>("games_extra"), [], 5000);
  const [q, setQ] = useState("");
  const [platform, setPlatform] = useState("");
  const [onlyFav, setOnlyFav] = useState(false);
  const [sort, setSort] = useState<"name" | "recent" | "time">("name");
  const [sel, setSel] = useState<Game | null>(null);
  const [adding, setAdding] = useState(false);
  const [form, setForm] = useState({ name: "", exe: "", args: "", cover: "", category: "" });

  const playMap = useMemo(() => new Map((extra?.playtime ?? []).map((p) => [p.game_id, p])), [extra]);
  const platforms = [...new Set((games ?? []).map((g) => g.platform))].sort();
  const list = useMemo(() => {
    let l = (games ?? []).filter((g) => (!q || g.name.toLowerCase().includes(q.toLowerCase())) && (!platform || g.platform === platform) && (!onlyFav || g.favorite));
    if (sort === "recent") l = [...l].sort((a, b) => (playMap.get(b.id)?.last ?? 0) - (playMap.get(a.id)?.last ?? 0));
    if (sort === "time") l = [...l].sort((a, b) => (playMap.get(b.id)?.total_ms ?? 0) - (playMap.get(a.id)?.total_ms ?? 0));
    return [...l.filter((g) => g.favorite), ...l.filter((g) => !g.favorite)];
  }, [games, q, platform, onlyFav, sort, playMap]);

  const refresh = () => call<Game[]>("games_list", { refresh: true }).then(() => reload());
  const patch = (id: string, p: { favorite?: boolean; category?: string; hidden?: boolean }) =>
    call("game_update", { id, favorite: p.favorite ?? null, category: p.category ?? null, hidden: p.hidden ?? null }).then(() => {
      update((d) => {
        if (p.favorite !== undefined) { d.games.favorites = d.games.favorites.filter((x) => x !== id); if (p.favorite) d.games.favorites.push(id); }
        if (p.category !== undefined) { if (p.category) d.games.categories[id] = p.category; else delete d.games.categories[id]; }
        if (p.hidden) d.games.hidden.push(id);
      });
      reload();
    });

  const createRule = (g: Game) => {
    update((d) => {
      const id = `game-${g.id}`;
      if (d.automation.rules.some((r) => r.id === id)) return;
      d.automation.rules.push({ id, name: `${g.name} : profil de jeu`, enabled: true, trigger: { kind: "game_start", game_id: g.id }, actions: [{ kind: "rgb_profile", value: "Gaming" }, { kind: "wallpaper_pause", value: "" }], restore_on_stop: true });
    });
    push("ok", `Profil automatique créé pour ${g.name} : modifiez ses actions dans Automation Center.`);
  };

  const pick = async (key: "exe" | "cover") => {
    const r = await open({ multiple: false, filters: key === "exe" ? [{ name: "Programme", extensions: ["exe", "lnk", "bat", "url"] }] : [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp"] }] });
    if (typeof r === "string") setForm((f) => ({ ...f, [key]: r, name: key === "exe" && !f.name ? r.split(/[\\/]/).pop()!.replace(/\.\w+$/, "") : f.name }));
  };

  const running = new Set(extra?.running ?? []);

  return (
    <>
      <PageHeader
        title="Gaming Hub"
        subtitle={`${games?.length ?? 0} jeux · Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot, manuels`}
        icon={<Gamepad2 />}
        actions={
          <>
            <Button icon={<RefreshCw size={15} />} busy={loading} onClick={refresh}>Rescanner</Button>
            <Button kind="primary" icon={<Plus size={15} />} onClick={() => setAdding(true)}>Ajouter un jeu</Button>
          </>
        }
      />

      <div className="mb-5 flex flex-wrap items-center gap-2">
        <div className="relative">
          <Search size={15} className="absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
          <input type="text" placeholder="Rechercher…" value={q} onChange={(e) => setQ(e.target.value)} className="w-64 !pl-9" />
        </div>
        <select value={platform} onChange={(e) => setPlatform(e.target.value)}>
          <option value="">Toutes les plateformes</option>
          {platforms.map((p) => <option key={p}>{p}</option>)}
        </select>
        <select value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}>
          <option value="name">Nom</option>
          <option value="recent">Joués récemment</option>
          <option value="time">Temps de jeu</option>
        </select>
        <Button kind={onlyFav ? "primary" : "soft"} icon={<Heart size={15} />} onClick={() => setOnlyFav(!onlyFav)}>Favoris</Button>
      </div>

      {list.length === 0 ? (
        <Empty title={loading ? "Recherche des jeux…" : "Aucun jeu"} icon={<Gamepad2 size={32} />} />
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-4">
          {list.map((g) => <Cover key={g.id} g={g} running={running.has(g.id)} onClick={() => setSel(g)} />)}
        </div>
      )}

      {(extra?.launches.length ?? 0) > 0 && (
        <Card className="mt-6" title="Historique de lancement">
          <div className="grid grid-cols-1 gap-1 text-sm md:grid-cols-2">
            {extra!.launches.slice(0, 10).map(([ts, , name], i) => (
              <div key={i} className="flex justify-between rounded-lg bg-panel2/40 px-3 py-1.5"><span>{name}</span><span className="text-muted">{dateTime(ts)}</span></div>
            ))}
          </div>
        </Card>
      )}

      <Modal open={!!sel} onClose={() => setSel(null)} title={sel?.name ?? ""} width={720}>
        {sel && (
          <div>
            {sel.hero && (
              <div className="-mx-6 -mt-2 mb-4 h-48 overflow-hidden">
                <img src={imgSrc(sel.hero)} className="h-full w-full object-cover" onError={(e) => ((e.target as HTMLImageElement).style.display = "none")} />
              </div>
            )}
            <div className="mb-4 flex flex-wrap items-center gap-2">
              <StatusBadge status="ok">{sel.platform}</StatusBadge>
              {running.has(sel.id) && <StatusBadge status="ok">En cours d'exécution</StatusBadge>}
              {!sel.direct_launch && <StatusBadge status="partial">Ouverture via le lanceur {sel.platform}</StatusBadge>}
            </div>
            <div className="mb-4 grid grid-cols-3 gap-3 text-sm">
              <div className="rounded-lg bg-panel2/60 p-3"><div className="text-xs text-muted">Temps de jeu (mesuré ici)</div><div className="font-semibold">{playMap.get(sel.id) ? duration(playMap.get(sel.id)!.total_ms) : "—"}</div></div>
              <div className="rounded-lg bg-panel2/60 p-3"><div className="text-xs text-muted">Sessions</div><div className="font-semibold">{playMap.get(sel.id)?.sessions ?? 0}</div></div>
              <div className="rounded-lg bg-panel2/60 p-3"><div className="text-xs text-muted">Dernière session</div><div className="font-semibold">{playMap.get(sel.id) ? dateTime(playMap.get(sel.id)!.last) : "—"}</div></div>
            </div>
            <div className="mb-4 truncate text-xs text-muted selectable" title={sel.install_dir}>{sel.install_dir}</div>
            <Field label="Catégorie">
              <input type="text" defaultValue={sel.category} placeholder="ex. FPS, Coop, Course…" onBlur={(e) => patch(sel.id, { category: e.target.value.trim() })} />
            </Field>
            <div className="mt-5 flex flex-wrap gap-2">
              <Button kind="primary" icon={<Play size={15} />} busy={busy === "launch"} onClick={() => run("launch", () => call<string>("game_launch", { id: sel.id })).then(reloadExtra)}>Jouer</Button>
              <Button icon={<Star size={15} />} onClick={() => { patch(sel.id, { favorite: !sel.favorite }); setSel({ ...sel, favorite: !sel.favorite }); }}>{sel.favorite ? "Retirer des favoris" : "Favori"}</Button>
              <Button icon={<Bot size={15} />} onClick={() => createRule(sel)}>Profil automatique</Button>
              <Button kind="ghost" icon={<FolderOpen size={15} />} onClick={() => call("open_target", { target: sel.install_dir })}>Dossier</Button>
              {sel.platform === "Manuel" ? (
                <Button kind="danger" icon={<Trash2 size={15} />} onClick={() => call("game_remove_manual", { id: sel.id }).then(() => { update((d) => { d.games.manual = d.games.manual.filter((m) => m.id !== sel.id); }); setSel(null); refresh(); })}>Supprimer</Button>
              ) : (
                <Button kind="ghost" icon={<EyeOff size={15} />} onClick={() => { patch(sel.id, { hidden: true }); setSel(null); }}>Masquer</Button>
              )}
            </div>
          </div>
        )}
      </Modal>

      <Modal open={adding} onClose={() => setAdding(false)} title="Ajouter un jeu manuellement">
        <div className="space-y-3">
          <Field label="Exécutable">
            <div className="flex gap-2"><input type="text" className="flex-1" value={form.exe} onChange={(e) => setForm({ ...form, exe: e.target.value })} /><Button onClick={() => pick("exe")}>Parcourir</Button></div>
          </Field>
          <Field label="Nom"><input type="text" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></Field>
          <Field label="Arguments (optionnel)"><input type="text" value={form.args} onChange={(e) => setForm({ ...form, args: e.target.value })} /></Field>
          <Field label="Jaquette (optionnel)">
            <div className="flex gap-2"><input type="text" className="flex-1" value={form.cover} onChange={(e) => setForm({ ...form, cover: e.target.value })} /><Button onClick={() => pick("cover")}>Parcourir</Button></div>
          </Field>
          <Field label="Catégorie (optionnel)"><input type="text" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} /></Field>
          <div className="flex justify-end gap-2 pt-2">
            <Button kind="ghost" onClick={() => setAdding(false)}>Annuler</Button>
            <Button kind="primary" disabled={!form.exe || !form.name} onClick={() => run("add", () => call("game_add_manual", form), () => `${form.name} ajouté`).then(async () => {
              const c = await call<typeof cfg>("get_config");
              if (c) update((d) => { d.games.manual = c.games.manual; });
              setAdding(false);
              setForm({ name: "", exe: "", args: "", cover: "", category: "" });
              refresh();
            })}>Ajouter</Button>
          </div>
        </div>
      </Modal>
    </>
  );
}
