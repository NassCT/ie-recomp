<p align="center">
  <img src="docs/media/logo.png" alt="IE Recomp" width="140">
</p>

<h1 align="center">Inazuma Eleven Recomp</h1>

<h3 align="center">Inazuma Eleven, native on PC.</h3>
<p align="center">The DS game rebuilt for your computer from your own cartridge: sharper, smoother, moddable.</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><b>Download</b></a> ·
  <a href="https://github.com/NassCT/ie-recomp-engine"><b>Engine source</b></a> ·
  <a href="#how-to-play">How to play</a> · <a href="#the-launcher">The launcher</a> · <a href="#downloads">Downloads</a> · <a href="#why-ie-recomp">Why IE Recomp</a> ·
  <a href="docs/player-guide.md">Guide</a> · <a href="docs/faq.md">FAQ</a> ·
  <a href="https://github.com/NassCT/ie-recomp/issues/new">Report a problem</a> ·
  <a href="#building-from-source">Build</a> · <a href="#support-ie-recomp">Support</a> · <a href="https://discord.gg/f9UvJyygQt">Discord</a> · <a href="#credits">Credits</a>
</p>

<p align="center">
  <a href="https://github.com/NassCT/ie-recomp/releases/latest"><img src="assets/badges/download.svg" alt="Download IE Recomp"></a>
  <img src="assets/badges/windows-10-11-0078d4.svg" alt="Windows 10 and 11">
  <img src="assets/badges/game-inazuma-eleven-2-fr-ff8a00.svg" alt="Inazuma Eleven 2, French version">
  <a href="https://discord.gg/f9UvJyygQt"><img src="assets/badges/discord-join-5865f2.svg" alt="Join the Discord server"></a>
  <a href="https://decompbuddy.com/games/inazuma-eleven-ie-recomp-nintendo-ds"><img src="https://decompbuddy.com/badge.svg" alt="Listed on Decomp Buddy"></a>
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

<p align="center"><sub><b>English</b> · <a href="docs/lang/README.fr.md">Français</a> · <a href="docs/lang/README.it.md">Italiano</a> · <a href="docs/lang/README.ja.md">日本語</a></sub></p>

**Free, no account, no game files to download.** Give the launcher your own cartridge and it builds the game for your PC, in a few minutes. Then it is your home for the game: saves, mods, editor, achievements, screenshots, controls and music, in English, French, Italian or Japanese.

