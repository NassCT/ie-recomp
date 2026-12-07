# Development

How the launcher is made, how to run it and how to check it.

## How it is made

The launcher uses [Tauri 2](https://tauri.app) (Rust) and React + TypeScript. The game engine (the translator of the cartridge's code and the runtime) is a separate project, still private; this repository publishes its compiled **kit** in its releases.

The releases of this repository:
- `launcher-vX.Y.Z`: `IE-Recomp-Launcher-X.Y.Z-Windows-x64-Setup.exe` (the installer), `IE-Recomp-Launcher-X.Y.Z-Windows-x64-Portable.exe` (the launcher alone) and `IE-Recomp-Launcher-X.Y.Z-SHA256.txt`; release 0.1.28 alone also carries copies under the names of 0.1.27 and earlier (`ie-recomp-setup.exe`, `ie-recomp-windows.exe`, `sha256sums.txt`), which older launchers look for;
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

Anyone can add their language, without knowing how to program: see [docs/adding-a-language.md](adding-a-language.md).

## Fonts

Kanit and Barlow Semi Condensed, under the free SIL OFL 1.1 licence (`src/assets/fonts/`).
