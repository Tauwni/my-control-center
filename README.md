# MY CONTROL CENTER

Launcher de jeux et centre de contrôle Windows pour PC gaming : le dernier jeu se relance en un clic, avec les réglages graphiques adaptés ; l'application se fait oublier pendant la partie, puis montre ce que vous avez joué, consommé et combien cela a coûté. Santé du PC, ventilation, RGB, analyse des crashs et du disque, fonds animés, réglages Windows et PS Remote Play sont dans la même interface.

L'application s'adapte au PC sur lequel elle tourne : carte graphique **AMD Radeon** ou **NVIDIA GeForce**, n'importe quels appareils RGB pris en charge par OpenRGB, n'importe quels launchers de jeux installés. Interface en **français, anglais, allemand et espagnol** (langue de Windows par défaut, choix dans Paramètres > Général).

## Installation

1. Téléchargez **[MyControlCenter-Setup.exe](https://github.com/Tauwni/my-control-center/releases/latest/download/MyControlCenter-Setup.exe)** et lancez-le (installation dans votre profil, sans droits administrateur).
2. Au premier lancement, l'application détecte les programmes compagnons et propose d'installer ceux qui manquent, en un clic (paquets officiels via winget) :
   - **LibreHardwareMonitor** : températures, ventilateurs, consommation ;
   - **OpenRGB** : éclairage RGB de toutes les marques ;
   - **FanControl** : courbes de ventilateurs ;
   - **PS Remote Play** : jouer à la PS5 sur le PC.
3. Les mises à jour arrivent toutes seules : un bandeau s'affiche quand une nouvelle version est publiée ici, un clic l'installe. Chaque mise à jour est signée et vérifiée avant installation.

Les données (configuration, statistiques, jaquettes, journaux) sont dans `%APPDATA%\MyControlCenter`. Désinstallation : Paramètres Windows > Applications > MY CONTROL CENTER.

## Ce qui s'adapte à votre PC

| | AMD Radeon | NVIDIA GeForce | Autre (Intel, etc.) |
|---|---|---|---|
| Températures, fréquences, watts du GPU sans administrateur | oui (pilote AMD, ADLX) | oui (pilote NVIDIA, NVML) | via LibreHardwareMonitor |
| Page dédiée | AMD Center : Anti-Lag, AFMF, Boost, RSR, RIS, Chill, limiteur de FPS, VSync… réglables en direct | NVIDIA Center : capteurs en direct, accès à NVIDIA App | — |
| Réglages graphiques par jeu (appliqués au lancement, restaurés à la fermeture) | oui | via NVIDIA App | — |
| FPS moyen et 1 % low par jeu | oui (mesurés par le pilote) | — | — |
| Analyse des crashs de jeu avec conseils | oui, avec réglages AMD en un clic | oui, conseils NVIDIA | oui, conseils génériques |

Les jeux sont détectés automatiquement dans Steam, Epic, Xbox / Game Pass, Ubisoft, EA, Battle.net, Riot et Playnite, avec leurs jaquettes.

## Les sections

**Jeux**
- **Accueil** : dernier jeu lancé et bouton Jouer, vue d'ensemble du PC en temps réel ; un clic sur un disque ouvre son analyse.
- **Mes jeux** : bibliothèque, page par jeu (temps de jeu, sessions, FPS, énergie et coût, profil conseillé, réglages graphiques, comparaison avant / après, crashs et optimisations).
- **PlayStation** : découverte de la PS5, client PS Remote Play, diagnostic des fermetures inattendues, optimiseur Remote Play (cartes AMD).

**PC**
- **Matériel** : « Santé du PC » expliquée simplement, tous les capteurs en mode expert, LibreHardwareMonitor en continu en arrière-plan (une seule autorisation administrateur).
- **Analyse du disque** : plus gros dossiers et fichiers, doublons vérifiés octet par octet, caches à vider, mise à la corbeille. Les dossiers système sont verrouillés.
- **Ventilation** : profils (configurations FanControl).
- **Carte AMD / Carte NVIDIA** : selon la carte graphique.
- **Windows** : thème, alimentation, Mode Jeu, démarrage, écrans, audio, arrêt du PC (avec confirmation).
- **Consommation** : électricité de la tour et coût, par jour, mois et jeu ; bilan du mois, alimentation conseillée, températures dans la durée.
- **Statistiques** : historique, sessions de jeu, export CSV.

**Ambiance**
- **Éclairage RGB** : profils en un clic, création en 3 étapes, retour à l'éclairage d'origine, arrêt / relance des autres logiciels RGB au choix.
- **Fonds d'écran** : Wallpaper Engine (lecture / pause, profils).

**Réglages**
- **Automatisations** : « au lancement de tel jeu → profil RGB, ventilation, alimentation, fond… », avec restauration à la fermeture.
- **Paramètres** : langue, thèmes, Discord et Steam, chemins, alertes, mises à jour, programmes compagnons, sauvegarde, journaux, diagnostics.

## Launcher

- **Réglages AMD par jeu** : proposés d'après le type de jeu, l'écran et les FPS mesurés ; appliqués au lancement si vous le choisissez, relus dans le pilote, puis vos réglages habituels sont rétablis, même après un arrêt brutal. Un réglage choisi à la main n'est jamais remplacé.
- **Discord** : « Sur le launcher » sur votre profil quand vous ne jouez pas, dans la langue de l'application ; effacé pendant un jeu. Désactivable.
- **Steam** : sa fenêtre peut se fermer au lancement d'un jeu et Steam peut se quitter après la partie (option désactivée au départ).
- **Consommation** : le processeur et la carte graphique sont mesurés, le reste du PC est une estimation réglable, affichée comme telle. L'écran n'est pas compté.

## Sécurité

- **Mode simulation** (Settings > Général) : les actions qui modifient le système sont seulement journalisées.
- Les actions sensibles (arrêt, suppression, nettoyage, réglages du pilote) demandent une confirmation. Les fichiers supprimés depuis l'analyse du disque vont à la corbeille.
- Aucune écriture dans des registres matériels non documentés : ventilation uniquement via FanControl, RGB uniquement via OpenRGB, carte graphique uniquement via les bibliothèques officielles d'AMD (ADLX) et de NVIDIA (NVML, en lecture seule).
- Discord : seule l'application Discord ouverte sur ce PC reçoit le texte affiché. Aucun compte ni jeton demandé.
- Aucun mot de passe demandé ni stocké. Aucune télémétrie.
- Rien ne contourne les protections Sony ni les permissions Windows.

## Limites connues

- Sur NVIDIA, les réglages du pilote (DLSS, Reflex, limiteur) se font dans NVIDIA App ; la mesure des FPS par jeu n'est disponible que sur carte AMD.
- L'énergie dépend de LibreHardwareMonitor : sans la puissance du processeur, la période est signalée et non comptée.
- Les journaux restent en français dans toutes les langues.
- PS5 : découverte et état seulement (le réveil à distance demande le protocole privé de Sony, volontairement non implémenté).
- Le périphérique audio par défaut ne peut pas être changé par une API publique de Windows : le bouton ouvre les paramètres Son.

## Développement

```powershell
npm install
npm run tauri dev                                    # mode développement
npx tsc --noEmit                                     # TypeScript strict
npx vitest run                                       # tests de l'interface et des traductions
cd src-tauri; cargo test --lib                       # tests unitaires
cd src-tauri; cargo test --test live -- --ignored    # tests sur le vrai PC (lecture seule)
.\scripts\release.ps1 -Version X.Y.Z -Notes "..."    # build signé + publication GitHub
```

Voir `docs/ARCHITECTURE.md` pour la structure et les choix techniques.
