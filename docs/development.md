# Development

How the launcher is made, how to run it and how to check it.

## How it is made

The launcher uses [Tauri 2](https://tauri.app) (Rust) and React + TypeScript. The game engine (the translator of the cartridge's code and the runtime) is a separate project, still private; this repository publishes its compiled **kit** in its releases.

The releases of this repository:
- `launcher-vX.Y.Z`: `IE-Recomp-Launcher-X.Y.Z-Windows-x64-Setup.exe` (the installer), `IE-Recomp-Launcher-X.Y.Z-Windows-x64-Portable.exe` (the launcher alone) and `IE-Recomp-Launcher-X.Y.Z-SHA256.txt`; launchers up to 0.1.27 looked for older names (`ie-recomp-setup.exe`, `ie-recomp-windows.exe`, `sha256sums.txt`) and must be downloaded again;
- `game-vX.Y.Z`: the game kit for Windows and Linux, and `sha256sums.txt`.

To publish the launcher, change the version in `src-tauri/Cargo.toml` (the only source of the number) and push to `main`: `.github/workflows/version.yml` builds the installer on GitHub and publishes it if that version does not exist yet.

## Run in development

You need [Node.js](https://nodejs.org) 20 or later and [Rust](https://rustup.rs). On Linux, you also need Tauri's libraries (`libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev`, `librsvg2-dev`).

```bash
npm install
npm run tauri dev     # the real launcher window
npm run dev           # only the interface, in the browser (http://localhost:1420)
IE_RECOMP_DIR=/path/to/game npm run tauri dev   # everything in a single folder (game, saves, mods)
IE_SDK_DIR=/path/to/kit npm run tauri dev       # a kit folder read in place, nothing else changes
IE_RECOMP_DEV_KIT=/path/to/ie-recomp-kit-0.1.58-windows.zip npm run tauri dev   # a dev kit (below), in the Dev folders
IE_RECOMP_DEV=1 npm run tauri dev                 # the development launcher's folders, published kits
```

### A kit you built: `IE_RECOMP_DEV_KIT`

To test a game kit before publishing it, build it with the game's `tools/release.py` and point `IE_RECOMP_DEV_KIT` at the `.zip` (or at an unpacked kit folder). At startup the launcher installs it into its `kit/` folder when it differs from the one installed (size and date of the `.zip`, or of every file of the folder, kept in `kit.dev` next to `kit/`), then rebuilds the game as after a kit update, even if the version number did not change. While the variable is set, it never downloads a kit from GitHub, and Settings › Updates and Settings › About show a **Dev kit** badge. The launcher's own updates are unchanged. Restart the launcher after rebuilding the kit.

`IE_SDK_DIR` is older and simpler: it reads a kit folder where it is, does not take a `.zip`, still offers the published kit updates, and only rebuilds the game when the version number changes. If both are set, `IE_SDK_DIR` wins.

### The development launcher's folders

With `IE_RECOMP_DEV_KIT` set, or `IE_RECOMP_DEV=1` (to work on the launcher with a published kit), the launcher runs as the **development launcher**: the same layout as the player's, under its own names, so it never touches the installed launcher's files.

| What | Player | Development launcher |
|---|---|---|
| settings, saves, mods, savestates, logs, safety copies | `%APPDATA%\IE Recomp` | `%APPDATA%\IE Recomp Dev` |
| cartridge copy, prepared game, kit | `%LOCALAPPDATA%\IE Recomp` | `%LOCALAPPDATA%\IE Recomp Dev` |
| screenshots | `Pictures\IE Recomp` | `Pictures\IE Recomp Dev` |
| web view data (the interface's language, music, gamepad in local storage) | `%LOCALAPPDATA%\fr.ierecomp.launcher` | `%LOCALAPPDATA%\IE Recomp Dev\webview` |

On Linux the folders are `~/.local/share/ie-recomp-dev` and `~/Pictures/IE Recomp Dev`; on macOS `~/Library/Application Support/IE Recomp Dev`. To play your real saves there, **copy** them (do not move them) from `%APPDATA%\IE Recomp\saves` to `%APPDATA%\IE Recomp Dev\saves`. `IE_RECOMP_DIR` still puts everything in one folder and wins over the rest (tests, a throwaway folder).

On Windows, `scripts/dev.ps1` sets `IE_RECOMP_DEV_KIT` (newest kit in `..\ie-recomp-engine\build\release`, `..\kits` or `..\ie2-recomp\build\release`) and `IE_RECOMP_DEV=1`, and runs `npm run tauri dev`; `-Kit <path>` picks the kit, `-Dir <folder>` puts everything in that single folder (`IE_RECOMP_DIR`), `-Built` runs the exe of `npm run tauri build` instead. Up to now the script used `%LOCALAPPDATA%\IE Recomp Dev` as a single folder: its saves, settings and mods are at the root of that folder; copy the saves to `%APPDATA%\IE Recomp Dev\saves`, and the game is prepared again in `game\`.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev.ps1 -Kit C:\kits\ie-recomp-kit-0.1.58-windows.zip
```

In the browser, the address picks the screen: `#saves`, `#achievements`, `#home/lang`, `#home/news`, `#settings/controls`…; `?empty` shows the screens without data, `?prep=cartridge|compile|error|kit` the preparation, `?update=1` updates, `?devkit=1` a development kit.

Illustrations: without an image, the launcher shows a neutral gradient. To see real illustrations in development, put your own images extracted from **your** cartridge in `public/art/` (`a05.png`, `a18.png`…). This folder is ignored by Git. The game menu's icons (each cartridge's DS menu icon, `icon.png` in `art-<stem>/`) are `public/art/icon-BEEF.png` and `icon-BEBF.png` there; without them, the stills stand in. The real-cartridge tests write them: `IE_TEST_ROM=…/your.nds IE_TEST_ICON_OUT=public/art/icon-BEEF.png cargo test --lib real_cartridge_icon -- --ignored` (from `src-tauri/`, with an absolute output path).

Home page background: `backgrounds/<stem>.png`, `.jpg` or `.webp` in the data folder (`%APPDATA%\IE Recomp\backgrounds\ie2blizzard.webp`; `%APPDATA%\IE Recomp Dev\backgrounds\` for the development launcher) replaces the version's still on the home page (lib.rs `background`). Nothing of it ships: the folder is the player's or the owner's, on their PC only. Read at startup and when the version changes.

## Player file names

Each version of IE2 names the player's files after its English name; the executable (`ie2`, `ie2.exe`) is shared by both and keeps its name:

| | Fire Storm (Tempête de Feu, `BEEF`) | Blizzard (Tempête de Glace, `BEBF`) |
|---|---|---|
| settings | `ie2firestorm.ini` | `ie2blizzard.ini` |
| game save | `saves/ie2firestorm.sav` (`ie2firestorm-1.sav`…) | `saves/ie2blizzard.sav` |
| savestates | `savestates/ie2firestorm-slotN.state`, `savestates/mods-*/…` | `savestates/ie2blizzard-slotN.state` |
| safety copies | `backups/ie2firestorm/` | `backups/ie2blizzard/` |
| cartridge copy, data pack | `cartridge/ie2firestorm.nds`, `game/ie2firestorm.pak` | `cartridge/ie2blizzard.nds`, `game/ie2blizzard.pak` |
| pictures (stills `aNN.png`, icon `icon.png`) | `art-ie2firestorm/` | `art-ie2blizzard/` |
| home page background (optional, yours) | `backgrounds/ie2firestorm.png\|.jpg\|.webp` | `backgrounds/ie2blizzard.png\|.jpg\|.webp` |
| screenshots | `ie2firestorm-<date>.png` | `ie2blizzard-<date>.png` |

Older launchers and games used `ie2.*` (and `art/`) and `ie2glace.*`. At each start, `src-tauri/src/rename.rs` renames what it finds under an old name, in the system folders or the `IE_RECOMP_DIR` folder: it never overwrites a file (an old file whose new name is taken stays as it is), never deletes one, makes `[game] save` follow a renamed save, and writes what it did to `logs/rename.log`. Old screenshots keep their names. The game itself, which can be started without the launcher, reads a file under its old name while the new one is missing. A kit whose game still reads `ie2.ini` (its `game.txt` has no `versions=` line) is given `NTR_CONFIG` pointing at the version's settings file.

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
| `scripts/licenses.mjs` | `npm run licenses`: rewrites `src/data/licenses.json` (Settings › Credits) from `cargo metadata` and `node_modules`; run it after changing a dependency |

## Translate the launcher

Anyone can add their language, without knowing how to program: see [docs/adding-a-language.md](adding-a-language.md).

## Fonts

Kanit and Barlow Semi Condensed, under the free SIL OFL 1.1 licence (`src/assets/fonts/`).
