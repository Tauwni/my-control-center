import { useState } from "react";
import { Activity, Download, FlaskConical, Gamepad, Maximize2, MonitorPlay, Radar, Radio, Save, Sparkles, X, Zap } from "lucide-react";
import { Button, Card, Confirm, Empty, Field, KV, Notice, PageHeader, StatusBadge, Tabs, Toggle } from "../components/ui";
import { call, type Console, type PsStatus, type RpProfile, type RpTest } from "../lib/api";
import { dateTime, num } from "../lib/format";
import { useAction, useConfig, useGpuVendor, useLoad } from "../lib/store";
import { useRpRunning, useSnap } from "../lib/live";
import { t } from "../lib/i18n";

type Tab = "console" | "remote" | "optimizer";

function ConsoleTab() {
  const { cfg, update } = useConfig();
  const { run, busy } = useAction();
  const [found, setFound] = useState<Console[] | null>(null);
  const [ping, setPing] = useState<Record<string, number | null>>({});
  const scan = () =>
    run("scan", () => call<Console[]>("ps_discover"), (r) => t("{0} console(s) trouvée(s)", r.length)).then(async (r) => {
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
      <Card className="col-span-12 xl:col-span-7" title={t("Consoles sur le réseau local")} icon={<Radar size={16} />} actions={<Button kind="primary" busy={busy === "scan"} onClick={scan}>{t("Rechercher")}</Button>}>
        <Notice kind="experimental">{t("La console répond à une requête de découverte en lecture seule (UDP 9302), celle qu'envoie l'application Remote Play officielle. Elle renvoie seulement son nom, son état et sa version système : aucune connexion, aucun identifiant, aucun réveil à distance. Format non documenté publiquement par Sony.")}</Notice>
        <div className="mt-4 space-y-2">
          {found === null && <p className="text-sm text-muted">{t("Lancez une recherche.")}</p>}
          {found?.length === 0 && <Empty title={t("Aucune console n'a répondu")}>{t("Vérifiez que la PS5 est allumée ou en mode repos avec « Rester connecté à Internet » activé, et sur le même réseau.")}</Empty>}
          {found?.map((c) => (
            <div key={c.ip} className="flex items-center justify-between rounded-xl bg-panel2/50 p-4">
              <div>
                <div className="font-display text-lg font-semibold">{c.host_name || c.host_type}</div>
                <div className="text-xs text-muted selectable">{t("{0} · {1} · ID {2} · logiciel système {3}", c.host_type, c.ip, c.host_id, fw(c.system_version))}</div>
                {c.running_app && <div className="text-xs">{t("En cours : {0}", c.running_app)}</div>}
              </div>
              <div className="flex flex-col items-end gap-2">
                <StatusBadge status={c.state === "on" ? "ok" : c.state === "standby" ? "partial" : "missing"}>{c.state === "on" ? t("Allumée") : c.state === "standby" ? t("Mode repos") : `Code ${c.status_code}`}</StatusBadge>
                <span className="text-xs text-muted">{t("Ping : {0}", ping[c.ip] === undefined ? "…" : num(ping[c.ip], 0, "ms"))}</span>
                {cfg?.remote_play.ps5_ip !== c.ip && <Button small icon={<Save size={13} />} onClick={() => update((d) => { d.remote_play.ps5_ip = c.ip; })}>{t("Mémoriser")}</Button>}
              </div>
            </div>
          ))}
        </div>
      </Card>
      <Card className="col-span-12 xl:col-span-5" title={t("Ce qui est possible depuis le PC")} icon={<Gamepad size={16} />}>
        <ul className="space-y-2 text-sm">
          <li className="flex items-start gap-2"><StatusBadge status="ok">{t("Oui")}</StatusBadge>{" "}{t("État allumée / mode repos, nom, version système")}</li>
          <li className="flex items-start gap-2"><StatusBadge status="ok">{t("Oui")}</StatusBadge>{" "}{t("Jouer via le client officiel PS Remote Play")}</li>
          <li className="flex items-start gap-2"><StatusBadge status="ok">{t("Oui")}</StatusBadge>{" "}{t("Détection de la manette DualSense (USB / Bluetooth)")}</li>
          <li className="flex items-start gap-2"><StatusBadge status="missing">{t("Non")}</StatusBadge>{" "}{t("Réveil, lancement de jeux, contrôle de la console : demande une connexion au compte PSN et le protocole privé de Sony")}</li>
        </ul>
        <div className="mt-4"><Field label={t("IP de la PS5 (latence, banc de test)")}><input type="text" value={cfg?.remote_play.ps5_ip ?? ""} onChange={(e) => update((d) => { d.remote_play.ps5_ip = e.target.value.trim(); })} placeholder="192.168.1.x" /></Field></div>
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
          <Notice kind="warn" title={t("Remote Play s'est fermé tout seul {0} fois cette semaine", cr.count)}>
            <p>{t("Windows a enregistré un plantage de RemotePlay.exe 20 à 30 s après le lancement. C'est un bug connu des versions 9 de PS Remote Play sur PC, signalé par de nombreux joueurs depuis mars 2026 : la protection intégrée au logiciel de Sony ferme elle-même l'application. Votre PC, votre carte graphique et MY CONTROL CENTER ne sont pas en cause, et Sony n'a pas encore publié de correctif.")}</p>
            <p className="mt-1">{t("En attendant : jouez depuis l'application PS Remote Play officielle sur téléphone ou tablette, et gardez l'application PC à jour : le correctif viendra par une mise à jour de Sony.")}</p>
          </Notice>
        </div>
      )}
      <Card className="col-span-12 xl:col-span-7" title={t("PS Remote Play")} icon={<MonitorPlay size={16} />}>
        {!rp ? <p className="text-sm text-muted">{t("Détection…")}</p> : !rp.installed ? (
          <div className="space-y-3">
            <Notice kind="warn" title={t("Client officiel PS Remote Play non installé")}>{t("MY CONTROL CENTER pilote le client officiel de Sony, il ne réimplémente pas son protocole. Installez-le depuis le site de PlayStation, puis revenez ici.")}</Notice>
            <Button kind="primary" icon={<Download size={15} />} onClick={() => call("open_target", { target: rp.download_url })}>{t("Page de téléchargement officielle")}</Button>
          </div>
        ) : (
          <>
            <div className="mb-4 flex flex-wrap items-center gap-2">
              <StatusBadge status="ok">{t("Installé")}</StatusBadge>
              <StatusBadge status={rp.running ? "ok" : "off"}>{rp.running ? t("Session ouverte (PID {0})", rp.pid) : t("Fermé")}</StatusBadge>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button kind="primary" icon={<MonitorPlay size={15} />} busy={busy === "launch"} onClick={() => run("launch", () => call<string>("rp_launch")).then(reload)}>{rp.running ? t("Afficher") : t("Lancer Remote Play")}</Button>
              <Button icon={<Maximize2 size={15} />} disabled={!rp.running} onClick={() => run("max", () => call<string>("rp_window", { action: "maximize" }), () => undefined)}>{t("Agrandir / restaurer")}</Button>
              <Confirm text={t("Fermer PS Remote Play ? La session de jeu à distance sera coupée.")} onConfirm={() => run("close", () => call<string>("rp_window", { action: "close" }), () => t("Session fermée")).then(reload)}>
                {(o) => <Button kind="danger" icon={<X size={15} />} disabled={!rp.running} onClick={o}>{t("Fermer la session")}</Button>}
              </Confirm>
              <Button icon={<Sparkles size={15} />} onClick={() => run("rgb", () => call<string[]>("rgb_apply_profile", { name: "PlayStation Remote Play" }), () => t("Profil RGB PlayStation appliqué"))}>{t("Ambiance RGB PlayStation")}</Button>
            </div>
            {rp.running && (
              <div className="mt-5">
                <KV rows={[
                  [t("Fenêtre"), rp.window ? `${rp.window.title || "PS Remote Play"}` : "—"],
                  [t("Taille d'affichage"), rp.window ? `${rp.window.width} × ${rp.window.height}${rp.window.maximized ? ` ${t("(agrandie)")}` : ""}` : "—"],
                  [t("GPU utilisé par le client"), num(rp.gpu, 1, "%")],
                  [t("CPU utilisé par le client"), num(rp.cpu, 1, "%")],
                  [t("Mémoire"), num(rp.mem_mb, 0, t("Mo"))],
                ]} />
                <p className="mt-3 text-xs text-muted">{t("La définition et la fréquence d'images du flux reçu ne sont pas exposées par le client Sony : seule la taille de la fenêtre d'affichage est mesurable. La qualité de connexion est visible dans l'application Remote Play elle-même.")}</p>
              </div>
            )}
            <div className="mt-4 text-xs text-muted">{t("Le flux vidéo reste dans la fenêtre du client officiel : l'intégrer dans MY CONTROL CENTER demanderait de capturer et réafficher sa fenêtre, ce qui ajoute de la latence. Le client s'ouvre donc dans sa propre fenêtre, pilotée d'ici.")}</div>
          </>
        )}
      </Card>
      <Card className="col-span-12 xl:col-span-5" title={t("Manettes")} icon={<Gamepad size={16} />}>
        {st?.controllers.length ? st.controllers.map((c, i) => (
          <div key={i} className="mb-2 flex items-center justify-between rounded-xl bg-panel2/50 p-3">
            <div><div className="font-medium">{c.model}</div><div className="text-xs text-muted">{c.name}</div></div>
            <StatusBadge status={c.status === "OK" ? "ok" : "partial"}>{c.connection}</StatusBadge>
          </div>
        )) : <Empty title={t("Aucune manette PlayStation détectée")}>{t("Branchez la DualSense en USB ou associez-la en Bluetooth.")}</Empty>}
        <div className="mt-4 text-xs text-muted">{t("Profil Remote Play actif :")}{" "}<span className="text-fg">{cfg?.remote_play.active_profile}</span></div>
      </Card>
    </div>
  );
}

