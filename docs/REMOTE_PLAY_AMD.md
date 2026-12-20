# Remote Play AMD Optimizer : étude et état

## Ce qu'on peut et ne peut pas faire

Une session PS Remote Play enchaîne : **PS5 (rendu du jeu) → encodage vidéo → réseau → décodage dans le client PC → affichage**.

| Étape | Qui calcule | Peut-on agir depuis le PC ? |
|---|---|---|
| FSR / upscaling **dans le jeu PS5** | PS5 | **Non.** L'image arrive déjà finale et encodée. |
| Définition et fréquence du flux (720p à 4K, 30/60 i/s) | Réglage du client Sony | Oui, **à la main** dans PS Remote Play. Aucune API. |
| Décodage et mise à l'échelle de la fenêtre | Client Sony | Non (aucun réglage exposé). |
| Upscaling spatial côté PC (RSR / FSR 1) | Pilote AMD | **RSR ne s'applique pas** aux fenêtres : il ne marche que pour un jeu en plein écran exclusif rendu sous la définition native. |
| Génération d'images (AFMF 2) | Pilote AMD | Possible en théorie sur une application DirectX 11/12 **en plein écran**. Compatibilité du client non garantie : **à mesurer**. |
| Netteté (Radeon Image Sharpening 2) | Pilote AMD | Peut-être, sur un profil RemotePlay.exe : **à tester**. |
| Priorité, mode d'alimentation, GPU hautes performances, Mode Jeu | Windows | **Oui, automatique** (profils de l'Optimizer). |

**Principe affiché partout dans l'application** : aucun traitement côté PC n'augmente le framerate calculé par la PS5. La génération d'images crée des images intermédiaires et ajoute au moins une image de latence. La priorité reste la **latence** et la **qualité d'image**.

## Les 6 profils

| Profil | Automatique | À faire à la main |
|---|---|---|
| Quality | alimentation, Mode Jeu, GPU hautes perf., fenêtre agrandie | client : 1080p/1440p, fréquence élevée ; RIS 2 à tester |
| Balanced (défaut) | idem, priorité normale | client : 1080p |
| Performance | idem, priorité haute | client : fréquence élevée |
| Low Latency | idem, priorité haute | Ethernet, 720p/1080p, **AFMF désactivé**, Chill désactivé |
| Experimental Upscaling *(expérimental)* | idem | plein écran, RIS 2 à tester, comparer au banc |
| Frame Generation Test *(expérimental)* | idem | AFMF sur RemotePlay.exe, plein écran, vérifier au banc si les FPS présentés doublent |

## Banc de mesure

PlayStation Center > AMD Optimizer > « Lancer la mesure ». Pendant 10 à 60 s, il mesure :

- la charge GPU/CPU globale, et celle du processus RemotePlay.exe ;
- la latence moyenne et maximale vers la PS5, ainsi que les pertes de ping ;
- les FPS présentés et le 1 % bas du client, via PresentMon (fourni avec Adrenalin, droits administrateur requis).

Chaque mesure est enregistrée avec son profil (SQLite) et comparée dans un tableau avant/après.

## Piste non livrée : upscaler FSR 1 maison

Capturer la fenêtre du client (Windows.Graphics.Capture), appliquer EASU + RCAS (FSR 1, open source, licence MIT) en Direct3D 11, puis afficher le résultat dans une fenêtre plein écran. C'est réalisable, mais cela ajoute une copie et au moins une image de latence. Le gain est douteux sur un flux vidéo déjà compressé. Ce n'est pas livré tant que cela n'a pas été mesuré sur une vraie session.

## État de validation : NON TERMINÉE

Le cahier des charges impose des tests réels sur le client Remote Play et la RX 9060 XT. **Ils n'ont pas pu être faits** : PS Remote Play n'est pas installé sur ce PC, la PS5 était en mode repos et aucune DualSense n'était connectée.

Testé : découverte de la PS5 (nom, adresse IP locale, version du logiciel système, mode repos), détection « client absent », affichage des profils, mesures en direct.

Pour terminer la validation :

1. Installer PS Remote Play, puis lancer une session.
2. Lancer LibreHardwareMonitor et MY CONTROL CENTER en administrateur (pour PresentMon).
3. Faire une mesure « Sans profil », puis une par profil, sur la même scène de jeu.
4. Pour Frame Generation Test : activer AFMF sur RemotePlay.exe dans Adrenalin, mettre le client en plein écran, mesurer, puis comparer les FPS présentés et la latence ressentie.
