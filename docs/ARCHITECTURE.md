# Architecture

## Choix technique : Tauri 2 (Rust) + React, au lieu de C# / WPF

Le cahier des charges préférait C#. Ce PC n'a que le **runtime** .NET 8, pas le **SDK** : impossible de compiler du C# sans installer d'abord plusieurs centaines de Mo d'outils. Rust, Node et la chaîne Tauri étaient déjà installés. J'ai donc choisi :

- **Backend Rust** : accès direct aux API Windows (`windows` crate : PDH, IP Helper, ShellExecute, EnumWindows, SystemParametersInfo, InitiateShutdown…), sans runtime à installer, exécutable de 19 Mo, environ 20 Mo de RAM (sans WebView2).
- **Interface React 19 + TypeScript + Tailwind v4**, rendue par WebView2 (fourni avec Windows).
- **Installateur NSIS** (4 Mo), installation par utilisateur, sans droits administrateur.

## Structure

```
src-tauri/src/
  lib.rs          état partagé, boucle de monitoring, toutes les commandes exposées à l'UI
  util.rs         processus cachés, PowerShell, ShellExecute (runas), dossiers, admin
  logger.rs       journaux JSON lines (%APPDATA%\MyControlCenter\logs), purge
  lang.rs         langue de Windows ou choisie ; textes affichés par Discord, Windows et l'overlay
  instance.rs     une seule copie ouverte ; un second lancement montre la première
  config.rs       configuration JSON typée, valeurs par défaut, écriture atomique, fichier abîmé → .broken
  sensors/        sysinfo (CPU/RAM/disques/réseau), PDH (charge GPU/VRAM/GPU par processus),
                  LibreHardwareMonitor (HTTP 127.0.0.1:8085), ping ICMP
  openrgb.rs      client du protocole SDK OpenRGB (v0–v4)
  rgb.rs          effets (logiciels ~30 i/s ou modes matériels), profils, détection des logiciels concurrents
  cooling.rs      lecture des configurations FanControl, bascule via `FanControl.exe --config`
  games.rs        Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot, manuels ; lancement ; détection en cours
  gfx.rs          réglages du pilote autour d'un jeu (interface `Driver`, indépendante de la marque) :
                  sauvegarde sur disque, application, relecture, restauration
  profiles.rs     profil conseillé : type de jeu, écran, FPS mesurés
  adlx.rs         pilote AMD (ADLX) ; nvml.rs : NVIDIA, lecture seule
  energy.rs       énergie et coût des échantillons, périodes, bilans
  discord.rs      Rich Presence par le canal local de Discord
  steam.rs        fenêtre de Steam, téléchargements, fermeture après la partie
  overlay.rs      overlays natifs (statistiques, clavier, souris)
  crash.rs        lecture des crashs dans les journaux Windows et conseils
  storage.rs      analyse du disque
  amd.rs          Radeon (génération RDNA, technologies), Adrenalin, PresentMon
  wallpaper.rs    Wallpaper Engine (config.json, project.json, CLI -control)
  winmgr.rs       thème, fond, démarrage, alimentation, Mode Jeu, préférence GPU, écrans, audio, alimentation PC
  playstation.rs  découverte PS5 (UDP 9302), client Remote Play (fenêtre, priorité), manettes Sony
  remoteplay.rs   profils de l'Optimizer, banc de mesure
  automation.rs   règles déclencheur → actions, restauration
  stats.rs        SQLite : échantillons, sessions, lancements, tests Remote Play ; export CSV
src/
  App.tsx         barre latérale ; les pages sont chargées à la demande, sauf Accueil et Mes jeux
  i18n/*.json     traductions (clé = texte français), chargées selon la langue
  lib/api.ts      types et appels au backend
  lib/i18n.ts     `t()` pour l'interface, `tr()` pour les textes venus de Rust
  lib/live.ts     données en direct : chaque composant ne suit que ses valeurs
  lib/store.tsx   configuration, notifications
  components/ui   composants communs (cartes, jauges, interrupteurs, badges d'état…)
  pages/          une page par section
```

