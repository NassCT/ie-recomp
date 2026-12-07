<p align="center">
  <img src="docs/media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, native on PC.</h3>
<p align="center">The DS game rebuilt for your computer from your own cartridge: sharper, smoother, moddable.</p>

<p align="center">
  <a href="#install"><b>Install</b></a> · <a href="#features">Features</a> ·
  <a href="#status">Status</a> · <a href="#how-it-works">How it works</a> ·
  <a href="#help">Help</a> · <a href="#credits">Credits</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe"><img src="https://img.shields.io/github/v/release/NassCT/ie-recomp-launcher?filter=launcher-*&label=download&color=1f8fff" alt="Download IE Recomp"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?logo=windows&logoColor=fff" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/game-Inazuma%20Eleven%202%20(FR)-ff8a00" alt="Inazuma Eleven 2, French version">
  <a href="https://github.com/NassCT/ie-recomp-launcher/releases"><img src="https://img.shields.io/github/downloads/NassCT/ie-recomp-launcher/total?label=downloads&color=0ab887" alt="Downloads"></a>
</p>

<p align="center"><sub><b>English</b> · <a href="docs/lang/README.fr.md">Français</a></sub></p>

**Free, no account, nothing to download but the launcher.** Give it your cartridge and it builds the game for your PC, in a few minutes.

<p align="center">
  <img src="docs/media/launcher-home.webp" width="900" alt="The IE Recomp launcher: home screen with the Continue button and the selected save">
  <br><sub>Pick up your game where you left it.</sub>
</p>

## Install

**[Download IE Recomp for Windows →](https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe)**

1. **Run the installer.** Windows may say "Windows protected your PC", because the file is not signed: click "More info", then "Run anyway". No administrator rights needed.
2. **Open Inazuma Eleven Recomp** from the Start menu. At first launch it downloads the game kit (a few MB).
3. **Give your cartridge**: the `.nds` file of the French *Inazuma Eleven 2*. Drag it onto the window or click "Choose the cartridge". The launcher checks it and builds the game; your file does not move.
4. **Play**: "New game", or import your save (`.sav`).

<sub>Files: `ie-recomp-setup.exe` (installer) · `ie-recomp-windows.exe` (launcher alone) · `sha256sums.txt`</sub>

Updates come with one click on **Update**, for the launcher and the game. Every file is checked (SHA-256) before it is installed.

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

## Status

| Game | Version | State |
| --- | --- | --- |
| **Inazuma Eleven 2: Fire Storm** | French (`.nds`) | ✅ Playable. Automated tests play the story from the start to chapter 2 at every change. |
| Other *Inazuma Eleven* games | | 🔜 Later |

| System | State |
| --- | --- |
| **Windows 10 / 11** | ✅ Installer |
| **Linux** | 🔧 Game kit ready; build the launcher from source ([development](docs/development.md)) |
| **macOS** | 🔜 Later |

Found a bug? [Report it](https://github.com/NassCT/ie-recomp-launcher/issues/new) with what you were doing and, if you can, a screenshot.

## How it works

The DS game is **statically recompiled**: each of its 14,633 functions is translated once from ARM code to C++, then compiled for your PC. The parts of the DS the game talks to (the screens, 2D and 3D, sound, touch screen, saves) are rebuilt in the engine, which adds what a DS cannot do: high resolution, filters, mods.

**The game is never downloaded.** It is built on your PC, from your cartridge. This repository holds no ROM, no save and no game image; the pictures in the launcher are read from your own cartridge.

## Help

[Player guide](docs/player-guide.md) ([en français](docs/player-guide.fr.md)) · [Controls](docs/player-guide.md#controls) · [Troubleshooting](docs/player-guide.md#troubleshooting) · [Add a language](docs/adding-a-language.md) · [Development](docs/development.md) · [Report a bug](https://github.com/NassCT/ie-recomp-launcher/issues/new)

<details>
<summary><b>Where your files are</b></summary>

Your data is kept apart from the launcher, so a reinstall loses none of it.

| What | Windows | Linux |
|---|---|---|
| settings, `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| screenshots | `Pictures\IE Recomp` | `~/Pictures/IE Recomp` |
| the copied cartridge, the kit, the prepared game | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

To uninstall: Windows Settings, Apps, "Inazuma Eleven Recomp", Uninstall. Your saves, settings and screenshots stay.

</details>

## Support IE Recomp

**Like the project?** A ⭐ on this repository helps other players find it. Bug reports and translations help just as much.

## Credits

- The recompilation started from [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) by matheus2x (MIT licence), with [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`).
- [SDL 3](https://libsdl.org), [Dear ImGui](https://github.com/ocornut/imgui), AMD FidelityFX FSR 1, SMAA, [Tauri](https://tauri.app) and React. Fonts: Kanit and Barlow Semi Condensed (SIL Open Font Licence). Full licences in the game kit's `licenses/` folder.

<sub>*Inazuma Eleven* is a series by LEVEL-5. IE Recomp is an unofficial fan project, not affiliated with LEVEL-5 or Nintendo. It provides no game data: you need your own cartridge.</sub>
