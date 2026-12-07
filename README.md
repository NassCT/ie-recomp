# Inazuma Eleven Recomp: the launcher

The launcher of **Inazuma Eleven Recomp** (IE Recomp), the PC port of the *Inazuma Eleven* series (for now *Inazuma Eleven 2*). It is made with [Tauri 2](https://tauri.app) (Rust) and React + TypeScript.

> ⚠️ **No game data in this repository**: no ROM (`.nds`), no save (`.sav`), no extracted image. The illustrations are read from **the player's** cartridge, on their PC. Never force one of these files with `git add -f`.

## Install and play

1. **Download the installer**: [ie-recomp-setup.exe](https://github.com/NassCT/ie-recomp-launcher/releases/latest/download/ie-recomp-setup.exe) (Windows 10 and 11).
2. **Run it.** Windows may show "Windows protected your PC", because the file is not signed: click "More info", then "Run anyway". You do not need to be an administrator.
3. **Open Inazuma Eleven Recomp** from the Start menu (type "Inazuma" in the Windows search) or the desktop shortcut. At first launch, it downloads the game kit (a few MB).
4. **Give your cartridge** of the French *Inazuma Eleven 2* (the `.nds` file): drag it onto the window or click "Choose the cartridge". The launcher checks it, keeps a copy and builds the game for your PC, in a few minutes. Your original file does not move.
5. **Play**: "New game", or import a save.

The game is never downloaded: it is built on your PC from your cartridge. This repository provides no ROM and no game file.

Controls, settings, troubleshooting and credits: the [player guide](docs/player-guide.md) ([en français](docs/player-guide.fr.md)).

### Updates

When a new version is ready, the **Update** button lights up (at the top, and in Settings, Updates). One click is enough:
- **the launcher**: the installer runs on its own, then the launcher restarts;
- **the game** (the kit): it is downloaded, then the game is rebuilt from your cartridge.

Each downloaded file is checked (SHA-256 checksum) before it is installed. No account is needed.

### Uninstall

Windows Settings, Apps, "Inazuma Eleven Recomp", Uninstall. Your saves, settings and screenshots stay on your PC (see below).

### Where your files are

The player's data is kept apart from the launcher, so that a reinstall loses none of it:

| What | Windows | Linux |
|---|---|---|
| settings (`ie2.ini`, `launcher.json`), `saves/`, `mods/`, `backups/` | `%APPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |
| screenshots | `Pictures\IE Recomp` | `~/Pictures/IE Recomp` |
| the copied cartridge (`cartridge/`), the kit (`kit/`), the prepared game (`game/`) | `%LOCALAPPDATA%\IE Recomp` | `~/.local/share/ie-recomp` |

The launcher itself is installed in `%LOCALAPPDATA%\Inazuma Eleven Recomp`. Before each game, a safety copy of the saves is made in `backups/`.

## How it is made

The launcher uses [Tauri 2](https://tauri.app) (Rust) and React + TypeScript. The game engine (the translator of the cartridge's code and the runtime) is a separate project, still private; this repository publishes its compiled **kit** in its releases.

The releases of this repository:
- `launcher-vX.Y.Z`: `ie-recomp-setup.exe` (the installer), `ie-recomp-windows.exe` (the launcher alone) and `sha256sums.txt`;
- `game-vX.Y.Z`: the game kit for Windows and Linux, and `sha256sums.txt`.

To publish the launcher, change the version in `src-tauri/Cargo.toml` (the only source of the number) and push to `main`: `.github/workflows/version.yml` builds the installer on GitHub and publishes it if that version does not exist yet.

## Run in development

You need [Node.js](https://nodejs.org) 20 or later and [Rust](https://rustup.rs). On Linux, you also need Tauri's libraries (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev     # the real launcher window
npm run dev           # only the interface, in the browser (http://localhost:1420)
IE_RECOMP_DIR=/path/to/game npm run tauri dev   # everything in a single folder (game, saves, mods)
IE_SDK_DIR=/path/to/kit npm run tauri dev       # your own kit, instead of the downloaded one
```

In the browser, the address picks the screen: `#saves`, `#achievements`, `#home/lang`, `#home/news`, `#settings/controls`…; `?empty` shows the screens without data, `?prep=cartridge|compile|error|kit` the preparation, `?update=1` updates.

Illustrations: without an image, the launcher shows a neutral gradient. To see real illustrations in development, put your own images extracted from **your** cartridge in `public/art/` (`a05.png`, `a18.png`…). This folder is ignored by Git.

## Check

```bash
npm test              # translations + TypeScript types
cd src-tauri && cargo test --lib   # saves, preparation, updates (files made by the tests)
npm run build         # production interface (dist/)
npm run tauri build   # full application and its installer (NSIS on Windows)
```

## Layout

| Folder | Contents |
|---|---|
| `src/styles/app.css` | All the style, with the design rules at the top of the file |
| `src/icons/` | The icons, drawn for the project |
| `src/components/` | Top bar, tabs, footer, menus, building blocks (`ui.tsx`) |
| `src/pages/` | One page per tab |
| `src/i18n/` | The translations: one JSON file per language in `locales/` |
| `src/data/` | The data types, access to the Rust side and the browser examples |
| `src-tauri/` | The Rust side: folders, saves, game preparation (`prepare.rs`), updates (`updates.rs`) |
| `scripts/check-i18n.mjs` | The translation check |

## Translate the launcher

Anyone can add their language, without knowing how to program: see [docs/adding-a-language.md](docs/adding-a-language.md).

## Fonts

Kanit and Barlow Semi Condensed, under the free SIL OFL 1.1 licence (`src/assets/fonts/`).
