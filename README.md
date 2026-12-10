<p align="center">
  <img src="docs/media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, native on PC.</h3>
<p align="center">The DS game rebuilt for your computer from your own cartridge: sharper, smoother, moddable.</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><b>Download</b></a> ·
  <a href="#how-to-play">How to play</a> · <a href="#features">Features</a> · <a href="#why-ie-recomp">Why IE Recomp</a> ·
  <a href="docs/player-guide.md">Guide</a> · <a href="docs/faq.md">FAQ</a> ·
  <a href="https://github.com/NassCT/ie-recomp/issues/new">Report a problem</a> ·
  <a href="#support-ie-recomp">Support</a> · <a href="https://discord.gg/f9UvJyygQt">Discord</a> · <a href="#credits">Credits</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><img src="assets/badges/download.svg" alt="Download IE Recomp"></a>
  <img src="assets/badges/windows-10-11-0078d4.svg" alt="Windows 10 and 11">
  <img src="assets/badges/game-inazuma-eleven-2-fr-ff8a00.svg" alt="Inazuma Eleven 2, French version">
  <a href="https://discord.gg/f9UvJyygQt"><img src="assets/badges/discord-join-5865f2.svg" alt="Join the Discord server"></a>
</p>

<!-- Donation badges: replace each #support-ie-recomp with your page (see the links in the Support section). -->
<p align="center">
  <a href="#support-ie-recomp"><img src="assets/badges/sponsor-ea4aaa.svg" alt="Sponsor on GitHub"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/buy-me-a-coffee-ffdd00.svg" alt="Buy me a coffee"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/ko-fi-ff5e5b.svg" alt="Ko-fi"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/paypal-003087.svg" alt="PayPal"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/patreon-000.svg" alt="Patreon"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/stripe-635bff.svg" alt="Donate with Stripe"></a>
</p>

<p align="center"><sub><b>English</b> · <a href="docs/lang/README.fr.md">Français</a></sub></p>

**Free, no account, nothing to download but the launcher.** Give it your cartridge and it builds the game for your PC, in a few minutes.

<p align="center">
  <img src="docs/media/launcher-home.webp" width="900" alt="The IE Recomp launcher: home screen with the Continue button and the selected save">
  <br><sub>Pick up your game where you left it.</sub>
</p>

## How to play

**What you need**: your own dump of the French DS cartridge, as an `.nds` file (zipped is fine for the archives below). No game file comes with IE Recomp, and none is downloaded.

| Game | Cartridge (game code) |
| --- | --- |
| *Inazuma Eleven 2: Tempête de Feu* (Fire Storm) | French, `BEEF` |
| *Inazuma Eleven 2: Tempête de Glace* (Blizzard) | French, `BEBF` |
| *Inazuma Eleven* | French, `YEEF` |

**Where to get it**

