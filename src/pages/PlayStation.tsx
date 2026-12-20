import { useState } from "react";
import { Activity, Download, FlaskConical, Gamepad, Maximize2, MonitorPlay, Radar, Radio, Save, Sparkles, X, Zap } from "lucide-react";
import { Button, Card, Confirm, Empty, Field, KV, Notice, PageHeader, StatusBadge, Tabs, Toggle } from "../components/ui";
import { call, type Console, type PsStatus, type RpProfile, type RpTest } from "../lib/api";
import { dateTime, num } from "../lib/format";
import { useAction, useConfig, useGpuVendor, useLive, useLoad } from "../lib/store";

type Tab = "console" | "remote" | "optimizer";

function ConsoleTab() {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [found, setFound] = useState<Console[] | null>(null);
  const [ping, setPing] = useState<Record<string, number | null>>({});
  const scan = () =>
    run("scan", () => call<Console[]>("ps_discover"), (r) => `${r.length} console(s) trouvée(s)`).then(async (r) => {
      if (!r) return;
      setFound(r);
      for (const c of r) {
        const p = await call<number | null>("ps_ping", { ip: c.ip });
        setPing((x) => ({ ...x, [c.ip]: p }));
      }
    });
  const fw = (v: string) => (v.length >= 4 ? `${parseInt(v.slice(0, 2), 10)}.${v.slice(2, 4)}` : v);
  return (
    <div className="grid grid-cols-12 gap-[var(--gap)]">
      <Card className="col-span-12 xl:col-span-7" title="Consoles sur le réseau local" icon={<Radar size={16} />} actions={<Button kind="primary" busy={busy === "scan"} onClick={scan}>Rechercher</Button>}>
        <Notice kind="experimental">
          La console répond à une requête de découverte en lecture seule (UDP 9302), celle qu'envoie l'application Remote Play officielle. Elle renvoie seulement son nom, son état et sa version système : aucune connexion, aucun identifiant, aucun réveil à distance. Format non documenté publiquement par Sony.
        </Notice>
        <div className="mt-4 space-y-2">
          {found === null && <p className="text-sm text-muted">Lancez une recherche.</p>}
          {found?.length === 0 && <Empty title="Aucune console n'a répondu">Vérifiez que la PS5 est allumée ou en mode repos avec « Rester connecté à Internet » activé, et sur le même réseau.</Empty>}
          {found?.map((c) => (
            <div key={c.ip} className="flex items-center justify-between rounded-xl bg-panel2/50 p-4">
              <div>
                <div className="font-display text-lg font-semibold">{c.host_name || c.host_type}</div>
                <div className="text-xs text-muted selectable">{c.host_type} · {c.ip} · ID {c.host_id} · logiciel système {fw(c.system_version)}</div>
                {c.running_app && <div className="text-xs">En cours : {c.running_app}</div>}
              </div>
              <div className="flex flex-col items-end gap-2">
                <StatusBadge status={c.state === "on" ? "ok" : c.state === "standby" ? "partial" : "missing"}>{c.state === "on" ? "Allumée" : c.state === "standby" ? "Mode repos" : `Code ${c.status_code}`}</StatusBadge>
                <span className="text-xs text-muted">Ping : {ping[c.ip] === undefined ? "…" : num(ping[c.ip], 0, "ms")}</span>
                {cfg?.remote_play.ps5_ip !== c.ip && <Button small icon={<Save size={13} />} onClick={() => update((d) => { d.remote_play.ps5_ip = c.ip; })}>Mémoriser</Button>}
              </div>
            </div>
          ))}
        </div>
      </Card>
      <Card className="col-span-12 xl:col-span-5" title="Ce qui est possible depuis le PC" icon={<Gamepad size={16} />}>
        <ul className="space-y-2 text-sm">
          <li className="flex gap-2"><StatusBadge status="ok">Oui</StatusBadge> État allumée / mode repos, nom, version système</li>
          <li className="flex gap-2"><StatusBadge status="ok">Oui</StatusBadge> Jouer via le client officiel PS Remote Play</li>
          <li className="flex gap-2"><StatusBadge status="ok">Oui</StatusBadge> Détection de la manette DualSense (USB / Bluetooth)</li>
          <li className="flex gap-2"><StatusBadge status="missing">Non</StatusBadge> Réveil, lancement de jeux, contrôle de la console : demande une connexion au compte PSN et le protocole privé de Sony</li>
        </ul>
        <div className="mt-4"><Field label="IP de la PS5 (latence, banc de test)"><input type="text" value={cfg?.remote_play.ps5_ip ?? ""} onChange={(e) => update((d) => { d.remote_play.ps5_ip = e.target.value.trim(); })} placeholder="192.168.1.x" /></Field></div>
      </Card>
    </div>
  );
}

