# Architecture

## Choix technique : Tauri 2 (Rust) + React, au lieu de C# / WPF

Le cahier des charges préférait C#. Ce PC n'a que le **runtime** .NET 8, pas le **SDK** : impossible de compiler du C# sans installer d'abord plusieurs centaines de Mo d'outils. Rust, Node et la chaîne Tauri étaient déjà installés. J'ai donc choisi :

- **Backend Rust** : accès direct aux API Windows (`windows` crate : PDH, IP Helper, ShellExecute, EnumWindows, SystemParametersInfo, InitiateShutdown…), sans runtime à installer, exécutable de 10 Mo, environ 35 Mo de RAM.
- **Interface React 19 + TypeScript + Tailwind v4**, rendue par WebView2 (fourni avec Windows).
- **Installateur NSIS** (4 Mo), installation par utilisateur, sans droits administrateur.

## Structure

```
src-tauri/src/
  lib.rs          état partagé, boucle de monitoring, toutes les commandes exposées à l'UI
  util.rs         processus cachés, PowerShell, ShellExecute (runas), dossiers, admin
  logger.rs       journaux JSON lines (%APPDATA%\MyControlCenter\logs), purge
  config.rs       configuration JSON typée, valeurs par défaut, écriture atomique, fichier abîmé → .broken
  sensors/        sysinfo (CPU/RAM/disques/réseau), PDH (charge GPU/VRAM/GPU par processus),
                  LibreHardwareMonitor (HTTP 127.0.0.1:8085), ping ICMP
  openrgb.rs      client du protocole SDK OpenRGB (v0–v4)
  rgb.rs          effets (logiciels ~30 i/s ou modes matériels), profils, détection des logiciels concurrents
  cooling.rs      lecture des configurations FanControl, bascule via `FanControl.exe --config`
  games.rs        Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot, manuels ; lancement ; détection en cours
  amd.rs          Radeon (génération RDNA, technologies), Adrenalin, PresentMon
  wallpaper.rs    Wallpaper Engine (config.json, project.json, CLI -control)
  winmgr.rs       thème, fond, démarrage, alimentation, Mode Jeu, préférence GPU, écrans, audio, alimentation PC
  playstation.rs  découverte PS5 (UDP 9302), client Remote Play (fenêtre, priorité), manettes Sony
  remoteplay.rs   profils de l'Optimizer, banc de mesure
  automation.rs   règles déclencheur → actions, restauration
  stats.rs        SQLite : échantillons, sessions, lancements, tests Remote Play ; export CSV
src/
  App.tsx         barre latérale, 12 sections
  lib/api.ts      types et appels au backend
  lib/store.tsx   configuration, données en direct (événement "snapshot"), notifications
  components/ui   composants communs (cartes, jauges, interrupteurs, badges d'état…)
  pages/          une page par section
```

## Flux de données

- Une boucle de fond lit les capteurs (toutes les 1 s par défaut), garde 10 minutes en mémoire, enregistre un échantillon SQLite toutes les 10 s et envoie un événement `snapshot` à l'interface.
- Toutes les 3 s elle détecte les jeux et PS Remote Play en cours. Elle ouvre ou ferme les sessions de statistiques et déclenche les automatisations.
- LibreHardwareMonitor est sondé en 250 ms (TCP) avant chaque lecture. En cas d'échec, il est retenté toutes les 10 s, ce qui ne ralentit jamais la boucle.

## Statut affiché de chaque module

`Disponible`, `Partiel`, `Indisponible`, `Erreur`, `Expérimental`, `Désactivé`. Une valeur inconnue s'affiche « — », jamais une valeur inventée. Settings > Diagnostics liste chaque dépendance et ce qui lui manque.

## Tests

- `cargo test --lib` : 27 tests unitaires. Ils couvrent l'analyse LHM, les compteurs PDH, le protocole OpenRGB, les effets, les configurations FanControl, les bibliothèques de jeux, powercfg FR/EN, la découverte PS5, le choix des règles, les sessions SQLite et la configuration.
- `cargo test --test live -- --ignored` : tests en lecture seule sur le vrai PC (capteurs, OpenRGB, jeux, Windows).
- Vérification manuelle de l'application réelle : les 12 pages ont été parcourues avec capture d'écran. La découverte PS5 a été testée, ainsi qu'une automatisation en mode simulation.
