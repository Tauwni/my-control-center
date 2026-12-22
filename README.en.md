<div align="center">

![MY CONTROL CENTER](docs/images/banner-en.jpg)

[Français](README.md) · **English**

[![Version](https://img.shields.io/github/v/release/Tauwni/my-control-center?label=version&color=ff3b5c)](https://github.com/Tauwni/my-control-center/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)
![Languages](https://img.shields.io/badge/languages-FR%20%7C%20EN%20%7C%20DE%20%7C%20ES-22c55e)

### [⬇️ Download for Windows](https://github.com/Tauwni/my-control-center/releases/latest/download/MyControlCenter-Setup.exe)

</div>

Start your last game in one click, with the right graphics settings. The app stays out of the way while you play, then shows what you played, how much power it used and what it cost. PC health, RGB, fans, overlay and crash analysis live in the same place.

> [!NOTE]
> This page describes **version 0.4.0**. While the badge above shows an older version, some of these features are not in the download yet.

## A look at the app

Every picture comes from the real app.

![Home](docs/images/accueil-en.jpg)

| Library | Game page |
|---|---|
| ![Library](docs/images/jeux-en.jpg) | ![Game page](docs/images/jeu-en.jpg) |
| **Power usage and cost** | **In-game overlay** |
| ![Power usage](docs/images/conso-en.jpg) | ![Overlay](docs/images/overlay-en.jpg) |
| **PC health** | **AMD card** |
| ![Hardware](docs/images/materiel-en.jpg) | ![AMD card](docs/images/amd-en.jpg) |
| **RGB lighting** | **Statistics** |
| ![RGB](docs/images/rgb-en.jpg) | ![Statistics](docs/images/stats-en.jpg) |

## Features

- **Launcher**: Steam, Epic, Xbox, Ubisoft, EA, Battle.net, Riot and Playnite games found automatically.
- **AMD settings per game**: suggested or applied for you, checked in the driver, then your usual settings come back.
- **Game page**: play time, average FPS, 1% low, energy, cost, crash analysis.
- **Overlay**: ten themes, fully adjustable, shareable. Nothing is injected into games.
- **Power usage**: per day, month and game. Measured and estimated values are always kept apart.
- **PC**: temperatures explained in plain words, disk analysis, fans, Windows settings.
- **Ambience**: RGB through OpenRGB, Wallpaper Engine, automations when a game starts.
- **Discord**: your profile shows you are in the launcher, in your language, with a link to this page. Nothing to set up.
- **Languages**: English, French, German, Spanish.

## Install

1. Download **[MyControlCenter-Setup.exe](https://github.com/Tauwni/my-control-center/releases/latest/download/MyControlCenter-Setup.exe)** and run it. No administrator rights needed.
2. Windows may show "Windows protected your PC", because the installer has no paid certificate. Check that the file comes from this page, then choose **More info > Run anyway**.
3. On first launch the app offers to install the free tools it can use (LibreHardwareMonitor, OpenRGB, FanControl, PS Remote Play). All are optional.

## Automatic updates

The app checks GitHub at launch, then every 6 hours. It downloads the new version, counts down 15 seconds, installs it and restarts. This never happens during a game or PS Remote Play. Every file is signed and verified, you can postpone it, and you can turn it off in the settings.

## AMD, NVIDIA or other

| | AMD Radeon | NVIDIA GeForce | Other |
|---|:---:|:---:|:---:|
| Games, RGB, power usage, disk, Windows | ✅ | ✅ | ✅ |
| GPU temperature and power | ✅ | ✅ | with LibreHardwareMonitor |
| Driver settings and per-game profiles | ✅ | in NVIDIA App | — |
| Average FPS and 1% low per game | ✅ | — | — |

Tested on a PC with an AMD card. NVIDIA support uses the official library and [needs feedback](https://github.com/Tauwni/my-control-center/issues).

## Security and privacy

- No telemetry, no account, no password.
- Your data stays on your PC, in `%APPDATA%\MyControlCenter`.
- Official AMD and NVIDIA libraries only; no writes to undocumented hardware registers.
- Sensitive actions ask for confirmation, and simulation mode lets you try everything safely.

## Development

Tauri 2, Rust, React 19, TypeScript, Tailwind 4, SQLite. See the [French page](README.md#développement) for the commands and [ARCHITECTURE.md](docs/ARCHITECTURE.md) for the design.

---

<sub>Independent project, not affiliated with AMD, NVIDIA, Sony, Valve, Discord or Microsoft. Names and cover art belong to their owners.</sub>