function OptimizerTab() {
  const { run, busy } = useAction();
  const { cfg } = useConfig();
  const rpRunning = useRpRunning();
  const snap = useSnap((s) => ({ gpu: { load: Math.round(s.gpu.load ?? NaN), temp: s.gpu.temp }, cpu: { load: Math.round(s.cpu.load ?? NaN) }, latency_ms: s.latency_ms }));
  const [profiles] = useLoad(() => call<RpProfile[]>("rp_profiles"), []);
  const [tests, , , reloadTests] = useLoad(() => call<RpTest[]>("rp_tests"), []);
  const [benchProfile, setBenchProfile] = useState("Balanced");
  const [seconds, setSeconds] = useState(20);
  const [withFps, setWithFps] = useState(true);

  return (
    <div className="grid grid-cols-12 gap-[var(--gap)]">
      <Card className="col-span-12" title={t("Étude : FSR, upscaling et génération d'images sur le flux Remote Play")} icon={<FlaskConical size={16} />}>
        <div className="grid grid-cols-1 gap-3 text-sm md:grid-cols-2 xl:grid-cols-4">
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">{t("1. FSR dans le jeu PS5")}</div><p className="text-muted">{t("Calculé par la PS5 avant l'encodage vidéo. Le PC reçoit déjà l'image finale : il n'a aucune prise dessus.")}</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">{t("2. Traitement vidéo côté PC")}</div><p className="text-muted">{t("Le client Sony décode le flux (720p à 4K selon les réglages) et le met lui-même à l'échelle de sa fenêtre. Aucun réglage exposé.")}</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">{t("3. Upscaling spatial côté PC")}</div><p className="text-muted">{t("RSR (FSR 1 du pilote) ne s'applique qu'aux jeux en plein écran rendus sous la définition native, pas à une application fenêtrée comme Remote Play. Une alternative réalisable : capturer la fenêtre et la réafficher via un shader FSR 1 (open source) sous Direct3D 11. Non livrée dans cette version, car elle ajoute de la latence et reste à valider.")}</p></div>
          <div className="rounded-xl bg-panel2/50 p-3"><div className="mb-1 font-semibold">{t("4. Génération d'images (AFMF)")}</div><p className="text-muted">{t("AFMF agit au niveau du pilote sur les applications DirectX 11/12 en plein écran. Compatibilité du client Remote Play non garantie par AMD : à vérifier avec le banc de test (FPS présentés). Elle ajoute au moins une image de latence et ne crée jamais d'images « natives » PS5.")}</p></div>
        </div>
        <p className="mt-3 text-xs text-muted">{t("Aucun traitement côté PC n'augmente le framerate calculé par la PS5. La priorité reste la latence et la qualité d'image. Détails : docs/REMOTE_PLAY_AMD.md.")}</p>
      </Card>

      <Card className="col-span-12 xl:col-span-7" title={t("Profils Remote Play")} icon={<Zap size={16} />}>
        <div className="space-y-2">
          {profiles?.map((p) => (
            <div key={p.name} className={`rounded-xl border p-3 ${cfg?.remote_play.active_profile === p.name ? "border-primary/50 bg-primary/10" : "border-line bg-panel2/50"}`}>
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2 font-medium">{p.name} {p.experimental && <StatusBadge status="experimental" />}{cfg?.remote_play.active_profile === p.name && <span className="text-xs text-primary">{t("actif")}</span>}</div>
                  <div className="text-xs text-muted">{p.description}</div>
                  <div className="mt-1 text-[11px] text-muted">{t("Appliqué automatiquement : {0}", [p.power_plan && t("mode d'alimentation"), p.game_mode !== null && t("Mode Jeu"), p.gpu_high_perf && t("GPU hautes performances pour RemotePlay.exe"), t("priorité ") + (p.high_priority ? t("haute") : t("normale")), p.maximize && t("fenêtre agrandie")].filter(Boolean).join(" · "))}</div>
                  <ul className="mt-1 list-inside list-disc text-[11px] text-muted/90">{p.manual.map((m, i) => <li key={i}>{t("À faire à la main : {0}", m)}</li>)}</ul>
                </div>
                <Button small kind="primary" busy={busy === p.name} onClick={() => run(p.name, () => call<string[]>("rp_apply_profile", { name: p.name }), (r) => `${p.name} : ${r.join(", ")}`)}>{t("Appliquer")}</Button>
              </div>
            </div>
          ))}
        </div>
      </Card>

      <Card className="col-span-12 xl:col-span-5" title={t("Mesures en direct")} icon={<Activity size={16} />}>
        <KV rows={[
          [t("Session Remote Play"), rpRunning ? t("ouverte") : t("fermée")],
          [t("Charge GPU"), num(snap?.gpu.load, 0, "%")],
          [t("Utilisation CPU"), num(snap?.cpu.load, 0, "%")],
          [t("Température GPU"), num(snap?.gpu.temp, 0, "°C")],
          [t("Latence réseau (passerelle)"), num(snap?.latency_ms, 0, "ms")],
        ]} />
        <div className="mt-5 space-y-3 rounded-xl border border-line p-4">
          <div className="text-sm font-medium">{t("Banc de test avant / après")}</div>
          <p className="text-xs text-muted">{t("Appliquez un profil, jouez, puis lancez une mesure : charge GPU/CPU, charge du client, latence et pertes vers la PS5, FPS présentés (PresentMon, droits administrateur requis). Comparez ensuite les lignes.")}</p>
          <div className="grid grid-cols-2 gap-2">
            <select value={benchProfile} onChange={(e) => setBenchProfile(e.target.value)}>
              {profiles?.map((p) => <option key={p.name}>{p.name}</option>)}
              <option value="Sans profil">{t("Sans profil (référence)")}</option>
            </select>
            <select value={seconds} onChange={(e) => setSeconds(Number(e.target.value))}>
              {[10, 20, 30, 60].map((s) => <option key={s} value={s}>{t("{0} secondes", s)}</option>)}
            </select>
          </div>
          <Toggle checked={withFps} onChange={setWithFps} label={t("Mesurer les FPS avec PresentMon")} />
          <Button kind="primary" icon={<Radio size={15} />} busy={busy === "bench"} onClick={() => run("bench", () => call<RpTest>("rp_run_test", { profile: benchProfile, seconds, withFps }), () => t("Mesure enregistrée")).then(reloadTests)}>{t("Lancer la mesure")}</Button>
          {!cfg?.remote_play.ps5_ip && <p className="text-xs text-amber-300">{t("Renseignez l'IP de la PS5 (onglet Console) pour mesurer la latence.")}</p>}
        </div>
      </Card>

      <Card className="col-span-12" title={t("Comparaison des mesures")} icon={<Activity size={16} />}>
        {!tests?.length ? <Empty title={t("Aucune mesure enregistrée")} /> : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="text-xs text-muted">
                <tr className="text-left">
                  <th className="py-2">{t("Date")}</th><th>{t("Profil")}</th><th className="text-right">{t("GPU")}</th><th className="text-right">{t("CPU")}</th><th className="text-right">{t("GPU client")}</th><th className="text-right">{t("CPU client")}</th><th className="text-right">{t("Latence moy.")}</th><th className="text-right">{t("Latence max")}</th><th className="text-right">{t("Pertes")}</th><th className="text-right">{t("FPS")}</th><th className="text-right">{t("1 % bas")}</th><th>{t("Notes")}</th>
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
      <PageHeader title={t("PlayStation")} subtitle={amd ? t("PS5, PS Remote Play et Remote Play AMD Optimizer") : t("PS5 et PS Remote Play")} icon={<Gamepad />} />
      <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "console", label: t("Console") }, { id: "remote", label: "Remote Play" }, ...(amd ? [{ id: "optimizer" as Tab, label: "AMD Optimizer" }] : [])]} />
      {tab === "console" && <ConsoleTab />}
      {tab === "remote" && <RemoteTab />}
      {tab === "optimizer" && <OptimizerTab />}
    </>
  );
}
