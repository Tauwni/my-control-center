# MY CONTROL CENTER

Centre de contrôle Windows pour PC gaming : monitoring matériel, ventilation, RGB, jeux, AMD Radeon, fonds animés, réglages Windows, PlayStation / PS Remote Play, automatisations et statistiques, dans une seule interface sombre.

Conçu et testé sur : Windows 10 Pro 22H2, Ryzen 5 5600X, Radeon RX 9060 XT (RDNA 4), 32 Go DDR4, deux écrans (1080p 144 Hz + 1440p 180 Hz).

## Installation

1. Lancez `MY CONTROL CENTER_0.1.0_x64-setup.exe` (dans `src-tauri\target\release\bundle\nsis\`).
   L'installation se fait dans votre profil utilisateur, sans droits administrateur.
2. L'application utilise WebView2 (déjà présent sur Windows 10/11 à jour).
3. Les données (configuration, statistiques, journaux) sont dans `%APPDATA%\MyControlCenter`.

Désinstallation : Paramètres Windows > Applications > MY CONTROL CENTER. Supprimez `%APPDATA%\MyControlCenter` si vous voulez aussi effacer l'historique.

## Logiciels utilisés (optionnels)

MY CONTROL CENTER ne réinvente pas les pilotes : il s'appuie sur des outils reconnus et dit clairement quand l'un d'eux manque.

| Outil | Rôle | État sur ce PC |
|---|---|---|
| **LibreHardwareMonitor** | Températures, consommation, ventilateurs, fréquences | Installé (`D:\gta6\librehardware`) — à lancer **en administrateur** |
| **OpenRGB** | Pilotage RGB (SDK réseau, port 6742) | Installé et serveur SDK actif — 9 appareils |
| **FanControl** | Courbes de ventilation | Installé (v268) — **aucun ventilateur calibré pour l'instant** |
| **Wallpaper Engine** | Fonds animés | Installé — 29 fonds |
| **AMD Software: Adrenalin** | Réglages Radeon, PresentMon | Installé (26.20.31.05) |
| **PS Remote Play** | Jeu à distance PS5 | **Non installé** |

Sans LibreHardwareMonitor, la charge CPU/GPU, la RAM, la VRAM, les disques et le réseau restent mesurés via Windows. Seuls les températures, les watts et les ventilateurs manquent, et l'interface l'indique.

## Première configuration (10 minutes)

1. **Capteurs** : Hardware > « Démarrer LHM ». Windows demande l'autorisation administrateur. L'application active le serveur web de LibreHardwareMonitor (port 8085) après avoir sauvegardé sa configuration (`LibreHardwareMonitor.config.mcc-backup`).
2. **RGB** : fermez ou désactivez l'éclairage dans **Razer Synapse/Chroma, ASUS Armoury Crate et MSI Center** pour les appareils que vous pilotez ici. Ils tournent actuellement et entrent en conflit avec OpenRGB : deux logiciels ne doivent pas piloter le même appareil.
3. **Ventilation** : lancez FanControl en administrateur, laissez-le détecter les ventilateurs, créez vos courbes, puis enregistrez une configuration par mode (Fichier > Enregistrer sous). Dans Cooling, associez chaque mode (Silencieux / Équilibré / Performance / Gaming) à son fichier.
4. **PlayStation** : installez PS Remote Play depuis la page officielle (bouton dans PlayStation Center). Dans l'onglet Console, cliquez sur « Rechercher » puis « Mémoriser » sur votre PS5 (PS5-841, 192.168.1.24).
5. **Automatisations** : activez les règles d'exemple ou créez les vôtres (Automation Center).

## Les sections

- **Dashboard** : vue d'ensemble en temps réel, état de chaque module, raccourcis.
- **Hardware** : CPU par cœur, GPU, RAM, disques, réseau, latence, sources des capteurs.
- **Cooling** : profils de ventilation (configurations FanControl), aperçu des courbes, configuration de secours.
- **RGB Studio** : Static, Breathing, Rainbow, Wave, Color Cycle, couleurs, vitesse, luminosité, par appareil, profils. « Reactive » est grisé : ce mode n'est pas disponible via le SDK OpenRGB sur ces appareils.
- **Gaming Hub** : bibliothèque Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot et jeux ajoutés à la main, avec jaquettes, favoris, catégories, lancement, temps de jeu.
- **AMD Center** : surveillance Radeon, pilote, technologies disponibles pour RDNA 4, profils (mode d'alimentation, Mode Jeu, rappels Adrenalin), mesure des FPS avec PresentMon.
- **Wallpaper Studio** : lecture/pause, son, changement de fond par écran, profils Wallpaper Engine.
- **Windows Manager** : mode sombre, fond d'écran, modes d'alimentation, Mode Jeu, applications au démarrage, écrans, audio, verrouiller / veille / redémarrer / éteindre (avec confirmation).
- **PlayStation Center** : découverte de la PS5, client Remote Play (lancer, agrandir, fermer), manettes, **Remote Play AMD Optimizer** (voir `docs/REMOTE_PLAY_AMD.md`).
- **Automation Center** : « au lancement de tel jeu / de Remote Play → profil RGB, ventilation, AMD, alimentation, fond d'écran… », avec restauration à la fermeture.
- **Statistics** : historique (1 h / jour / semaine / mois), sessions de jeu, comparaison, export CSV (Excel FR).
- **Settings** : thèmes (Dark Gaming, AMOLED, Minimal, Custom), couleurs, transparence, taille, densité, animations, chemins, alertes, conservation des données, sauvegarde/import, journaux, diagnostics.

## Sécurité

- **Mode simulation** (Settings > Général) : toutes les actions qui modifient le système sont seulement journalisées.
- Les actions sensibles (arrêt, redémarrage, fermeture de Remote Play, réinitialisation, effacement de l'historique, test d'une règle) demandent une confirmation. L'arrêt et le redémarrage laissent 10 s pour annuler.
- Aucune écriture dans des registres matériels non documentés. La ventilation passe uniquement par FanControl, le RGB uniquement par OpenRGB.
- Aucun mot de passe demandé ni stocké. Aucune télémétrie.
- Rien ne contourne les protections Sony ni les permissions Windows : les actions qui demandent l'administrateur passent par la demande d'autorisation Windows.

## Limites connues (honnêtement)

- **Températures / ventilateurs / watts** : demandent LibreHardwareMonitor lancé en administrateur.
- **Contrôle des ventilateurs** : aucun pour l'instant, car FanControl n'a encore aucun ventilateur calibré (son journal indique que ses capteurs ne se sont pas initialisés sans droits administrateur).
- **Réglages Radeon (FSR, AFMF, RSR, Anti-Lag, Chill…)** : AMD ne fournit pas d'API publique simple pour les lire ou les modifier hors SDK ADLX en C++. L'application indique leur disponibilité et ouvre Adrenalin, mais ne prétend pas les piloter.
- **PresentMon (FPS)** : demande les droits administrateur.
- **PS5** : découverte et état seulement. Le réveil et le lancement de jeux à distance demandent le compte PSN et le protocole privé Sony : non implémentés, volontairement.
- **Remote Play AMD Optimizer** : les mesures sur une vraie session n'ont **pas** pu être faites, car le client PS Remote Play n'est pas installé. La phase n'est donc **pas validée** (voir `docs/REMOTE_PLAY_AMD.md`).
- **Périphérique audio par défaut** : Windows n'offre pas d'API publique pour le changer : le bouton ouvre les paramètres Son.

## Développement

```powershell
npm install
npm run tauri dev       # application en mode développement
npm run typecheck       # TypeScript strict
cd src-tauri; cargo test --lib          # 27 tests unitaires
cd src-tauri; cargo test --test live -- --ignored   # tests sur le vrai PC (lecture seule)
npx tauri build         # exe + installateur NSIS
```

Voir `docs/ARCHITECTURE.md` pour la structure et les choix techniques.