<p align="center">
  <img src="docs/media/launcher-home.webp" width="900" alt="The IE Recomp launcher: home screen with the Continue button and the selected save">
  <br><sub>Pick up your game where you left it. (The launcher's sample data, no game images.)</sub>
</p>

## How to play

**What you need**: your own dump of a DS cartridge, as an `.nds` file (zipped is fine). No game file comes with IE Recomp, and none is downloaded. The launcher recognises these cartridges; each region is its own version, with its own files, so you can keep several side by side (a badge, FR, EU, IT or JP, says which one you are playing).

| Game | Cartridge | Region | Language | Code |
| --- | --- | --- | --- | --- |
| *Inazuma Eleven* | *Inazuma Eleven* | FR | Français | `YEEF` |
| *Inazuma Eleven* | *Inazuma Eleven* | EU | English | `YEEP` |
| *Inazuma Eleven* | *Inazuma Eleven* | IT | Italiano | `YEEI` |
| *Inazuma Eleven* | *イナズマイレブン* | JP | 日本語 | `YEEJ` (recognised, not supported yet) |
| *Inazuma Eleven 2* | *Tempête de Feu* | FR | Français | `BEEF` |
| *Inazuma Eleven 2* | *Tempête de Glace* | FR | Français | `BEBF` |
| *Inazuma Eleven 2* | *Firestorm* | EU | English | `BEEP` |
| *Inazuma Eleven 2* | *Blizzard* | EU | English | `BEBP` |

The French cartridges are fully supported. The others are recognised and kept today; each one becomes playable as soon as the game kit builds its region (the launcher says so in the game menu ("waits for its game kit") and builds it by itself after the update). Their save editor and editor stay read only until their layout is checked.

1. **Get the launcher** from the [releases page](https://github.com/NassCT/ie-recomp/releases/latest) (which file: see [Downloads](#downloads)), or from a game catalog (see [Game catalogs](#game-catalogs)).
2. **Start it.** Windows may say "Windows protected your PC", because the file is not signed: click "More info", then "Run anyway". No administrator rights needed. Without a game kit yet, the launcher downloads it first (a few MB); the archives already have it.
3. **Give your cartridge**: drag the `.nds` file onto the window or click "Choose the cartridge". The launcher checks it (size and SHA-1), copies it into its own folder and builds the game for your PC; your file stays where it is. The first time takes a few minutes: on Windows the launcher downloads the compiler once (about 190 MB); on Linux it uses the system's C++ compiler (`g++` or `clang++`).
4. **Play**: "New game", "Continue", or import a save (`.sav`) from your DS or an emulator.

Each game, version and region has its own saves, settings, mods and screenshots: switch between them with the **Game** menu at the top. The European and Italian cartridges of a game read each other's saves.

## The launcher

| | |
| --- | --- |
| 🏠 **Home** | Continue the last save in one click, or start a new game in a new save file. The selected save shows its chapter, team, level and play time; the background is your own picture if you put one in `backgrounds/`. **Ctrl K** searches the whole launcher (pages, settings, saves, actions). |
| 💾 **Saves** | Every save of the version with its level, roster, time, chapter and achievements; sort, import, duplicate, rename, export and delete (a deleted save can be put back). Your quick saves (savestates) with their picture and place. A safety copy of the save is made before every game. |
| ✏️ **Save editor** | Changes an IE2 save's prestige and friendship points, item counts and players' levels, only with the fields that are known to be safe. Every value is checked, the save's checksums are computed again, and a safety copy is kept (« Restore previous version »). |
| 🏆 **Achievements** | Per save: unlocked, in progress and locked, with their progress. |
| 🖼️ **Gallery** | Your in-game screenshots (F12): large view, previous and next, filter by version, copy to the clipboard, delete and put back. |
| 🧩 **Mods** | Install from a folder or a `.zip`, turn on and off, set options, choose the load order (conflicts are shown). HD text and HD textures come with the game; translations of the game's text are mods too. |
| 🛠️ **Editor** | Players, special techniques, teams, kits, story matches, items and shops, read from your cartridge and saved as a mod you can share. |
| ⚙️ **Settings** | Button icons (Xbox, PlayStation, Nintendo, keyboard), safety copies, launcher and game-text language, what the launcher does while you play, updates, folders, Discord, credits. |
| 🎮 **Controls** | Settings › Controls draws an open DS console with the key or controller button of each of its buttons beside it: click one and press the new key. Also the port's shortcuts (fast-forward, rewind, quick save and load, screenshot, fullscreen…), for keyboard and controller. The game's pause menu reads the same settings. |
| 🎵 **Music** | The music button plays the title theme, opening and ending credits of each game whose cartridge you gave (*Inazuma Eleven 2* and *Inazuma Eleven*, grouped by game), decoded from your own cartridge: queue, shuffle, loop and volume. Silent while the game runs. |
| 💬 **Discord** | Your profile shows that you are playing, then the chapter, place and score of your match. |
| ⌨️ **Keyboard and controller** | The whole launcher works with the arrows or the D-pad, Enter (A), Esc (B) and Q / E (LB / RB). |

<p align="center">
  <img src="docs/media/launcher-saves.webp" width="440" alt="The Saves tab: the list of saves and the selected save with its level, roster, time and achievements">
  &nbsp;
  <img src="docs/media/launcher-editor.webp" width="440" alt="The Editor tab: a player with their name, position, element and stats">
  <br><sub>Saves and the editor, shown with the launcher's sample data and no game images.</sub>
</p>

In the game itself: 3D up to ×8, smoother textures, 60 fps 3D (prototype), FSR 1 and SMAA, wide 16:9 or stacked screens, keyboard and gamepad, fast-forward, rewind and savestates, all set in the game's pause menu (Esc).

## Downloads

Every launcher release on the [releases page](https://github.com/NassCT/ie-recomp/releases/latest) has these files. Every file the launcher downloads is checked against the release's SHA-256 checksums before it is used.

| File | What it is | Updates |
| --- | --- | --- |
| `IE-Recomp-Launcher-<version>-Windows-x64-Setup.exe` | **Installer** (Windows, recommended): Start menu entry, uninstaller | **Updates itself**: launcher and game kit, one click on **Update** |
| `IE-Recomp-Launcher-<version>-Windows-x64-Portable.exe` | **Portable** single file: the launcher alone, nothing installed | **No auto-update**: download the new version from the releases page |
| `IE-Recomp-<version>-Windows-x64.zip` | Portable archive: `IE-Recomp.exe`, the game kit (`sdk/`) and `recomplauncher.json`; unzip anywhere | No auto-update (updated by the game catalogs) |
| `IE-Recomp-<version>-Linux-x64.AppImage` | Linux, portable, with the game kit inside | No auto-update (updated by the game catalogs) |
| `IE-Recomp-<version>-Linux-x64.tar.xz` | The same as a folder: start `AppRun` | No auto-update |
| `IE-Recomp-Launcher-<version>-SHA256.txt` | The checksums of the files above | |

**Portable copies never update themselves.** They do not even look for new versions: Settings › Updates says "Portable version: updates are off" with a button to the releases page. A copy counts as portable when its file name contains `-Portable`, when a file named `portable` (or `portable.txt`) sits beside it, when it is one of the archives above (`recomplauncher.json` or `sdk/` beside it), or, on Windows, when it was not installed by the installer (no `uninstall.exe` beside it). Only the installer's copy updates itself; you can turn its automatic check off in Settings › Launcher.

### Game catalogs

**[Quiver Launcher](https://quiverlauncher.com)** and **[RecompLauncher](https://recomplauncher.com)** install recompilations and keep them up to date (IE Recomp is being submitted to both). They install the portable archive, read `recomplauncher.json` (the three games, the cartridges of every region and the commands below), ask for your cartridge, build the game once and start it. Installed this way, IE Recomp never updates itself and keeps everything (settings, saves, mods, screenshots, logs, the copied cartridge, the built game) in the catalog's data folder; Settings › Updates says which catalog manages it.

The same program does it from the command line:

```bash
IE-Recomp --prepare --data <dir> --ie2firestorm=<cartridge.nds or .zip> [--ie2blizzard=…] [--ie1=…] [--dry-run]
IE-Recomp --play --data <dir> [--game=ie2firestorm|ie2blizzard|ie1]
IE-Recomp --help
```

`--ie2firestorm`, `--ie2blizzard` and `--ie1` take that game's cartridge of any region (its header says which); to keep several regions, each also has its own option (`--ie2firestorm-en`, `--ie2blizzard-en`, `--ie1en`, `--ie1it`). `--prepare` builds the game without a window and prints progress lines; `--play` starts the chosen version with its last save and returns the game's exit code. Details: [docs/development.md](docs/development.md#game-catalogs-quiver-launcher-recomplauncher).

## Why IE Recomp

What you get compared with the game on a DS or in an emulator:

| | Nintendo DS | Emulator | **IE Recomp** |
| --- | --- | --- | --- |
| How it runs | The console | A program imitates the whole DS, processor included | **The game's own code, translated for your PC** |
| Picture | 256 × 192 per screen | Depends on the emulator | **3D up to ×8, smooth textures, 60 fps 3D (prototype), FSR 1, SMAA** |
| Screens | Two, one above the other | Usually side by side or stacked | **Wide 16:9 or stacked, bottom screen enlarged** |
| Saves | In the game | In the game, savestates | **In the game, savestates, rewind, a safety copy before every game, a save editor** |
| Mods and translations | — | Patching files by hand | **A Mods tab, HD text, HD textures, game-text translations** |
| Changing the game | — | Hacking tools | **A built-in editor: players, techniques, teams, matches, items, shops** |
| Discord | — | "Playing" at best | **Chapter, place, match score** |
| Updates | — | By hand | **One click with the installer, every file checked** |
| Getting the game | Your cartridge | A file you provide | **Your cartridge, built on your PC; nothing downloaded** |

## Status

| Game | Version | State |
| --- | --- | --- |
| **Inazuma Eleven 2: Fire Storm** | French (`BEEF`) | ✅ Playable. Automated tests play the story from the start to chapter 2 at every change. |
| **Inazuma Eleven 2: Blizzard** | French (`BEBF`) | ✅ Playable (same game code as Fire Storm). |
| **Inazuma Eleven** | French (`YEEF`) | 🧪 Recognised and prepared like IE2, with its own saves, settings, mods and pictures; needs game kit 0.1.60 or later. The save editor does not edit IE1 saves yet. |
| **Inazuma Eleven 2: Firestorm, Blizzard** | European (`BEEP`, `BEBP`) | 🧪 Recognised and kept; playable once the game kit builds the European version. Editors read only. |
| **Inazuma Eleven** | European, Italian (`YEEP`, `YEEI`) | 🧪 Recognised and kept; playable once the game kit builds each region. Editors read only. |
| **Inazuma Eleven** | Japanese (`YEEJ`) | ⛔ Recognised, not supported yet: the launcher says so and does not keep it. |
| Other *Inazuma Eleven* games | | 🔜 Later |

| System | State |
| --- | --- |
| **Windows 10 / 11** | ✅ Installer, portable single file, portable archive |
| **Linux** | 🧪 AppImage and archive (not tried by many players yet) |
| **macOS** | 🔜 Later |

Found a bug? [Report it](https://github.com/NassCT/ie-recomp/issues/new) with what you were doing and, if you can, a screenshot, or tell us on [Discord](https://discord.gg/f9UvJyygQt).

## How it works

The DS game is **statically recompiled**: each of its functions is translated once from ARM code to C++, then compiled on your PC by the launcher. The parts of the DS the game talks to (the screens, 2D and 3D, sound, touch screen, saves) are rebuilt in the engine, which adds what a DS cannot do: high resolution, filters, mods.

**The game is never downloaded.** It is built on your PC, from your cartridge. This repository holds no ROM and no save; the game's stills, icons and music shown in the launcher are read from your own cartridge. The engine is a separate project; its compiled **game kit** (the translator, the runtime, no game data) is published in this repository's releases.

## Languages

The launcher is in **English**, **French**, **Italian** and **Japanese**: every language of a supported cartridge is a full language of the project. At first start it takes your system's language when it is one of these, else English; Settings › Language changes it (and the game's pause menu; Italian and Japanese come to it with the next game kit, older kits show English). The game's own text stays in your cartridge's language; translation mods change it. The Italian and Japanese translations are new: corrections from native speakers are welcome (an issue or a pull request).

Anyone can add a language to the launcher, without programming: copy `src/i18n/locales/en.json`, translate it and check it with `npm run check-i18n` ([how to](docs/adding-a-language.md)). German and Spanish are the next candidates; they have no catalog yet.

## Building from source

The launcher uses [Tauri 2](https://tauri.app) (Rust) with React and TypeScript. You need [Node.js](https://nodejs.org) 20 or later and [Rust](https://rustup.rs); on Linux, Tauri's libraries too (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev                  # the launcher window, in development
npm run dev                        # only the interface, in the browser, with sample data (http://localhost:1420)
npm test                           # translations and TypeScript types
cd src-tauri && cargo test --lib   # the Rust side (saves, preparation, updates, music…)
npm run build                      # the production interface (dist/)
npm run tauri build                # the full application (and its installer on Windows)
```

`IE_RECOMP_DIR=<folder>` keeps everything in one folder; `IE_RECOMP_DEV_KIT=<kit .zip or folder>` tests a game kit you built. The folders, the variables, the release workflow and the layout of the code: [docs/development.md](docs/development.md). Contributing: [CONTRIBUTING.md](CONTRIBUTING.md).

## Help

[Player guide](docs/player-guide.md) ([français](docs/player-guide.fr.md), [italiano](docs/player-guide.it.md), [日本語](docs/player-guide.ja.md)) · [FAQ](docs/faq.md) ([français](docs/faq.fr.md), [italiano](docs/faq.it.md), [日本語](docs/faq.ja.md)) · [Controls](docs/player-guide.md#controls) · [Troubleshooting](docs/player-guide.md#troubleshooting) · [Add a language](docs/adding-a-language.md) · [Development](docs/development.md) · [Report a bug](https://github.com/NassCT/ie-recomp/issues/new) · [Discord](https://discord.gg/f9UvJyygQt)

<details>
<summary><b>Where your files are</b></summary>

Your data is kept apart from the launcher, so a reinstall loses none of it.

| What | Windows | Linux |
|---|---|---|
| settings, `saves/`, `mods/`, `backups/`, `logs/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| screenshots | `Pictures\IE Recomp` | `~/Pictures/IE Recomp` |
| the copied cartridge, the kit, the prepared game | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

Settings › Folders opens each of them. Installed by Quiver Launcher or RecompLauncher, everything is in that catalog's data folder for the game (`recompdata`), and its kit is the one in the archive.

To uninstall (installer): Windows Settings, Apps, "Inazuma Eleven Recomp", Uninstall. A portable copy: delete its file. Your saves, settings and screenshots stay.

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

## License

The launcher's code is under the [MIT License](LICENSE). *Inazuma Eleven* belongs to LEVEL-5 Inc.; the game's pictures, icons and music shown by the launcher are read from the player's own cartridge, and the fire and ice backgrounds in `src/assets/backgrounds/` show LEVEL-5's characters and logo: none of these are covered by this licence.

<sub>*Inazuma Eleven* is a series by LEVEL-5. IE Recomp is an unofficial fan project, not affiliated with LEVEL-5 or Nintendo. It provides no game data: you need your own cartridge.</sub>
