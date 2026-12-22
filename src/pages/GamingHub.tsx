import { lazy, useEffect, useMemo, useState } from "react";
import GamePage from "./GamePage";
import OverlaySettings from "./OverlaySettings";
import { open } from "@tauri-apps/plugin-dialog";
import { BarChart3, Gamepad2, Layers, Heart, LibraryBig, Plus, RefreshCw, Search, Star } from "lucide-react";
import { Button, Card, Empty, Field, Modal, PageHeader, Tabs } from "../components/ui";
import { GameArt, PlayDot } from "../components/GameArt";
import { launchGame } from "../lib/launch";
import { morphCover } from "../lib/motion";
import { useRemembered, useScrollMemory } from "../lib/memory";
import { call, type Game, type GameExtra } from "../lib/api";
import { dateTime } from "../lib/format";
import { useAction, useConfig, useLoad, useToast } from "../lib/store";
import { t } from "../lib/i18n";

/** The cover opens the game page, the round button launches the game: two buttons side by side. */
function Cover({ g, running, onOpen, onPlay }: { g: Game; running: boolean; onOpen: () => void; onPlay: () => void }) {
  return (
    <div className="group relative aspect-[2/3] transition duration-200 hover:-translate-y-1">
      <button data-cover={g.id} onClick={onOpen} title={t("Ouvrir la fiche de {0}", g.name)} className="relative block h-full w-full overflow-hidden rounded-2xl border border-line bg-panel2 text-left transition group-hover:border-white/30">
        <GameArt g={g} className="h-full w-full" />
        <span className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/90 to-transparent p-3 pt-10 group-focus-within:pr-16 group-hover:pr-16">
          <span className="block truncate text-sm font-semibold">{g.name}</span>
          <span className="block truncate text-[11px] text-white/70">{g.platform}{g.category ? ` · ${g.category}` : ""}</span>
        </span>
        {g.favorite && <Star size={16} aria-label={t("Favori")} className="absolute right-2 top-2 fill-yellow-400 text-yellow-400" />}
        {running && <span className="absolute left-2 top-2 rounded-md bg-ok px-2 py-0.5 text-[10px] font-bold text-black">{t("En cours")}</span>}
      </button>
      {!running && <PlayDot g={g} onPlay={onPlay} className="absolute bottom-2.5 right-2.5" />}
    </div>
  );
}

const GamePerformance = lazy(() => import("./GamePerformance"));

