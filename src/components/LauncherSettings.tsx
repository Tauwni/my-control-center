// Settings of the launcher: Discord presence and what happens to Steam around a game.
import { ExternalLink } from "lucide-react";
import { call } from "../lib/api";
import { useConfig, useLoad } from "../lib/store";
import { Button, Card, Field, Notice, StatusBadge, Toggle, type Avail } from "./ui";

const STATUS: Record<string, [Avail, string]> = {
  off: ["partial", "Inactif"], bad_id: ["error", "L'identifiant doit faire 17 à 20 chiffres"], refused: ["error", "Discord ne connaît pas cet identifiant"],
  closed: ["partial", "Discord n'est pas ouvert : la connexion se fera toute seule"], connected: ["ok", "Connecté à Discord"],
};

export function LauncherSettings() {
  const { cfg, update } = useConfig();
  const [st] = useLoad(() => call<string>("discord_status"), [], 3000);
  if (!cfg) return null;
  const s = STATUS[st ?? "off"] ?? STATUS.off;
  return (
    <>
      <Card title="Discord">
        <div className="space-y-4">
          <Toggle checked={cfg.discord.enabled} onChange={(v) => update((d) => { d.discord.enabled = v; })} label="Afficher « Sur le launcher » sur mon profil quand je ne joue pas" />
          <p className="text-xs text-muted">Dès qu'un jeu démarre, l'affichage est effacé pour que Discord montre le jeu. Il revient quand le jeu se ferme.</p>
          <div className="max-w-md">
            <Field label="Identifiant de l'application Discord" hint="Il est public. Ne copiez jamais ici un jeton (token) ni un secret.">
              <input type="text" inputMode="numeric" placeholder="ex. 123456789012345678" defaultValue={cfg.discord.app_id} onBlur={(e) => { const v = e.target.value.trim(); update((d) => { d.discord.app_id = v; }); }} />
            </Field>
          </div>
          {cfg.discord.enabled && (cfg.discord.app_id ? <StatusBadge status={s[0]}>{s[1]}</StatusBadge> : (
            <Notice title="Créer l'identifiant (2 minutes, gratuit)">
              <ol className="list-decimal space-y-1 pl-5">
                <li>Ouvrez le portail développeur de Discord et connectez-vous.</li>
                <li>Cliquez sur « New Application » et donnez le nom à afficher, par exemple MY CONTROL CENTER.</li>
                <li>Sur la page « General Information », copiez « Application ID » et collez-le ci-dessus.</li>
                <li>Pour avoir le logo sur votre profil, ajoutez-le dans « App Icon » sur la même page.</li>
              </ol>
              <div className="mt-3"><Button small icon={<ExternalLink size={13} />} onClick={() => call("open_target", { target: "https://discord.com/developers/applications" })}>Ouvrir le portail Discord</Button></div>
            </Notice>
          ))}
        </div>
      </Card>
      <Card title="Steam">
        <div className="space-y-4">
          <Toggle checked={cfg.steam.hide_window} onChange={(v) => update((d) => { d.steam.hide_window = v; })} label="Fermer la fenêtre de Steam quand un jeu Steam a démarré" />
          <p className="text-xs text-muted">Steam reste ouvert en arrière-plan : beaucoup de jeux en ont besoin.</p>
          <Toggle checked={cfg.steam.quit_after} onChange={(v) => update((d) => { d.steam.quit_after = v; })} label="Quitter Steam après la partie" />
          <p className="text-xs text-muted">Seulement si c'est cette application qui l'avait ouvert, si aucun autre jeu Steam ne tourne et si sa fenêtre est fermée. Un jeu en téléchargement est attendu. Les téléchargements du Workshop et la fin de la synchronisation cloud ne sont pas détectables : augmentez le délai si vos sauvegardes sont lourdes.</p>
          {cfg.steam.quit_after && (
            <div className="max-w-xs">
              <Field label="Délai pour la synchronisation cloud">
                <select value={cfg.steam.quit_delay_s} onChange={(e) => update((d) => { d.steam.quit_delay_s = Number(e.target.value); })}>
                  <option value={60}>1 minute</option><option value={180}>3 minutes</option><option value={600}>10 minutes</option>
                </select>
              </Field>
            </div>
          )}
        </div>
      </Card>
    </>
  );
}