function RemoteTab() {
  const { run, busy } = useAction();
  const { cfg } = useConfig();
  const [st, , , reload] = useLoad(() => call<PsStatus>("ps_status"), [], 3000);
  const [cr] = useLoad(() => call<{ count: number; last: number; module: string; amd_overlay: boolean }>("rp_crashes"), []);
  const rp = st?.remote_play;
  return (
    <div className="grid grid-cols-12 gap-[var(--gap)]">
      {cr && cr.count > 0 && (
        <div className="col-span-12">
          <Notice kind="warn" title={`Remote Play s'est fermé tout seul ${cr.count} fois cette semaine`}>
            <p>Windows a enregistré un plantage de RemotePlay.exe (accès mémoire invalide) environ 20 s après le lancement, au moment où la page de connexion Sony s'affiche. Le PC et MY CONTROL CENTER ne sont pas en cause : ça arrive aussi en lançant Remote Play seul.</p>
            {cr.amd_overlay && <p className="mt-1">Piste n°1 sur ce PC : l'overlay d'AMD Software (Enregistrement &amp; diffusion) s'injecte dans Remote Play. Dans AMD Software : <b>Paramètres &gt; Préférences &gt; Overlay en jeu → désactivé</b> et <b>Enregistrement &amp; diffusion → désactivé</b>, puis relancez Remote Play.</p>}
            <p className="mt-1">Si ça continue : réinstallez PS Remote Play (dernière version) et mettez à jour Microsoft Edge WebView2.</p>
            {cr.amd_overlay && <div className="mt-2"><Button small onClick={() => call("amd_open_adrenalin")}>Ouvrir AMD Software</Button></div>}
          </Notice>
        </div>
      )}
      <Card className="col-span-12 xl:col-span-7" title="PS Remote Play" icon={<MonitorPlay size={16} />}>
        {!rp ? <p className="text-sm text-muted">Détection…</p> : !rp.installed ? (
          <div className="space-y-3">
            <Notice kind="warn" title="Client officiel PS Remote Play non installé">MY CONTROL CENTER pilote le client officiel de Sony, il ne réimplémente pas son protocole. Installez-le depuis le site de PlayStation, puis revenez ici.</Notice>
            <Button kind="primary" icon={<Download size={15} />} onClick={() => call("open_target", { target: rp.download_url })}>Page de téléchargement officielle</Button>
          </div>
        ) : (
          <>
            <div className="mb-4 flex flex-wrap items-center gap-2">
              <StatusBadge status="ok">Installé</StatusBadge>
              <StatusBadge status={rp.running ? "ok" : "off"}>{rp.running ? `Session ouverte (PID ${rp.pid})` : "Fermé"}</StatusBadge>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button kind="primary" icon={<MonitorPlay size={15} />} busy={busy === "launch"} onClick={() => run("launch", () => call<string>("rp_launch")).then(reload)}>{rp.running ? "Afficher" : "Lancer Remote Play"}</Button>
              <Button icon={<Maximize2 size={15} />} disabled={!rp.running} onClick={() => run("max", () => call<string>("rp_window", { action: "maximize" }), () => undefined)}>Agrandir / restaurer</Button>
              <Confirm text="Fermer PS Remote Play ? La session de jeu à distance sera coupée." onConfirm={() => run("close", () => call<string>("rp_window", { action: "close" }), () => "Session fermée").then(reload)}>
                {(o) => <Button kind="danger" icon={<X size={15} />} disabled={!rp.running} onClick={o}>Fermer la session</Button>}
              </Confirm>
              <Button icon={<Sparkles size={15} />} onClick={() => run("rgb", () => call<string[]>("rgb_apply_profile", { name: "PlayStation Remote Play" }), () => "Profil RGB PlayStation appliqué")}>Ambiance RGB PlayStation</Button>
            </div>
            {rp.running && (
              <div className="mt-5">
                <KV rows={[
                  ["Fenêtre", rp.window ? `${rp.window.title || "PS Remote Play"}` : "—"],
                  ["Taille d'affichage", rp.window ? `${rp.window.width} × ${rp.window.height}${rp.window.maximized ? " (agrandie)" : ""}` : "—"],
                  ["GPU utilisé par le client", num(rp.gpu, 1, "%")],
                  ["CPU utilisé par le client", num(rp.cpu, 1, "%")],
                  ["Mémoire", num(rp.mem_mb, 0, "Mo")],
                ]} />
                <p className="mt-3 text-xs text-muted">La définition et la fréquence d'images du flux reçu ne sont pas exposées par le client Sony : seule la taille de la fenêtre d'affichage est mesurable. La qualité de connexion est visible dans l'application Remote Play elle-même.</p>
              </div>
            )}
            <div className="mt-4 text-xs text-muted">Le flux vidéo reste dans la fenêtre du client officiel : l'intégrer dans MY CONTROL CENTER demanderait de capturer et réafficher sa fenêtre, ce qui ajoute de la latence. Le client s'ouvre donc dans sa propre fenêtre, pilotée d'ici.</div>
          </>
        )}
      </Card>
      <Card className="col-span-12 xl:col-span-5" title="Manettes" icon={<Gamepad size={16} />}>
        {st?.controllers.length ? st.controllers.map((c, i) => (
          <div key={i} className="mb-2 flex items-center justify-between rounded-xl bg-panel2/50 p-3">
            <div><div className="font-medium">{c.model}</div><div className="text-xs text-muted">{c.name}</div></div>
            <StatusBadge status={c.status === "OK" ? "ok" : "partial"}>{c.connection}</StatusBadge>
          </div>
        )) : <Empty title="Aucune manette PlayStation détectée">Branchez la DualSense en USB ou associez-la en Bluetooth.</Empty>}
        <div className="mt-4 text-xs text-muted">Profil Remote Play actif : <span className="text-fg">{cfg?.remote_play.active_profile}</span></div>
      </Card>
    </div>
  );
}

function OptimizerTab() {
  const { run, busy } = useAction();
  const { cfg } = useConfig();
  const { snap, rpRunning } = useLive();
  const [profiles] = useLoad(() => call<RpProfile[]>("rp_profiles"), []);
  const [tests, , , reloadTests] = useLoad(() => call<RpTest[]>("rp_tests"), []);
  const [benchProfile, setBenchProfile] = useState("Balanced");
  const [seconds, setSeconds] = useState(20);
  const [withFps, setWithFps] = useState(true);

  return (
    <div className="grid grid-cols-12 gap-[var(--gap)]">
      <Card className="col-span-12" title="Étude : FSR, upscaling et génération d'images sur le flux Remote Play" icon={<FlaskConical size={16} />}>
        <div className="grid grid-cols-1 gap-3 text-sm md:grid-cols-2 xl:grid-cols-4">
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">1. FSR dans le jeu PS5</div><p className="text-muted">Calculé par la PS5 avant l'encodage vidéo. Le PC reçoit déjà l'image finale : il n'a aucune prise dessus.</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">2. Traitement vidéo côté PC</div><p className="text-muted">Le client Sony décode le flux (720p à 4K selon les réglages) et le met lui-même à l'échelle de sa fenêtre. Aucun réglage exposé.</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">3. Upscaling spatial côté PC</div><p className="text-muted">RSR (FSR 1 du pilote) ne s'applique qu'aux jeux en plein écran rendus sous la définition native, pas à une application fenêtrée comme Remote Play. Une alternative réalisable : capturer la fenêtre et la réafficher via un shader FSR 1 (open source) sous Direct3D 11. Non livrée dans cette version, car elle ajoute de la latence et reste à valider.</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">4. Génération d'images (AFMF)</div><p className="text-muted">AFMF agit au niveau du pilote sur les applications DirectX 11/12 en plein écran. Compatibilité du client Remote Play non garantie par AMD : à vérifier avec le banc de test (FPS présentés). Elle ajoute au moins une image de latence et ne crée jamais d'images « natives » PS5.</p></div>
        </div>
        <p className="mt-3 text-xs text-muted">Aucun traitement côté PC n'augmente le framerate calculé par la PS5. La priorité reste la latence et la qualité d'image. Détails : docs/REMOTE_PLAY_AMD.md.</p>
      </Card>

      <Card className="col-span-12 xl:col-span-7" title="Profils Remote Play" icon={<Zap size={16} />}>
        <div className="space-y-2">
          {profiles?.map((p) => (
            <div key={p.name} className={`rounded-xl border p-3 ${cfg?.remote_play.active_profile === p.name ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2 font-medium">{p.name} {p.experimental && <StatusBadge status="experimental" />}{cfg?.remote_play.active_profile === p.name && <span className="text-xs text-primary">actif</span>}</div>
                  <div className="text-xs text-muted">{p.description}</div>
                  <div className="mt-1 text-[11px] text-muted">
                    Appliqué automatiquement : {[p.power_plan && "mode d'alimentation", p.game_mode !== null && "Mode Jeu", p.gpu_high_perf && "GPU hautes performances pour RemotePlay.exe", "priorité " + (p.high_priority ? "haute" : "normale"), p.maximize && "fenêtre agrandie"].filter(Boolean).join(" · ")}
                  </div>
                  <ul className="mt-1 list-inside list-disc text-[11px] text-muted/90">{p.manual.map((m, i) => <li key={i}>À faire à la main : {m}</li>)}</ul>
                </div>
                <Button small kind="primary" busy={busy === p.name} onClick={() => run(p.name, () => call<string[]>("rp_apply_profile", { name: p.name }), (r) => `${p.name} : ${r.join(", ")}`)}>Appliquer</Button>
              </div>
            </div>
          ))}
        </div>
      </Card>

      <Card className="col-span-12 xl:col-span-5" title="Mesures en direct" icon={<Activity size={16} />}>
        <KV rows={[
          ["Session Remote Play", rpRunning ? "ouverte" : "fermée"],
          ["Charge GPU", num(snap?.gpu.load, 0, "%")],
          ["Utilisation CPU", num(snap?.cpu.load, 0, "%")],
          ["Température GPU", num(snap?.gpu.temp, 0, "°C")],
          ["Latence réseau (passerelle)", num(snap?.latency_ms, 0, "ms")],
        ]} />
        <div className="mt-5 space-y-3 rounded-xl border border-line p-4">
          <div className="text-sm font-medium">Banc de test avant / après</div>
          <p className="text-xs text-muted">Appliquez un profil, jouez, puis lancez une mesure : charge GPU/CPU, charge du client, latence et pertes vers la PS5, FPS présentés (PresentMon, droits administrateur requis). Comparez ensuite les lignes.</p>
          <div className="grid grid-cols-2 gap-2">
            <select value={benchProfile} onChange={(e) => setBenchProfile(e.target.value)}>
              {profiles?.map((p) => <option key={p.name}>{p.name}</option>)}
              <option value="Sans profil">Sans profil (référence)</option>
            </select>
            <select value={seconds} onChange={(e) => setSeconds(Number(e.target.value))}>
              {[10, 20, 30, 60].map((s) => <option key={s} value={s}>{s} secondes</option>)}
            </select>
          </div>
          <Toggle checked={withFps} onChange={setWithFps} label="Mesurer les FPS avec PresentMon" />
          <Button kind="primary" icon={<Radio size={15} />} busy={busy === "bench"} onClick={() => run("bench", () => call<RpTest>("rp_run_test", { profile: benchProfile, seconds, withFps }), () => "Mesure enregistrée").then(reloadTests)}>Lancer la mesure</Button>
          {!cfg?.remote_play.ps5_ip && <p className="text-xs text-amber-300">Renseignez l'IP de la PS5 (onglet Console) pour mesurer la latence.</p>}
        </div>
      </Card>

      <Card className="col-span-12" title="Comparaison des mesures" icon={<Activity size={16} />}>
        {!tests?.length ? <Empty title="Aucune mesure enregistrée" /> : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="text-xs text-muted">
                <tr className="text-left">
                  <th className="py-2">Date</th><th>Profil</th><th className="text-right">GPU</th><th className="text-right">CPU</th><th className="text-right">GPU client</th><th className="text-right">CPU client</th><th className="text-right">Latence moy.</th><th className="text-right">Latence max</th><th className="text-right">Pertes</th><th className="text-right">FPS</th><th className="text-right">1 % bas</th><th>Notes</th>
                </tr>
              </thead>
              <tbody>
                {tests.map((t) => (
                  <tr key={t.id} className="border-t border-line/60">
                    <td className="py-2 text-muted">{dateTime(t.ts)}</td><td>{t.profile}</td>
                    <td className="text-right tabular-nums">{num(t.avg_gpu, 0, "%")}</td><td className="text-right tabular-nums">{num(t.avg_cpu, 0, "%")}</td>
                    <td className="text-right tabular-nums">{num(t.rp_gpu, 1, "%")}</td><td className="text-right tabular-nums">{num(t.rp_cpu, 1, "%")}</td>
                    <td className="text-right tabular-nums">{num(t.avg_latency, 1, "ms")}</td><td className="text-right tabular-nums">{num(t.max_latency, 0, "ms")}</td>
                    <td className="text-right tabular-nums">{t.lost_pings}</td><td className="text-right tabular-nums">{num(t.fps, 1)}</td><td className="text-right tabular-nums">{num(t.low_fps, 1)}</td>
                    <td className="max-w-[320px] truncate text-xs text-muted" title={t.note}>{t.note}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>
    </div>
  );
}

export default function PlayStation() {
  const [tab, setTab] = useState<Tab>("console");
  const amd = useGpuVendor() === "amd";
  return (
    <>
      <PageHeader title="PlayStation Center" subtitle={amd ? "PS5, PS Remote Play et Remote Play AMD Optimizer" : "PS5 et PS Remote Play"} icon={<Gamepad />} />
      <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "console", label: "Console" }, { id: "remote", label: "Remote Play" }, ...(amd ? [{ id: "optimizer" as Tab, label: "AMD Optimizer" }] : [])]} />
      {tab === "console" && <ConsoleTab />}
      {tab === "remote" && <RemoteTab />}
      {tab === "optimizer" && <OptimizerTab />}
    </>
  );
}