## Flux de données

- Une boucle de fond lit les capteurs (toutes les 1 s par défaut), garde 10 minutes en mémoire, enregistre un échantillon SQLite toutes les 10 s et envoie un événement `snapshot` à l'interface.
- **Mises à jour** (`components/Updates.tsx`, `lib/update.ts`) : recherche à l'ouverture puis toutes les 6 h, téléchargement, 15 s de délai, installation. La commande Rust `update_allowed` dit non pendant un jeu, un lancement, Remote Play, tant que des réglages du pilote sont à rétablir, en mode simulation ou si l'option `general.auto_update` est coupée. La dernière version tentée est mémorisée : un échec n'est jamais relancé tout seul. `release.ps1` retire les chemins du PC de l'exe et refuse de publier si le nom d'utilisateur Windows y reste.
- **En jeu** : relevés toutes les 3 s (1 s si l'overlay est actif), interface mise à jour toutes les 5 s. **Fenêtre réduite** : la vue web est masquée, aucun événement ni dessin. Alertes, FPS et statistiques continuent.
- Toutes les 3 s elle détecte les jeux et PS Remote Play en cours. Elle ouvre ou ferme les sessions de statistiques et déclenche les automatisations.
- LibreHardwareMonitor est sondé en 250 ms (TCP) avant chaque lecture. En cas d'échec, il est retenté toutes les 10 s, ce qui ne ralentit jamais la boucle.

## Statut affiché de chaque module

`Disponible`, `Partiel`, `Indisponible`, `Erreur`, `Expérimental`, `Désactivé`. Une valeur inconnue s'affiche « — », jamais une valeur inventée. Settings > Diagnostics liste chaque dépendance et ce qui lui manque.

## Réglages du pilote autour d'un jeu

1. Avant tout changement, l'état du pilote est écrit dans `amd_restore.json`. Si l'écriture échoue, rien n'est changé.
2. Les réglages du jeu sont appliqués, puis relus ; l'interface affiche ce que le pilote a vraiment accepté.
3. À la fermeture, au prochain démarrage après un arrêt brutal, ou si le jeu ne démarre pas, l'état d'origine revient. Un réglage que vous avez modifié entre-temps est conservé.

Une prise en charge de NVIDIA (NVAPI) n'aurait qu'à fournir un autre `Driver`.

## Langues

Le texte français est la clé : une traduction absente reste lisible. La langue est demandée à Rust avant le chargement de l'interface (`main.tsx`) et un changement recharge la fenêtre. Rust écrit en français ; `tr()` reconnaît ses phrases à leur forme au moment de l'affichage. Les réponses qui contiennent des données (configuration, jeux, fichiers) ne sont jamais traduites. `i18n.test.ts` vérifie que chaque texte est traduit avec les mêmes valeurs.

## Discord

`discord::APP_ID` est l'identifiant public de l'application Discord, commun à toutes les copies. Le texte (`details_url`) et un bouton ouvrent la page GitHub. Vide, la page Paramètres propose à l'utilisateur d'entrer le sien. Le pipe peut être remplacé par `MCC_DISCORD_PIPE` pour les tests.

## Tests

- `npx vitest run` : 18 tests de l'interface (accueil, courbes, coûts, couleurs, traductions).
- `cargo test --lib` : 74 tests unitaires. Ils couvrent la sauvegarde et la restauration du pilote, les profils, l'énergie, Discord, Steam, l'analyse LHM, les compteurs PDH, le protocole OpenRGB, les effets, les configurations FanControl, les bibliothèques de jeux, powercfg FR/EN, la découverte PS5, le choix des règles, les sessions SQLite et la configuration.
- `cargo test --test live -- --ignored` : tests en lecture seule sur le vrai PC (capteurs, OpenRGB, jeux, Windows).
- Vérification manuelle de l'application réelle : les 12 pages ont été parcourues avec capture d'écran. La découverte PS5 a été testée, ainsi qu'une automatisation en mode simulation.