export default function GamingHub({ openId, onHome }: { openId?: string | null; onHome?: () => void }) {
  const { cfg, update } = useConfig();
  const { push } = useToast();
  const { run } = useAction();
  const [games, loading, , reload] = useLoad(() => call<Game[]>("games_list", { refresh: false }), []);
  const [extra] = useLoad(() => call<GameExtra>("games_extra"), [], 5000);
  const [q, setQ] = useRemembered("hub:q", "");
  const [platform, setPlatform] = useRemembered("hub:platform", "");
  const [onlyFav, setOnlyFav] = useRemembered("hub:fav", false);
  const [sort, setSort] = useRemembered<"name" | "recent" | "time">("hub:sort", "name");
  const [sel, setSel] = useState<Game | null>(null);
  const [tab, setTab] = useRemembered<"library" | "perf" | "overlay">("hub:tab", "library");
  // asked by another page (home): open this game as soon as the list is there
  useEffect(() => {
    const g = openId ? games?.find((x) => x.id === openId) : null;
    if (g) setSel(g);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openId, games !== null]);
  const [adding, setAdding] = useState(false);
  const [form, setForm] = useState({ name: "", exe: "", args: "", cover: "", category: "" });

  useScrollMemory(sel || openId ? null : `hub:${tab}`, games !== null);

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
      d.automation.rules.push({ id, name: t("{0} : profil de jeu", g.name), enabled: true, trigger: { kind: "game_start", game_id: g.id }, actions: [{ kind: "rgb_profile", value: "Gaming" }, { kind: "wallpaper_pause", value: "" }], restore_on_stop: true });
    });
    push("ok", t("Profil automatique créé pour {0} : modifiez ses actions dans Automatisations.", g.name));
  };

  const pick = async (key: "exe" | "cover") => {
    const r = await open({ multiple: false, filters: key === "exe" ? [{ name: t("Programme"), extensions: ["exe", "lnk", "bat", "url"] }] : [{ name: t("Image"), extensions: ["png", "jpg", "jpeg", "webp"] }] });
    if (typeof r === "string") setForm((f) => ({ ...f, [key]: r, name: key === "exe" && !f.name ? r.split(/[\\/]/).pop()!.replace(/\.\w+$/, "") : f.name }));
  };

  const running = new Set(extra?.running ?? []);

  if (sel) {
    const live = games?.find((x) => x.id === sel.id) ?? sel;
    return (
      <GamePage
        g={live}
        running={running.has(live.id)}
        backLabel={openId ? t("Accueil") : t("Mes jeux")}
        onBack={() => morphCover(live.id, () => (openId ? onHome?.() : setSel(null)))}
        onPatch={(p) => patch(live.id, p)}
        onRule={() => createRule(live)}
        onRemoved={() => { update((d) => { d.games.manual = d.games.manual.filter((m) => m.id !== live.id); }); setSel(null); refresh(); }}
      />
    );
  }

  return (
    <>
      <PageHeader
        title={t("Mes jeux")}
        subtitle={t("{0} jeux · Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot, manuels", games?.length ?? 0)}
        icon={<Gamepad2 />}
        actions={
          <>
            <Button icon={<RefreshCw size={15} />} busy={loading} onClick={refresh}>{t("Rescanner")}</Button>
            <Button kind="primary" icon={<Plus size={15} />} onClick={() => setAdding(true)}>{t("Ajouter un jeu")}</Button>
          </>
        }
      />

      <Tabs value={tab} onChange={setTab} tabs={[{ id: "library", label: t("Bibliothèque"), icon: <LibraryBig size={14} /> }, { id: "perf", label: t("Performances"), icon: <BarChart3 size={14} /> }, { id: "overlay", label: "Overlay", icon: <Layers size={14} /> }]} />
      {tab === "overlay" ? (
        <OverlaySettings />
      ) : tab === "perf" ? (
        <GamePerformance known={new Set((games ?? []).map((g) => g.id))} onOpen={(id) => { const g = games?.find((x) => x.id === id); if (g) setSel(g); }} />
      ) : (<>
      <div className="mb-5 flex flex-wrap items-center gap-2">
        <div className="relative">
          <Search size={15} className="absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
          <input type="text" aria-label={t("Rechercher un jeu")} placeholder={t("Rechercher…")} value={q} onChange={(e) => setQ(e.target.value)} className="w-64 !pl-9" />
        </div>
        <select aria-label={t("Plateforme")} value={platform} onChange={(e) => setPlatform(e.target.value)}>
          <option value="">{t("Toutes les plateformes")}</option>
          {platforms.map((p) => <option key={p}>{p}</option>)}
        </select>
        <select aria-label={t("Trier par")} value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}>
          <option value="name">{t("Nom")}</option>
          <option value="recent">{t("Joués récemment")}</option>
          <option value="time">{t("Temps de jeu")}</option>
        </select>
        <Button kind={onlyFav ? "primary" : "soft"} icon={<Heart size={15} />} onClick={() => setOnlyFav(!onlyFav)}>{t("Favoris")}</Button>
      </div>

      {list.length === 0 ? (
        <Empty title={loading ? t("Recherche des jeux…") : t("Aucun jeu")} icon={<Gamepad2 size={32} />} />
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-4">
          {list.map((g) => <Cover key={g.id} g={g} running={running.has(g.id)} onOpen={() => morphCover(g.id, () => setSel(g))} onPlay={() => launchGame(g)} />)}
        </div>
      )}

      {(extra?.launches.length ?? 0) > 0 && (
        <Card className="mt-6" title={t("Historique de lancement")}>
          <div className="grid grid-cols-1 gap-1 text-sm md:grid-cols-2">
            {extra!.launches.slice(0, 10).map(([ts, , name], i) => (
              <div key={i} className="flex justify-between rounded-lg bg-panel2/40 px-3 py-1.5"><span>{name}</span><span className="text-muted">{dateTime(ts)}</span></div>
            ))}
          </div>
        </Card>
      )}

      </>)}

      <Modal open={adding} onClose={() => setAdding(false)} title={t("Ajouter un jeu manuellement")}>
        <div className="space-y-3">
          <Field label={t("Exécutable")}>
            <div className="flex gap-2"><input type="text" className="flex-1" value={form.exe} onChange={(e) => setForm({ ...form, exe: e.target.value })} /><Button onClick={() => pick("exe")}>{t("Parcourir")}</Button></div>
          </Field>
          <Field label={t("Nom")}><input type="text" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></Field>
          <Field label={t("Arguments (optionnel)")}><input type="text" value={form.args} onChange={(e) => setForm({ ...form, args: e.target.value })} /></Field>
          <Field label={t("Jaquette (optionnel)")}>
            <div className="flex gap-2"><input type="text" className="flex-1" value={form.cover} onChange={(e) => setForm({ ...form, cover: e.target.value })} /><Button onClick={() => pick("cover")}>{t("Parcourir")}</Button></div>
          </Field>
          <Field label={t("Catégorie (optionnel)")}><input type="text" value={form.category} onChange={(e) => setForm({ ...form, category: e.target.value })} /></Field>
          <div className="flex justify-end gap-2 pt-2">
            <Button kind="ghost" onClick={() => setAdding(false)}>{t("Annuler")}</Button>
            <Button kind="primary" disabled={!form.exe || !form.name} onClick={() => run("add", () => call("game_add_manual", form), () => t("{0} ajouté", form.name)).then(async () => {
              const c = await call<typeof cfg>("get_config");
              if (c) update((d) => { d.games.manual = c.games.manual; });
              setAdding(false);
              setForm({ name: "", exe: "", args: "", cover: "", category: "" });
              refresh();
            })}>{t("Ajouter")}</Button>
          </div>
        </div>
      </Modal>
    </>
  );
}
