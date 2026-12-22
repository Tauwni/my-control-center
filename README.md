<div align="center">

![MY CONTROL CENTER](docs/images/banner-fr.jpg)

**Français** · [English](README.en.md)

[![Version](https://img.shields.io/github/v/release/Tauwni/my-control-center?label=version&color=ff3b5c)](https://github.com/Tauwni/my-control-center/releases/latest)
[![Téléchargements](https://img.shields.io/github/downloads/Tauwni/my-control-center/total?label=t%C3%A9l%C3%A9chargements&color=7c5cff)](https://github.com/Tauwni/my-control-center/releases)
![Windows 10 et 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)
![Langues](https://img.shields.io/badge/langues-FR%20%7C%20EN%20%7C%20DE%20%7C%20ES-22c55e)

### [⬇️ Télécharger pour Windows](https://github.com/Tauwni/my-control-center/releases/latest/download/MyControlCenter-Setup.exe)

</div>

Votre dernier jeu en un clic, avec les bons réglages graphiques. L'application se fait oublier pendant la partie, puis vous montre ce que vous avez joué, consommé, et combien ça a coûté. Santé du PC, RGB, ventilateurs, overlay et analyse des crashs sont au même endroit.

> [!NOTE]
> Cette page décrit la **version 0.4.0**. Tant que le badge ci-dessus affiche une version plus ancienne, une partie de ces nouveautés n'est pas encore dans le téléchargement.

## Sommaire

[Aperçu](#aperçu) · [Installation](#installation) · [Mises à jour](#mises-à-jour-automatiques) · [Fonctions](#toutes-les-fonctions) · [AMD ou NVIDIA](#amd-nvidia-ou-autre) · [Légèreté](#légère-en-arrière-plan) · [Sécurité](#sécurité-et-vie-privée) · [Questions](#questions-fréquentes) · [Développement](#développement)

## Aperçu

<div align="center"><img src="docs/images/demarrage.gif" width="640" alt="Animation de démarrage"></div>

Toutes les images viennent de l'application réelle.

### Accueil
Le dernier jeu lancé, un gros bouton Jouer, et l'état du PC en direct.

![Accueil](docs/images/accueil-fr.jpg)

### Bibliothèque
Vos jeux Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot et Playnite, trouvés automatiquement avec leurs jaquettes.

![Mes jeux](docs/images/jeux-fr.jpg)

### Une page par jeu
Temps de jeu, FPS moyens, 1 % low, énergie et coût de chaque partie, réglages AMD réservés à ce jeu, recherche des crashs.

![Page d'un jeu](docs/images/jeu-fr.jpg)

| Réglages, crashs et sessions | Performances et conseils |
|---|---|
| ![Réglages et sessions](docs/images/jeu2-fr.jpg) | ![Performances](docs/images/performances-fr.jpg) |

### Consommation et coût
Combien votre tour consomme, par jour, par mois et par jeu. Ce qui est mesuré et ce qui est estimé sont toujours séparés.

![Consommation](docs/images/conso-fr.jpg)

### Overlay en jeu
Dix thèmes, tout est réglable, et vos propres thèmes s'exportent dans un fichier à partager. Rien n'est injecté dans les jeux.

![Overlay](docs/images/overlay-fr.jpg)

### Le reste

| Santé du PC, expliquée simplement | Carte graphique AMD |
|---|---|
| ![Matériel](docs/images/materiel-fr.jpg) | ![Carte AMD](docs/images/amd-fr.jpg) |
| **Éclairage RGB** | **Fonds d'écran animés** |
| ![RGB](docs/images/rgb-fr.jpg) | ![Fonds d'écran](docs/images/fonds-fr.jpg) |

### Quatre langues
Français, anglais, allemand et espagnol. L'application prend la langue de Windows ; vous pouvez en choisir une autre dans Paramètres > Général.

![Les quatre langues](docs/images/langues.jpg)

## Installation

1. Téléchargez **[MyControlCenter-Setup.exe](https://github.com/Tauwni/my-control-center/releases/latest/download/MyControlCenter-Setup.exe)** et lancez-le. Pas besoin d'être administrateur.
2. Windows peut afficher « Windows a protégé votre ordinateur », car l'installateur n'a pas de certificat payant. Vérifiez que le fichier vient bien de cette page, puis cliquez sur **Informations complémentaires > Exécuter quand même**.
3. Au premier lancement, l'application propose d'installer les programmes gratuits qui lui manquent. Tous sont facultatifs :

| Programme | Sert à |
|---|---|
| [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) | températures, ventilateurs, watts |
| [OpenRGB](https://openrgb.org) | éclairage RGB de toutes les marques |
| [FanControl](https://github.com/Rem0o/FanControl.Releases) | courbes de ventilateurs |
| PS Remote Play | jouer à la PS5 sur le PC |

Wallpaper Engine (payant, sur Steam) est utilisé s'il est déjà installé.

**Désinstaller** : Paramètres Windows > Applications > MY CONTROL CENTER.

## Mises à jour automatiques

L'application cherche une nouvelle version ici, sur GitHub, à l'ouverture puis toutes les 6 heures. Elle la télécharge, compte 15 secondes, l'installe et redémarre.

- **Jamais pendant un jeu** ni pendant PS Remote Play : elle attend la fin.
- Un bouton **Plus tard** repousse la mise à jour.
- Chaque fichier est **signé** et vérifié avant l'installation.
- Une version dont l'installation échoue n'est pas retentée en boucle.
- Désactivable dans Paramètres > Mises à jour. L'installation se fait alors en un clic, quand vous voulez.

Votre configuration et vos statistiques sont conservées.

## Toutes les fonctions

<details open>
<summary><b>🎮 Jeux</b></summary>

- **Accueil** : dernier jeu, bouton Jouer, état du PC en direct.
- **Mes jeux** : recherche, favoris, catégories, ajout de jeux à la main.
- **Profil AMD conseillé** : choisi selon le type de jeu, l'écran et les FPS déjà mesurés. Il est proposé, ou appliqué tout seul si vous le décidez. L'application relit le pilote pour vérifier, puis remet vos réglages habituels à la fin. Un réglage choisi à la main n'est jamais remplacé.
- **Avant / après** : compare vos parties avant et après un changement de réglages.
- **Analyse des crashs** : lit le journal de Windows et propose des solutions.
- **Overlay** : FPS, températures, charge, watts, plus un affichage clavier et souris.
- **Discord** : votre profil indique que vous êtes sur le launcher, dans votre langue, avec un lien vers cette page. Rien à configurer. Le texte s'efface quand un jeu démarre.
- **Steam** : sa fenêtre peut se fermer dès que le jeu est lancé.
- **PlayStation** : état de la PS5 sur le réseau et lancement de PS Remote Play.

</details>

<details>
<summary><b>🖥️ PC</b></summary>

- **Matériel** : chaque température est expliquée en une phrase ; tous les capteurs sont disponibles en mode expert.
- **Analyse du disque** : plus gros dossiers et fichiers, doublons vérifiés octet par octet, caches à vider. Les suppressions vont à la corbeille et les dossiers système sont verrouillés.
- **Ventilation** : passe d'une configuration FanControl à une autre.
- **Carte AMD** : Anti-Lag, AFMF, Boost, RSR, RIS, Chill, limiteur de FPS et plus. **Carte NVIDIA** : capteurs en direct.
- **Windows** : alimentation, Mode Jeu, programmes au démarrage, écrans, son.
- **Consommation** : énergie, coût, bilan du mois et puissance d'alimentation conseillée.
- **Statistiques** : historique, comparaison de sessions, export CSV.

</details>

<details>
<summary><b>🎨 Ambiance et automatisations</b></summary>

- **Éclairage RGB** : profils en un clic, création en 3 étapes, retour à l'éclairage d'origine.
- **Fonds d'écran** : Wallpaper Engine, pause, lecture et profils.
- **Automatisations** : « quand ce jeu démarre, change le RGB, les ventilateurs et le fond », puis tout revient à la fermeture.
- **Thèmes** de l'interface et sauvegarde de la configuration.

</details>

## AMD, NVIDIA ou autre

| | AMD Radeon | NVIDIA GeForce | Autre |
|---|:---:|:---:|:---:|
| Jeux, RGB, consommation, disque, Windows | ✅ | ✅ | ✅ |
| Températures et watts de la carte | ✅ | ✅ | avec LibreHardwareMonitor |
| Réglages du pilote et profils par jeu | ✅ | dans NVIDIA App | — |
| FPS moyens et 1 % low par jeu | ✅ | — | — |
| Analyse des crashs | ✅ | ✅ | ✅ |

L'application a été testée sur un PC avec carte AMD. Le code NVIDIA utilise la bibliothèque officielle, mais il a besoin de retours : [dites-nous ce que ça donne](https://github.com/Tauwni/my-control-center/issues).

## Légère en arrière-plan

Mesuré sur un Ryzen 5 5600X, en pourcentage d'**un seul cœur** (application + affichage) :

| | 0.3.2 | 0.4.0 |
|---|---:|---:|
| Accueil ouvert | 36,1 % | **6,5 %** |
| Fenêtre réduite | 35,7 % | **1,7 %** |
| Pendant un jeu (simulé) | non mesuré | **4,9 %** |

Mémoire : environ 290 Mo sur l'accueil, 210 Mo fenêtre réduite.

## Sécurité et vie privée

- **Aucune télémétrie**, aucun compte, aucun mot de passe demandé.
- Vos données restent sur votre PC, dans `%APPDATA%\MyControlCenter`.
- Seulement les bibliothèques officielles d'AMD (ADLX) et de NVIDIA (NVML, en lecture seule). Aucune écriture dans des registres matériels non documentés.
- Les actions sensibles demandent une confirmation.
- Le **mode simulation** permet de tout essayer sans rien modifier.
- Internet sert aux mises à jour, aux jaquettes et aux programmes que vous choisissez d'installer. Le texte Discord passe par l'application Discord ouverte sur votre PC.

## Questions fréquentes

<details><summary><b>Les températures affichent « — »</b></summary>

Il manque LibreHardwareMonitor, ou il n'est pas lancé. Ouvrez **Matériel** et activez-le en continu : Windows demande une seule autorisation. L'application n'invente jamais une valeur qu'elle ne connaît pas.
</details>

<details><summary><b>L'overlay ne s'affiche pas dans mon jeu</b></summary>

Mettez le jeu en **plein écran fenêtré** (sans bordure). Un jeu en plein écran exclusif cache les overlays externes. `Ctrl+Maj+F10` affiche ou masque les statistiques, `Ctrl+Maj+F11` le clavier.
</details>

<details><summary><b>Est-ce que je risque un bannissement ?</b></summary>

L'overlay est une fenêtre Windows normale : rien n'est injecté dans le jeu et sa mémoire n'est pas lue. Personne ne peut toutefois garantir les règles de chaque anti-triche.
</details>

<details><summary><b>Le coût affiché est-il exact ?</b></summary>

Le processeur et la carte graphique sont mesurés. Le reste de la tour est une estimation que vous pouvez régler, et l'écran n'est pas compté. Mettez votre prix du kWh dans les réglages.
</details>

<details><summary><b>Mon RGB clignote ou change tout seul</b></summary>

Deux programmes pilotent sans doute le même appareil. La page Éclairage RGB peut arrêter les autres, puis les relancer.
</details>

### Limites connues

- Sur NVIDIA, DLSS, Reflex et le limiteur se règlent dans NVIDIA App.
- Les journaux techniques restent en français dans toutes les langues.
- La PS5 ne peut pas être réveillée à distance : cela demanderait le protocole privé de Sony.
- Windows n'offre pas de moyen public de changer la sortie audio par défaut : le bouton ouvre les paramètres Son.

## Développement

**Tauri 2** et **Rust** pour le moteur, **React 19**, **TypeScript** et **Tailwind 4** pour l'interface, **SQLite** pour les statistiques.

```mermaid
flowchart LR
  UI["Interface<br>React"] <--> R["Moteur<br>Rust / Tauri"]
  R --> DB[("SQLite local")]
  R --> GPU["ADLX (AMD)<br>NVML (NVIDIA)"]
  R --> T["LibreHardwareMonitor<br>OpenRGB · FanControl"]
  R --> L["Steam, Epic, Xbox…"]
  R --> D["Discord local"]
  GH["GitHub Releases"] -->|mise à jour signée| R
```

```powershell
npm install
npm run tauri dev                                    # mode développement
npx tsc --noEmit                                     # vérification TypeScript
npx vitest run                                       # tests de l'interface et des traductions
cd src-tauri; cargo test --lib                       # tests du moteur
```

- [Architecture et choix techniques](docs/ARCHITECTURE.md)
- [Notes de la version 0.4.0](docs/NOTES-v0.4.0.md)
- [Signaler un problème ou proposer une idée](https://github.com/Tauwni/my-control-center/issues)

---

<sub>Projet indépendant, sans lien avec AMD, NVIDIA, Sony, Valve, Discord ou Microsoft. Les noms et les jaquettes appartiennent à leurs propriétaires.</sub>