- **[GitHub releases](https://github.com/NassCT/ie-recomp/releases/latest)**, the official page:
  - Windows: `IE-Recomp-Launcher-<version>-Windows-x64-Setup.exe` (installer, updates itself), or `IE-Recomp-<version>-Windows-x64.zip` (portable: unzip anywhere, start `IE-Recomp.exe`);
  - Linux: `IE-Recomp-<version>-Linux-x64.AppImage`, or the same folder as `IE-Recomp-<version>-Linux-x64.tar.xz` (start `AppRun`).
- **[Quiver Launcher](https://quiverlauncher.com)** and **[RecompLauncher](https://recomplauncher.com)**, game launchers that install recompilations and keep them up to date (IE Recomp is being submitted to both). They install the portable archive, ask for your cartridge, build the game once and start it; updates come from them.

**Steps** (installer or portable archive)

1. **Start Inazuma Eleven Recomp.** Windows may say "Windows protected your PC", because the file is not signed: click "More info", then "Run anyway". No administrator rights needed. The installer's launcher downloads the game kit at first launch (a few MB); the archives already have it.
2. **Give your cartridge**: drag the `.nds` file onto the window or click "Choose the cartridge". The launcher checks it and builds the game for your PC, in a few minutes the first time; your file does not move. On Windows it downloads the compiler once (about 190 MB); on Linux it uses the system's C++ compiler (`g++` or `clang++`).
3. **Play**: "New game", or import your save (`.sav`).

<sub>Other files of a release: `IE-Recomp-Launcher-<version>-Windows-x64-Portable.exe` (the launcher alone) · `IE-Recomp-Launcher-<version>-SHA256.txt` (checksums)</sub>

Updates come with one click on **Update**, for the launcher and the game. Every file is checked (SHA-256) before it is installed. Installed by Quiver Launcher or RecompLauncher, IE Recomp never updates itself and keeps everything in that launcher's data folder (Settings › Updates says so).

## Features

| | |
| --- | --- |
| 🖥️ **Native PC game** | No emulator: the game's code is translated for your processor. |
| 🔍 **Sharper picture** | 3D up to ×8, smooth textures, 60 fps 3D (prototype), FSR 1 and SMAA, wide 16:9 or stacked screens. |
| 🎮 **Keyboard and gamepad** | Ready to play, buttons placed as on a Nintendo controller, fast-forward and rewind. |
| 💾 **Your saves, safe** | In-game saves, savestates, a backup before every game; import, duplicate and export. |
| 🧩 **Mods** | Install from a folder or a `.zip`, turn on and off, set options. HD text and HD texture packs. |
| ✏️ **Editor** | Players, special techniques, teams, kits, story matches, items and shops, saved as a mod you can share. |
| 🏆 **Achievements and gallery** | Achievements, and your screenshots in one place. |
| 💬 **Discord** | Your profile shows the chapter, the place and the score of your match. |
| 🌍 **Your language** | Launcher in English and French; anyone can add a language. |

<p align="center">
  <img src="docs/media/launcher-saves.webp" width="440" alt="The Saves tab: the list of saves and the selected save with its level, roster, time and achievements">
  &nbsp;
  <img src="docs/media/launcher-editor.webp" width="440" alt="The Editor tab: a player with their name, position, element and stats">
  <br><sub>Saves and the editor, shown with the launcher's sample data and no game images.</sub>
</p>

## Why IE Recomp

What you get compared with the game on a DS or in an emulator:

| | Nintendo DS | Emulator | **IE Recomp** |
| --- | --- | --- | --- |
| How it runs | The console | A program imitates the whole DS, processor included | **The game's own code, translated for your PC** |
| Picture | 256 × 192 per screen | Depends on the emulator | **3D up to ×8, smooth textures, 60 fps 3D (prototype), FSR 1, SMAA** |
| Screens | Two, one above the other | Usually side by side or stacked | **Wide 16:9 or stacked, bottom screen enlarged** |
| Saves | In the game | In the game, savestates | **In the game, savestates, rewind, a backup before every game** |
| Mods and translations | — | Patching files by hand | **A Mods tab, HD text, HD textures, game-text translations** |
| Changing the game | — | Hacking tools | **A built-in editor: players, techniques, teams, matches, items, shops** |
| Discord | — | "Playing" at best | **Chapter, place, match score** |
| Updates | — | By hand | **One click, every file checked** |
| Getting the game | Your cartridge | A file you provide | **Your cartridge, built on your PC; nothing downloaded** |

## Status

| Game | Version | State |
| --- | --- | --- |
| **Inazuma Eleven 2: Fire Storm** | French (`.nds`) | ✅ Playable. Automated tests play the story from the start to chapter 2 at every change. |
| Other *Inazuma Eleven* games | | 🔜 Later |

| System | State |
| --- | --- |
| **Windows 10 / 11** | ✅ Installer, portable archive |
| **Linux** | 🧪 AppImage and archive from the next release (not tried by players yet) |
| **macOS** | 🔜 Later |

Found a bug? [Report it](https://github.com/NassCT/ie-recomp/issues/new) with what you were doing and, if you can, a screenshot, or tell us on [Discord](https://discord.gg/f9UvJyygQt).

## How it works

The DS game is **statically recompiled**: each of its 14,633 functions is translated once from ARM code to C++, then compiled for your PC. The parts of the DS the game talks to (the screens, 2D and 3D, sound, touch screen, saves) are rebuilt in the engine, which adds what a DS cannot do: high resolution, filters, mods.

**The game is never downloaded.** It is built on your PC, from your cartridge. This repository holds no ROM, no save and no game image; the pictures in the launcher are read from your own cartridge.

## Help

[Player guide](docs/player-guide.md) ([en français](docs/player-guide.fr.md)) · [FAQ](docs/faq.md) · [Controls](docs/player-guide.md#controls) · [Troubleshooting](docs/player-guide.md#troubleshooting) · [Add a language](docs/adding-a-language.md) · [Development](docs/development.md) · [Contributing](CONTRIBUTING.md) · [Report a bug](https://github.com/NassCT/ie-recomp/issues/new) · [Discord](https://discord.gg/f9UvJyygQt)

<details>
<summary><b>Where your files are</b></summary>

Your data is kept apart from the launcher, so a reinstall loses none of it.

| What | Windows | Linux |
|---|---|---|
| settings, `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| screenshots | `Pictures\IE Recomp` | `~/Pictures/IE Recomp` |
| the copied cartridge, the kit, the prepared game | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Installed by Quiver Launcher or RecompLauncher, everything (saves, settings, mods, screenshots, logs, the copied cartridge and the prepared game) is in that launcher's data folder for the game (`recompdata`), and its kit is the one in the archive.

To uninstall: Windows Settings, Apps, "Inazuma Eleven Recomp", Uninstall. Your saves, settings and screenshots stay.

</details>

## Support IE Recomp

**IE Recomp is free and made in spare time.** A donation helps keep it going and bring more of the series to PC.

<!-- Replace each #support-ie-recomp below with your page:
     GitHub Sponsors: https://github.com/sponsors/USERNAME
     Buy Me a Coffee: https://buymeacoffee.com/USERNAME
     Ko-fi:           https://ko-fi.com/USERNAME
     PayPal:          https://paypal.me/USERNAME
     Patreon:         https://patreon.com/USERNAME
     Stripe:          your Stripe payment link -->
<p align="center">
  <a href="#support-ie-recomp"><img src="assets/badges/sponsor-on-github-ea4aaa.svg" alt="Sponsor on GitHub" height="40"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/buy-me-a-coffee-ffdd00.svg" alt="Buy me a coffee" height="40"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/ko-fi-ff5e5b.svg" alt="Ko-fi" height="40"></a>
  <br>
  <a href="#support-ie-recomp"><img src="assets/badges/paypal-003087.svg" alt="PayPal" height="40"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/patreon-000000.svg" alt="Patreon" height="40"></a>
  <a href="#support-ie-recomp"><img src="assets/badges/stripe-635bff.svg" alt="Donate with Stripe" height="40"></a>
</p>

No money? A ⭐ on this repository, a bug report or a translation helps just as much. Come and talk on **[Discord](https://discord.gg/f9UvJyygQt)**.

## Credits

- The recompilation started from [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) by matheus2x (MIT licence), with [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`).
- [SDL 3](https://libsdl.org), [Dear ImGui](https://github.com/ocornut/imgui), AMD FidelityFX FSR 1, SMAA, [Tauri](https://tauri.app) and React. Fonts: Kanit and Barlow Semi Condensed (SIL Open Font Licence). Full licences in the game kit's `licenses/` folder.

<sub>*Inazuma Eleven* is a series by LEVEL-5. IE Recomp is an unofficial fan project, not affiliated with LEVEL-5 or Nintendo. It provides no game data: you need your own cartridge.</sub>
