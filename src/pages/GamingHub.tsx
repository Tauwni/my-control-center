import { useEffect, useMemo, useState } from "react";
import GamePage from "./GamePage";
import GamePerformance from "./GamePerformance";
import OverlaySettings from "./OverlaySettings";
import { open } from "@tauri-apps/plugin-dialog";
import { BarChart3, Gamepad2, Layers, Heart, LibraryBig, Play, Plus, RefreshCw, Search, Star } from "lucide-react";
import { Button, Card, Empty, Field, Modal, PageHeader, Tabs } from "../components/ui";
import { call, imgSrc, type Game, type GameExtra } from "../lib/api";
import { dateTime } from "../lib/format";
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
        <div className="flex h-full w-full flex-col items-center justify-center gap-4 p-4 text-center" style={{ background: `radial-gradient(circle at 50% 35%, ${PLATFORM_COLORS[g.platform] ?? "#333"}cc, #0b0d12 75%)` }}>
          {g.icon && <img src={imgSrc(g.icon)} className="h-24 w-24 object-contain drop-shadow-[0_8px_24px_rgba(0,0,0,.6)]" draggable={false} />}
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

export default function GamingHub({ openId }: { openId?: string | null }) {
  const { cfg, update } = useConfig();
  const { push } = useToast();
  const { run } = useAction();
  const [games, loading, , reload] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [extra] = useLoad(() => call<GameExtra>("games_extra"), [], 5000);
  const [q, setQ] = useState("");
  const [platform, setPlatform] = useState("");
  const [onlyFav, setOnlyFav] = useState(false);
  const [sort, setSort] = useState<"name" | "recent" | "time">("name");
  const [sel, setSel] = useState<Game | null>(null);
  const [tab, setTab] = useState<"library" | "perf" | "overlay">("library");
  // asked by another page (home): open this game as soon as the list is there
  useEffect(() => {
    const g = openId ? games?.find((x) => x.id === openId) : null;
    if (g) setSel(g);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openId, games !== null]);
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

  if (sel) {
    const live = games?.find((x) => x.id === sel.id) ?? sel;
    return (
      <GamePage
        g={live}
        running={running.has(live.id)}
        onBack={() => setSel(null)}
        onPatch={(p) => patch(live.id, p)}
        onRule={() => createRule(live)}
        onRemoved={() => { update((d) => { d.games.manual = d.games.manual.filter((m) => m.id !== live.id); }); setSel(null); refresh(); }}
      />
    );
  }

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

      <Tabs value={tab} onChange={setTab} tabs={[{ id: "library", label: "Bibliothèque", icon: <LibraryBig size={14} /> }, { id: "perf", label: "Performances", icon: <BarChart3 size={14} /> }, { id: "overlay", label: "Overlay", icon: <Layers size={14} /> }]} />
      {tab === "overlay" ? (
        <OverlaySettings />
      ) : tab === "perf" ? (
        <GamePerformance onOpen={(id) => { const g = games?.find((x) => x.id === id); if (g) setSel(g); }} />
      ) : (<>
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

      </>)}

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
