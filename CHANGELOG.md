# Changelog: Inazuma Eleven Recomp launcher

All notable changes to the launcher. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions: [SemVer](https://semver.org/).

## [Unreleased]

### Added
- **Fire Storm and Blizzard, what really differs** (roadmap 2.3.e): the (i) beside the game's name lists, for Inazuma Eleven 2, each version's own recruits (Prominence's or Diamond Dust's members), shop special moves (Twin Boost F or Double Tornado, « Tornade puissance 2 » or « Tornade double » in French), opponents (Prominence or Diamond Dust, then Chaos with both versions linked) and kits; the story's differences (Nelly or Silvia, who joins, the two surprise recruits) stay hidden behind a « Show spoilers » button (`GameInfo`, `games.about.*`, in the four languages).
- **Vsync in Settings › Display** (roadmap 1.7.c-16, the engine's `[video] vsync = auto | on | off`, default auto): Auto shows each frame in step with screens at about 60 Hz, so the picture no longer judders or tears while it scrolls in full screen; On does it on every screen; Off keeps the DS's own pace.
- **Inazuma Eleven as a preview in the catalogs** (roadmap 6.1, the owner's choice): `recomplauncher.json` names it « Inazuma Eleven (Preview) », since its story is not yet playable to the end; the two Inazuma Eleven 2 versions keep their names, all in the one catalog entry « Inazuma Eleven Recomp ».
- **One « Widescreen » setting** (roadmap 1.7.c-15, the engine's `[video] widescreen = off | 16:9 | 21:9`): Settings › Display gives Off, 16:9 or 21:9, which widens the window and the 3D at once, as the pause menu now does; « Screen layout » (Hybrid, Stacked, Side by side, Single screen) shows only when it is off. An older file's `layout = wide` reads as 16:9 and `ultrawide` as 21:9 with the hybrid layout, and is written the new way at the next change, so the game does not read it again as widescreen (`game_settings.rs`, `old_wide`). The player guide says so in the four languages.
- **Controller stylus in Settings › Controls** (roadmap 2.4.a): the engine's gamepad stylus is set in the launcher too: « Touch (hold) » and « Touch (tap) » join the bindings (left and right stick clicks by default) and a « Touch screen with a controller » group picks the cursor stick (right, left, off), its speed (1 to 10) and its acceleration (`[gamepad] cursor_stick`, `cursor_speed`, `cursor_acceleration`).
- **Settings › Display again, with plain words** (roadmap 2.3.e): the pause menu's Display settings are back in the launcher, in the same order, names and explanations (`game_settings.rs` accepts and checks the `[video]` keys again: layout, swap, widescreen 3D, small screens' side, window size, pixel-perfect scaling, 3D resolution, filter, 60 fps, texture smoothing, renderer, anti-aliasing, FSR 1). They are used at the next start; the pause menu still changes them at once. Every option has one plain sentence under it, in the four languages, and unclear names became plain ones: « Image scaling » is « Screen filter » (Pixels, Soft, Sharp, LCD), « Graphics API » is « Renderer », « 3D anti-aliasing » is « Edge smoothing (anti-aliasing) », « 3D upscaling » is « Upscaling (FSR 1) », « Smoother 3D (60 fps) » is « 3D at 60 fps », « Smooth textures » is « Texture smoothing », « Whole-number scaling » is « Pixel-perfect scaling ». The **3D resolution** is named after the screen height it reaches (the engine draws 192 lines per screen times the multiple): DS original (×1), 360p, 480p, 720p (×4), 1080p (×6), 1440p (×8), Near 4K (×10, 1920 lines: a true 4K screen would need ×12, above the engine's ×10), with the ×N in small text beside the name (`src/lib/scale.ts`). The port's shortcuts in Settings › Controls (fast-forward, Auto-A, rewind, quick save and load, pause, report a problem) also say in a sentence what they do.
- **Game switcher: Inazuma Eleven first, then Fire | Ice** (`Menus.tsx`, `FireIce.tsx`): the game menu lists Inazuma Eleven, then Inazuma Eleven 2 with each region's two versions side by side in one card (« Tempête de Feu | Tempête de Glace », « Firestorm | Blizzard »). The version played is lit in fire or ice; choosing the other one slides the glow across while embers rise and turn into snowflakes (or flakes melt into embers), in 0.65 s, then switches; with « reduce motion » set in the system, it switches at once.
- **What the game is**: an (i) beside the game's name on the home page opens a few lines in every language: Inazuma Eleven (the first season, up to the national tournament) or Inazuma Eleven 2 (the sequel, the aliens of Alius Academy), and for Inazuma Eleven 2 what differs between Fire Storm and Blizzard (version-exclusive players, teams and special moves; Prominence or Diamond Dust to beat; on the DS, players obtained by trading with the other version).
- **The language of each cartridge**: beside the region badge, the language of the cartridge's text in that language (« Firestorm · EU · English », « Tempête de Feu · FR · Français », « Inazuma Eleven · IT · Italiano »), in the game menu, on the home page, in the search, on the first-run and « waits for its game kit » screens, and in the « not supported yet » message (`cartridge.notSupported` gains `{language}`). It comes from the kit's `dumps.json` (`languages`), else the built-in table (`Version::languages`). The first run lists the cartridges the launcher takes, with region and language; the Japanese *Inazuma Eleven* is shown greyed in the game menu with « Not supported yet » (`versions` now returns every version with `supported` and `languages`). The README tables list every cartridge with its region and language, in the four languages.
- **Every supported cartridge and its region** (roadmap 4.2.b): the launcher recognises the European *Inazuma Eleven 2: Firestorm* and *Blizzard* (`BEEP`, `BEBP`) and the European and Italian *Inazuma Eleven* (`YEEP`, `YEEI`) beside the French cartridges (size and SHA-1 of each dump, `cartridge::KNOWN`). Each region is its own version with its own stem (`ie2firestorm-en`, `ie2blizzard-en`, `ie1en`, `ie1it`: the engine's names), files and engine game (`ie2en`, `ie1en`, `ie1it`), prepared side by side. The table is built in (`cartridge::BUILTIN`) and the game kit can change or extend it (`game.txt` `versions=`, `games/<game>/dumps.json` with `region` and `title`), so a new region needs no launcher update when the kit brings it. A recognised cartridge whose region the kit does not build yet is kept and waits for its kit (« Cartridge kept · waits for its game kit » in the game menu, a page that says so in place of the preparation). Saves are grouped by layout: a game's European and Italian cartridges read one another's saves (`Version::saves`). The Japanese *Inazuma Eleven* (`YEEJ`) is recognised but not supported yet: its dump is known (`Known::supported` false), the launcher refuses it with « recognised, but not supported yet » (`cartridge.notSupported`, and a `wrong-input` line on the command line) and does not offer it; a kit whose dumps.json lists it as supported turns it on (`cartridge::supported`).
- **Italian and Japanese** (roadmap 4.2.b): every language of a supported cartridge is a full language of the project. `src/i18n/locales/it.json` and `ja.json` cover every key, with release notes (`src/i18n/notes/it.md`, `ja.md`), the README (`docs/lang/README.it.md`, `README.ja.md`), the player guide and the FAQ; corrections from native speakers are welcome. At first start the launcher takes the first system language (`navigator.languages`) that is a full language (`fullLanguages`: en, fr, it, ja), else English. The game's pause menu follows in the four languages (`gameLanguages`, `ui.language` accepts `it` and `ja`; an engine without them shows English). German and Spanish are documented as the next languages (`docs/adding-a-language.md`), with no catalog yet.
- **Region everywhere**: a small FR / EU / IT / JP badge beside the game's name in the title bar and game menu, on the home page, in the Saves (each save's cartridge), Gallery (filter by version and region), Mods (which versions a mod fits), Music (the cartridge a track is read from) tabs, in Settings, in the search (which lists the games and switches to one) and in Discord's status. Names follow the region: « Tempête de Feu » for `BEEF`, « Firestorm » for `BEEP`, « イナズマイレブン » for `YEEJ`.
- **Editors only where the layout is checked**: the save editor and the editor open only the versions whose save and table layout is verified (`Version::editor`, the French cartridges today); for the others the save editor shows the save read only with a note and refuses to write (`saveEdit.regionNotChecked`), and the editor says it does not know this region yet (`editor.regionNotChecked`).
- **Game catalogs: every region**: `recomplauncher.json` lists every cartridge of each game with its CRC32 and size; `--ie2firestorm`, `--ie2blizzard` and `--ie1` take the game's cartridge of any known region (the header picks the version), and each version also has its own option (`--ie2firestorm-en`, `--ie2blizzard-en`, `--ie1en`, `--ie1it`, `--ie1jp`; `--game=<stem>` plays it). `--dry-run` checks each cartridge's SHA-1 and says which game of the kit would build it; a region the kit does not build stops `--prepare` with a clear message (exit code 1).
- **Inazuma Eleven 1 in the music player** (roadmap 2.3.e): when IE1's cartridge was given, the music menu also lists and plays its title theme, opening and ending credits (`data_iz/sound/fr/TITLE.SAD`, `op00.SAD`, `bg_end.SAD`, the same Procyon ADPCM streams as IE2's), decoded from IE1's own cartridge copy. The queue is grouped by game under each game's name (« Inazuma Eleven 2 », « Inazuma Eleven ») and the track playing says its game; IE2's tracks keep their ids (`TITLE`), IE1's are `ie1:TITLE` (`music::GAMES`, `track_id`, `parse_id`; WAV `ie1-TITLE.wav`). `music_list` and `music_track` read each game's cartridge (`game_cartridge`), whichever version is played.
- **Portable copies never update themselves** (roadmap 2.3.c): the single file (`IE-Recomp-Launcher-X.Y.Z-<System>-x64-Portable[.exe]`) and the catalogs' archive run by hand neither ask GitHub nor download anything; only the installer's copy keeps its updates. A copy is portable when its file name contains `-Portable` (or is one of the single file's names up to 0.1.27), when a `portable` or `portable.txt` file sits beside it, when it is the catalogs' archive (`recomplauncher.json` or `sdk/` beside it, or in the AppImage), or, on Windows, when no `uninstall.exe` from the installer sits beside it (`updates::portable`, `is_portable_exe`). Settings › Updates and What's new say « Portable version: updates are off » with a button to the releases page (`open_link("releases")`); `update_status` returns `portable` without any request, and the launcher and kit updates are refused (`updates.portable`), except the first kit download that prepares the game.
- **Save editor** (roadmap 2.3.d): a button of the Saves tab opens an editor of the IE2 save (`save_edit.rs`, `save_edit_read`, `save_edit_write`; `src/components/SaveEditor.tsx`) with the fields confirmed by the engine's `docs/modding/IE2-SAVE.md` only: prestige points (0x4D4, copied to the summary) and friendship points (0x4D8), both checked in the game's menu (« Motivation », « Amitié »); item counts (0 to 99, names and kinds from the cartridge's `item.dat`, story items and keys shown but not changed, items added from the list); players' levels (1 to 99; the experience is set to the first point of the level on the player's curve, `lvup_exp.dat` row given by `unitbase.dat` 0x40, and the summary's team level computed again). Every value is checked before anything is written, the three CRC32 are computed again, a save with wrong checksums is refused; a safety copy goes to `backups/` first and « Restore previous version » puts it back. Refused while the game runs; Inazuma Eleven 1 saves are greyed with a note. Without the prepared cartridge only the money can be changed.
- **Game catalogs** (roadmap 2.7.b and 6.1): the launcher can be installed by Quiver Launcher and RecompLauncher. One program does it all (`src-tauri/src/cli.rs`): `--prepare` builds the game from the player's cartridge without a window, exactly like the first launch, and prints the catalogs' `progress`, `wrong-input` and error lines (exit codes 0, 1, 2, 3); `--play` starts the chosen version (`--game=ie2firestorm|ie2blizzard|ie1`) and returns its exit code; a cartridge may be zipped. `recomplauncher.json` (at the root of the repository and of every archive) declares the three games, their cartridges (game codes and the CRC32 of the French dumps) and these steps; it validates against the official schema.
- **Managed by a catalog** (`src-tauri/src/catalog.rs`): with `RECOMPLAUNCHER=1`, `RECOMPLAUNCHER_DATA` or `--data`, no self-update, no kit download (the kit in the archive is used), and everything (settings, saves, mods, screenshots, logs, the cartridge copy, the built game, the web view's data) in the catalog's data folder. Settings › Updates says « Managed by RecompLauncher » (or by your game launcher).
- **Portable archives and Linux**: each launcher release also has `IE-Recomp-X.Y.Z-Windows-x64.zip` (the launcher, the latest game kit, `recomplauncher.json`) and, from a new Linux job on Ubuntu 22.04, `IE-Recomp-X.Y.Z-Linux-x64.AppImage` and the same folder as `IE-Recomp-X.Y.Z-Linux-x64.tar.xz` (`scripts/catalog-package.sh`). The installer and the single file stay, for older launchers' updates.
- **README: How to play**: where to get it (GitHub releases, Quiver Launcher, RecompLauncher), the cartridge you need and the steps; a 512×512 icon for the catalogs (`packaging/icon-512.png`).
- **Game controls in the launcher** (roadmap 2.4.a): Settings › Controls shows an open DS Lite-style console drawn for the project (`src/assets/console/ds.svg`, graphite, no logo); a slanted label beside each of its buttons, joined to it by a thin line, shows its key or controller button (the controller's own icons: Xbox, PlayStation or Nintendo, as chosen), and choosing a button or its label (it glows: cyan when chosen, yellow while waiting) waits for the new key or button (Esc cancels; a controller is read with the Gamepad API). Below, the button chosen with all its inputs (+ adds one, right click or Delete removes one) and the port's shortcuts (pause menu, fast-forward, auto A, rewind, quick save and load, slots, screenshot, fullscreen, pause, swap the screens, report a problem), a Keyboard / Controller switch and « Default controls ». The pause menu's rules: an input belongs to one action, so taking it from another swaps (or removes it there when added), with a message on the DS's bottom screen. It reads and writes the game's `[keyboard]` and `[gamepad]` (`game_settings.rs`, which now accepts and checks every binding key: SDL key names, controller buttons and axes), in every version's file of the game played (`ie2firestorm.ini` and `ie2blizzard.ini`, those that exist); the game's changes show the next time the page opens. Keys are bound by their **place** (`KeyboardEvent.code`, `keyboard.by_position = true` of engine 0.1.61) and named as the player's layout prints them (`navigator.keyboard.getLayoutMap()`); an older file's keys are placed with the layout in use and its old defaults read as the new ones.

- **New game in a new save file**: once saves exist, « New game » on the home page and in the Saves tab (and in the search) starts the game from the beginning in a new, free save file (`game::new_save`, as for the very first game), after a confirmation; the saves already there are not touched. The new save is chosen when the game closes.
- **Deleted saves can be put back**: the Saves tab (and the empty page when no save is left) lists the saves set aside in `saves/deleted/` and puts one back (`list_deleted_saves`, `restore_save`) with its name and achievements, under its first name when free, else a new one: never over another save.
- **Quick saves in the launcher**: the Saves tab lists the version's quick saves (`savestates/<stem>-slotN.state` and `savestates/mods-<hash>/`, one group per set of mods as the engine keeps them), with their picture (`.state.png`), date (read from the file's header), place (`.state.txt`) and size, a « Damaged » tag when the header is not the engine's, and deletes one or a whole set for good after a confirmation (`states.rs`, `list_states`, `delete_state`; not while the game runs).
- **Saves folder button** on the Saves tab, in place of the hint pointing to Settings.
- **Gallery: previous and next, filter, copy, put back**: in the large view, the arrows on its sides, ← → and LB / RB (or the tab keys) go to the previous and next screenshot, with « 3 / 8 » in its title; a filter by version (Fire Storm, Blizzard, Inazuma Eleven, other pictures; from the file's name, only when several are there); « Copy » (Space, X) puts the picture on the clipboard (`copy_shot`, decoded from its PNG or BMP with the `image` crate and handed to the system with `arboard`); « Deleted » lists the screenshots set aside in `.deleted/` and puts one back under its first name, never over another file (`list_deleted_shots`, `restore_shot`). Deleting in the large view moves on to the next picture. A page can now take left / right and LB / RB for itself (`side` in `lib/nav.ts`).
- **Mods: load order**: the enabled mods are numbered in their load order (`[mods] enabled`, which the engine applies in order: of two mods that replace the same file, the later one wins), and a mod's page moves it « Earlier » or « Later » (`move_mod`). Turning a mod on still puts it last.
- **Mods: conflicts**: when two enabled mods replace the same files (`files/…`, `overlays/…`, their `.bps` patches, `hd/textures/…`, `music/…`, read from the folder or the `.zip` as the engine does), both get a « Conflict » badge, and their page lists the files with which mod's version the game uses (`conflicts` of `list_mods`).
- **Mods: put back an uninstalled mod**: « Uninstalled » lists the mods kept in `mods/.deleted/` (uninstalled, or an older version replaced by an update) for the game played, and puts one back, turned off, under its first name or a free one (`list_deleted_mods`, `restore_mod`).
- **Launcher options** (Settings › Launcher): what the launcher does when the game starts (stay open, minimise and come back when the game closes, or close), and whether it looks for updates by itself at startup and every 30 minutes (on by default; off, only when asked from News or Settings › Updates). Kept in the launcher's `settings.json` (`launcher.onPlay`, `launcher.checkUpdates`; `launcher_settings`, `set_launcher_settings`).
- **Prepare the game again** (Settings › Launcher): after a confirmation, forgets the prepared game (its data pack is read again from the cartridge copy and its code rebuilt, as the first time); saves, mods and settings are not touched (`rebuild_game`; not while the game runs or is being prepared).
- **Logs folder button** in Settings › Folders, for the game's and the preparation's logs.
- **Credits and licences** (Settings › Credits): the project, the engine it started from, what the game uses (SDL 3, Dear ImGui, ds-decomp, FSR 1, SMAA) and what the launcher uses, with each licence; « See all » lists every Rust crate and npm package shipped. The list is `src/data/licenses.json`, made by `npm run licenses` (`scripts/licenses.mjs`, from `cargo metadata` for Windows and the production `node_modules`).

### Changed
- **Game menu: one entry per game again, the region from the cartridge** (roadmap 4.2.b, the owner's request): the menu no longer lists every region. It shows « Inazuma Eleven » and « Inazuma Eleven 2 » (Fire | Ice halves), each with the region and language badge of the cartridge given, or « Add » when none is (`Menus.tsx`, `src/lib/cartridges.ts`). « Add a cartridge » (per game, and the general one) opens a dialog that lists the compatible regions and languages of the game, greying those not supported yet (Japanese *Inazuma Eleven*), then takes any cartridge: the Rust side recognises it (SHA-1, game code) and files it under its own version; it now reports the version recognised (`detected` step of `prepare.rs`, « Cartridge recognised » on the command line), and the preparation screen says so, with a note when it is not the half or game it was added from (a Firestorm EU dump chosen from Blizzard stays Firestorm EU). A game given in two regions keeps one entry with a compact switch of its regions (FR / EU·EN), in the menu and on the home page; the region in use is remembered per game. The search lists each game's region in use, its other regions to switch to and « Add a … cartridge »; the first run lists the cartridges taken game by game (`Cartridges.tsx`). Settings name the version whose settings file they change and read it again when another version is played. The browser preview has IE2 FR, IE1 FR and IE2's European Firestorm given; `?add[=ie2]` opens the dialog, `?prep=compile&detected=BEEP&asked=BEBF` shows the recognised-cartridge note.
- **3D resolution named by its size** (the owner's request, with the engine's pause menu): Settings › Display lists DS original (256 × 192) then 512 × 384 … 2560 × 1920, the multiple in small text, instead of 360p … 1440p and « Near 4K », which read as video heights; the help sentence says what DS original is (`src/lib/scale.ts`).
- **Button icons shared with the game**: the « Button icons » choice is also written to the game's settings (`[ui] button_icons`, every version's file) and drives the pause menu's icons; the launcher takes the game's value at startup, when the game closes and when Settings opens.
- **Tab keys by place**: the tab keys are the places of Q and E on a US keyboard (A and E on AZERTY), and the hint shows them as the layout prints them (« A E Onglets » on AZERTY). They no longer act with Ctrl, Alt or the Windows key held.
- **New default keys** (with engine 0.1.61): Z Q S D move (W A S D on QWERTY; the arrows too), A / E are L / R, W X C V are Y X B A, Enter is Start, Shift or Backspace is Select; auto A moves from C to F. The player guide gives both layouts.

## [0.1.30] - 2026-12-09

### Added
- **Keyboard and controller navigation**: the keys and buttons shown at the bottom of the screen now do what they say. The arrows (the D-pad or the left stick) move a yellow, slanted focus ring to the nearest button, Enter (A) presses it, Esc (B) closes what is open, Q / E (LB / RB) change tab. Each page has its own: Home and Saves, Enter (A) plays; Saves and Mods, up / down change the selected save or mod, Space (X) duplicates the save, Enter (A) turns the mod on or off; Achievements, up / down scroll, Space (X) changes the filter; Gallery, Enter (A) shows the screenshot large, Delete (Y) deletes it. Controllers are read with the browser's Gamepad API (`src/lib/nav.ts`). Hints for actions that did not exist (copy a screenshot, a mod's options) are gone; the keyboard's Y key is now Delete instead of Tab.
- **Editor: the opponent's level**: the Matches tab shows and changes the level of the opposing team (1 to 99; `games.dat` 0x03, checked in the game: a friendly match at 60 instead of 6 brings the opponents to level 60).
- **Editor: the field of a match**: the Matches tab changes the field a match is played on (`games.dat` 0x04, checked in the game: a friendly given another match's field is played on snow).
- **Editor: rule, music, pre-match talk, start half and VS screen of a match**: the Matches tab changes the rule (`games.dat` 0x0A, a quarter of the `gamerule.dat` record: only rules the game has, with the objective of the 4 against 4 ones), the half the match starts in (0x0C, 1 or 2), the "Raimon VS" screen before the kick-off (bit 0 of 0x10, the other bits kept), the music (0x12, sequence P<n> named after the game's music player) and the script of what is said before the kick-off (0x14), as the engine's `tools/ie2_data.py` does. The music and the script can only be those of a match of the game. All checked in the game on the friendly against the Services secrets.
- **Editor: the opponent keeps the players you recruited**: the Matches tab has a switch for `games.dat` 0x0D (IE1 and IE2). Off (0, story matches): the opposing players you already have in your team, and their other versions, are taken out of the opposing team. On (1, friendly matches and encounters): no filter. An `editor.json` without it keeps the cartridge's value.
- **Editor: recruitment prices**: a player's page shows the level it joins at and its cost in friendship points, by transfer (`HeadhuntData.dat`, checked in the game: Ursus at level 8 for 90 points, changed to 33 and 11 by a mod) and by the search by place (`ScoutData.dat`), and changes them. Players share these lines (`usearch.dat` 0x2C), which the page says.
- **Inazuma Eleven (IE1)**: the French cartridge (`YEEF`) is recognised by its SHA-1 (`config/ie1/dumps.json` of the engine) and kept as `cartridge/ie1.nds`, with its own data pack (`ie1.pak`, byte for byte the engine's), pictures, settings (`ie1.ini`), saves and mods. The game menu in the top bar now groups the versions by game: Inazuma Eleven 2 (Fire Storm, Blizzard) and Inazuma Eleven. A game kit says which versions it builds (`versions=` of `game.txt`): IE2's kit leaves IE1's code alone, and the home page says that IE1 waits for its own kit (`noGameKit`) while its editor already works. The game started is the version's own executable (`ie2`, `ie1`).
- **Editor for Inazuma Eleven**: with IE1 chosen, the editor reads and writes IE1's tables (the same records as IE2's: players, techniques, teams, matches, items, shops), with IE1's differences: `games.dat` in `data_iz/logic/fr/`, shop names in `ShopName.dat`, and a match's music in two bytes, P<n> (0x12) and a second sequence SR_<nnn> (0x13, none allowed): the Matches tab shows « P01 + SR_001 » and has a « Second sequence » list, with only values a match of the game has. There is no music player in IE1, so no music titles. Its mod is `mods/editor-ie1/` with `game = YEEF`, read back by the engine's `tools/ie1_data.py`. An `editor.json` without the new field keeps the cartridge's value.
- **A kit with several games**: a game kit may now hold IE2 and IE1 together (the engine's `dev` and `main` kits): `games=ie2fr,ie1` in its `game.txt`, whose `versions=` lists every version it builds (`BEEF`, `BEBF`, `YEEF`), and each game's own files (manifest, DS Protect list, icon, achievements) in `games/<game>/`. The version chosen says which game is built and started; each game keeps its own code modules (`modules/`, `modules-ie1/`), its own build stamp (`game.version`, `game-ie1.version`, so a new kit rebuilds both) and, next to the executables, its own achievements (`achievements/`, `achievements-ie1/`). A kit of one game works as before.
- **Gallery: large view and delete**: a double click (or Enter, A) shows a screenshot large; « Delete » (or Delete, Y) sets it aside in the screenshots folder's `.deleted` folder after a confirmation (`delete_shot`).

### Changed
- **Saves and mods by game**: IE1's saves (`INAZUMA_11`, the same summary as IE2's) are listed only under IE1, IE2's only under IE2. A mod shows and can be enabled only for its game: `game = YEEF` for IE1; a mod naming no game is IE2's (every mod made before). Installing a mod of the other game says so.
- **Each setting in one place**: the game's display, sound, fast-forward, rewind and achievement notification settings leave the launcher's Settings; they are in the game's pause menu, which already had all of them and applies them right away (the launcher's copies only took effect at the next start, and the two places could disagree). Settings › Controls says where they are. The Display and Sound sections, their search entries, the « Advanced settings » switch (`ui.video_advanced`) and the Reset button go with them. The launcher keeps what is its own: language and game text, button icons, safety copies, updates, folders, and Discord (Settings › About), which also governs the launcher's own presence. `game_settings.rs` only accepts `ui.language` and `ui.discord_presence`; the `game_settings_defaults` command is removed.

### Fixed
- **Mods: « Compatible » no longer adds « · FR »** to every mod, and the « Update » badge only shows when a newer version is known (nothing fills it yet: the browser examples no longer show it).
- **Achievements of Inazuma Eleven (IE1)**: IE1 has 22 achievements, IE2's minus « Story finished » (the engine's `config/ie1/achievements/achievements.json`, shipped in the kit as `achievements-ie1/`). The Achievements tab and the count on the Saves tab used IE2's 23 for every game: IE1 now shows its own 22 (`rulesFor` in `achievements.ts`).
- **Controller icons for an Xbox pad over Bluetooth**: it names itself « Xbox Wireless Controller », which was taken for a PlayStation pad (« Wireless Controller ») and showed PlayStation buttons.
- **Buttons that did nothing**: « Add a language… » in the language menu and « Options » on a mod's page are gone (a mod's options are in the game's pause menu, which the Mods page now says). The save button above the achievements opens the list of saves, like « Change » on the home page: the achievements shown are those of the chosen save.
- **Graphics settings texts**: anti-aliasing and 3D upscaling now say they work with Auto too (the game's Auto picks Direct3D 12 or Vulkan from kit 0.1.60 on; before, they stayed off with Auto).
- **Saves from other regions and versions**: a save made by a Spanish, European or other cartridge (game code `BEBS`, `BEEP`…) was imported but listed under no version, so it looked lost. Every IE2 save is now listed under both versions (checked in the game: a Fire Storm save continues its story in Blizzard), and a save made by another cartridge has a small tag, « Blizzard · ES », with its game code on hover.

## [0.1.29] - 2026-12-08

### Added
- **A background for each version**: the home page shows a fire artwork for Fire Storm and an ice one for Blizzard, made for the project. A picture of the player's own in `backgrounds/` still wins.
- **Inazuma Eleven 2 Blizzard (Tempête de Glace)**: the French Blizzard cartridge (`BEBF`) is recognised by its SHA-1 and prepared like Fire Storm's, into the same game (a newer game kit is needed, with `code_variants.tsv`: an older kit says so). The game menu in the top bar lists both versions: choose one to play it, or « Add a cartridge… » to give another. Each version has its own title, pictures (read from its cartridge, `art-ie2blizzard/`), saves (`saves/ie2blizzard.sav`; a save shows only under the version that made it), settings (`ie2blizzard.ini`) and enabled mods. The launcher remembers the version (`version` in `launcher.json`), and the Discord presence names it. Mods may list several versions (`game = BEEF, BEBF`), and the Mods page shows which. The editor's mod is made for both.
- **Music in the launcher**: the game's own music, read from your cartridge (nothing of the game ships with the launcher): the main theme, the opening and the ending credits. The Music button opens a player: play/pause, previous/next, shuffle, loop (whole queue, one track, none), volume, progress bar, and the queue: tick the tracks to play, select all or none, click one to play it. Everything is remembered; silent while the game runs. Field and match music (sequenced by the game) will come later.
- **Development kit** (for the project's developer, not for players): `IE_RECOMP_DEV_KIT=<kit .zip or unpacked kit folder>` makes the launcher install that kit when it differs from the installed one (size and date kept in `kit.dev`), rebuild the game as after a kit update, never download kit updates, and show a « Dev kit » badge in Settings › Updates and Settings › About. The launcher's own updates are unchanged. `scripts/dev.ps1` runs the launcher in development on Windows with such a kit, in the development launcher's own folders (below). See `docs/development.md`.
- **Development launcher in its own folders** (for the project's developer): with `IE_RECOMP_DEV_KIT` or `IE_RECOMP_DEV=1`, the launcher uses the same layout as the player's under « IE Recomp Dev »: `%APPDATA%\IE Recomp Dev` (settings, saves, mods, savestates, logs, safety copies), `%LOCALAPPDATA%\IE Recomp Dev` (cartridge copy, game, kit), `Pictures\IE Recomp Dev` (`ie-recomp-dev` on Linux). Its web view keeps its own data (`%LOCALAPPDATA%\IE Recomp Dev\webview`), so the language, music and gamepad choices no longer leak between the development and the installed launcher (the window is now created in code, `"create": false` in `tauri.conf.json`). `IE_RECOMP_DIR` still puts everything in one folder and wins. `scripts/dev.ps1` no longer sets `IE_RECOMP_DIR` (`-Dir` does). To reuse real saves, copy them from `%APPDATA%\IE Recomp\saves` to `%APPDATA%\IE Recomp Dev\saves`.
- **VS Code tasks** (`.vscode/tasks.json`, for the developer): « Kit: build on Windows » (pull and `tools/release.py` in `..\ie-recomp-engine`), « Launcher: dev (newest kit) », kit then launcher in sequence, the exe build, the built exe with the kit, and the tests. `scripts/dev.ps1` looks for the newest kit in `..\ie-recomp-engine\build\release`, `..\kits` or `..\ie2-recomp\build\release`.
- **Each version's cartridge icon**: the game menu and the top bar show each version's own icon, the one the DS menu shows, read from its cartridge (`icon.png` in `art-ie2firestorm/`, `art-ie2blizzard/`), as crisp pixel art in the skewed frame, instead of an ending still. Both rows of the game menu show their icon once their cartridge is given; otherwise the still stays. A cartridge prepared by an older launcher gets its icon at the next start, read in the background.
- **Your own home page background, per version**: a picture named after the version in the data folder's `backgrounds/` (`%APPDATA%\IE Recomp\backgrounds\ie2blizzard.webp`; `.png`, `.jpg` or `.webp`; `ie2firestorm` for Fire Storm) replaces the cartridge's still behind the home page. Local only: the launcher ships no picture. See the player guide.
- **Discord button in the top bar**, between Updates and Music: opens the IE Recomp server's invitation in the browser.

### Fixed
- **Wrong version's cartridge**: once one version is installed, the home page of the other version (chosen in the game menu) only takes that version's cartridge. A Fire Storm cartridge given for Blizzard, or the reverse, is refused before anything is copied, with a message naming both versions. « Add a cartridge… » in the game menu still takes either version.
- **« IE RECOMP » on one line**: the logo in the top bar no longer breaks onto two lines when the bar is full; the search box gives way instead.
- **Music**: the launcher read the music from the cartridge folder instead of the cartridge copy inside it.
- **Quick saves (savestates) and mods**: with the next game kit, each set of mods keeps its own quick-save slots, so turning mods on and off no longer overwrites or hides them, and they come back when the same mods are turned on again, whatever their order. The automatic copies (Settings › Backups) now include these slots too.

### Changed
- **Discord presence: buttons in the launcher, « Ask to Join » in the game**. Discord refuses custom buttons next to an invitation, so each side has one: in the launcher, « Discord » and « Get IE Recomp » (« Obtenir IE Recomp » in French), the second one to the latest release page rather than the installer, which Discord flags as a dangerous download; in the game, « Ask to Join » / « Invite to play » (a join secret), where multiplayer will be.
- **Old web view folder removed**: until 2026-12-06 the launcher's identifier was `fr.ie2recomp.launcher`; its leftover web view cache, `%LOCALAPPDATA%\fr.ie2recomp.launcher`, is removed at startup when it holds nothing but that cache (`EBWebView`). Anything else in it, and it stays; `logs/startup.log` says which. Not done by the development launcher.
- **File names after each version's English name**: Fire Storm's files are now `ie2firestorm.*` (settings `ie2firestorm.ini`, save `saves/ie2firestorm.sav`, savestates `ie2firestorm-slotN.state`, safety copies `backups/ie2firestorm/`, cartridge copy `cartridge/ie2firestorm.nds`, data pack `ie2firestorm.pak`, pictures `art-ie2firestorm/`), Blizzard's `ie2blizzard.*`. At startup the launcher renames the files of older versions (`ie2.*`, `art/`, `ie2glace.*`) once, in the normal folders and in an `IE_RECOMP_DIR` folder: nothing is deleted or overwritten (an old file whose new name is taken stays), the chosen save follows its file, and `logs/rename.log` lists what was done. The game executable keeps its name (`ie2`), old screenshots theirs. With a game kit older than these names, the launcher points the game at the new settings file (`NTR_CONFIG`). New Discord badges `assets/discord/ie2firestorm.png` and `ie2blizzard.png` (copies of `ie2.png`, kept for released games). See `docs/development.md`.
- **Code extraction without dsd**: the preparation takes the game's code out of your cartridge with the kit's own `ntr-recomp extract`, which also decrypts the game's anti-copy functions, when the kit carries `dsprot.tsv`. Older kits still use dsd. Same files, byte for byte.
- **New Discord invitation**: the README and the FAQ link to the rebuilt IE Recomp server (discord.gg/f9UvJyygQt); the old invitation no longer works.
- **Scrollbars in the launcher's style**: thin, rounded, cyan on hover, everywhere something scrolls, instead of the browser's white bar with arrows.
- **Settings › Updates › Check shows that it worked**: the button reads « Checking… » while it asks GitHub, then the line shows the time of the check. Before, it refreshed silently and looked like it did nothing.
- **Old file names no longer published**: a release has only the `IE-Recomp-Launcher-…` files. A launcher up to 0.1.27 cannot update by itself (it looks for the old names in the newest release): download the new one from the releases page.

## [0.1.28]

### Changed
- **Clearer release file names**: `IE-Recomp-Launcher-<version>-Windows-x64-Setup.exe`, `-Windows-x64-Portable.exe`, `-SHA256.txt` (and `-macOS.dmg`). The updater recognises them and the old names; this release also carries copies under the old names, so that launchers up to 0.1.27 can update. It also recognises a kit renamed `IE-Recomp-Game-Kit-<version>-<System>-x64.zip`. The README links to the latest release page (a versioned name cannot have a fixed download link).
- **No browser menu in the launcher**: right-click no longer opens the WebView menu (Back, Reload, Save as, Print), and the browser shortcuts (Ctrl+R, F5, Ctrl+P, Alt+Left, zoom, developer tools) do nothing. Text fields keep their cut, copy and paste menu.
- **README**: the download count badge is removed, and the download badge is now an image of this repository (`assets/badges/`): shields.io answered too slowly and GitHub showed a broken image.
- **The repository is renamed `ie-recomp`** (was `ie-recomp-launcher`): updates, the Discord logo, the links of the README and of Settings › About use the new name. GitHub redirects the old name, so launchers already installed keep finding updates.
- **README** (roadmap 6.3): a player-facing page with the logo, badges, install steps, features, status, screenshots of the launcher (sample data, no game images), help and credits; French version in `docs/lang/README.fr.md`; the developer sections moved to `docs/development.md`.
- **Contributing and Security** (roadmap 6.3): `CONTRIBUTING.md` (bugs, translations, code, no game data) and `SECURITY.md` (private reports through GitHub), shown as tabs next to the README.
- **README: Discord, donations, comparison, FAQ** (roadmap 6.3): Discord badge and links (server invite), donation badges (GitHub Sponsors, Buy Me a Coffee, Ko-fi, PayPal, Patreon, Stripe) ready for the maintainer's pages, a link bar (download, guide, FAQ, report a problem, support, Discord), a "Why IE Recomp" table (DS, emulator, IE Recomp) and an FAQ (`docs/faq.md`, `docs/faq.fr.md`).

## [0.1.27]

### Added
- **Notes of earlier versions** (roadmap 2.3.c): `update_status` gives each series a `history` (every published version, most recent first, `updates::history_of`), and the What's new window has an "Earlier versions" section (Game or Launcher, a version list, its notes). Releases are read 100 at a time instead of 50. Test: `versions_and_files`.

## [0.1.26]

### Added
- **Nicknames** (roadmap 4.3.b, 4.1.e): `Player.nickname` (`usearch.dat` 0x00, 15 bytes), editable in the Players tab when the player has a search record.

### Fixed
- **The player search kept the game's names** (4.3.b): `set_player` now writes the name (0x10, 23 bytes at most, which the name field then allows), the element (0x28) and the position (0x2D) to every `usearch.dat` record of the player's uid, and the mod carries `usearch.dat.bps`. Tests: `player_search`, `real_cartridge` (every player written back leaves `usearch.dat` as it was).

## [0.1.25]

### Added
- **All as the game** (roadmap 4.3.b): `resetAll` in `Editor.tsx` puts the game's copy of every record of the mod in the unsaved changes (Save then empties and turns off the mod).
- **Partners of the special techniques** (4.1.b): `Technique.partner_technique` / `partner_element` (`command.dat` 0x0B 0x0E or 0x0F, 0x0C), shown in the technique's details. Test: `real_cartridge` ("Tornade du dragon" needs "Tornade de feu"; "Feu glacé" an element).

## [0.1.24]

### Added
- **Formation on a field** (roadmap 4.1.c): `Data.formation_spots`, each formation's players read in `fmt.pkb` (11 blocks of 136 bytes: the role, 1 GK to 4 FW, then 16 points from 0 to 4 095; the first one is drawn); a `Pitch` (SVG) in the Teams tab. Test: `real_cartridge` ("4-4-2": 1, 4 × 2, 4 × 3, 2 × 4; the goalkeeper at 2 048, 3 985).

## [0.1.23]

### Added
- **Team kits in the editor** (roadmap 4.1.c): `Team.kit` (`team.pkb` 0x26, the first of the team's four records in `data_iz/logic/wearset.dat`; checked in the game by the engine's `test_kit_of_the_first_opponent`: the first match's opponent in Zeus's kits); `set_team` refuses a kit past `wearset.dat`. The Teams tab offers each team's kits by its name. Tests: `items_and_shops`, `real_cartridge` (Raimon 1, Zeus 37).

## [0.1.22]

### Added
- **Team equipment in the editor** (roadmap 4.1.c): `Team.equipment` (`team.pkb` 0x30, 0x32, 0x34: boots, boots and gloves, items of `item.dat`; `Option`, an `editor.json` of 0.1.21 keeps the game's), checked against the items; three selects in the Teams tab, the boots and the gloves of the game. Test: `real_cartridge` (Raimon: "Crampons Raimon" twice, "Gants Raimon").

## [0.1.21]

### Added
- **Items and shops in the editor** (roadmap 4.1.e, 4.3.b): `Item` (`data_iz/logic/fr/item.dat`, 48 bytes: kind 0x21, value 0x22, price 0x24; the name read only) and `Shop` (`shop.dat`, 32 item numbers a shop; names from the same line of `shopname.dat`), in `Data` and `Edits` (`serde(default)`). `set_shop` refuses an empty shop, more than 32 items or an item with no name. The mod writes `item.dat.bps` and `shop.dat.bps`. Items and Shops tabs in `Editor.tsx`. Tests: `items_and_shops`, `real_cartridge` (mineral water 25, Goal-Marché - Inazuma; every item and shop writes back unchanged; the mod read back by `tools/ie2_data.py export --mod`).

## [0.1.20]

### Added
- **Matches in the editor** (roadmap 4.1.d, 4.3.b): `Match` (`data_iz/logic/games.dat`, 48 bytes a match: the opponent's team number at 0x00, the match number at 0x2E), `Data.matches`/`game_matches`/`team_numbers` and `Edits.matches` (`serde(default)`: an `editor.json` of 0.1.19 reads); `set_match` accepts only a team number of `team.pkb` (0x20). The mod writes `files/data_iz/logic/games.dat.bps` (the table common to every language). A Matches tab in `Editor.tsx`. Tests: `matches`, `real_cartridge` (match 35 is number 37 against team 70, every match writes back unchanged, the mod read back by the engine's `tools/ie2_data.py export --mod` with Zeus).

## [0.1.19]

### Added
- **Formations in the editor** (roadmap 4.1.c, 4.3.b): `Team.formation` (`team.pkb` 0x22, `Option`: an `editor.json` of 0.1.18 keeps the game's) and `Data.formations`, the names of `data_iz/logic/fmt.pkb` (1 568 bytes each, full-width digits made plain: "4-4-2"); the Teams tab picks one among the real formations (the minigames' are hidden). `Technique.players` (`command.dat` 0x0A + 1) is shown for the techniques of two or three players. Tests: `read_tables`, `edit_and_keep_the_rest`, `real_cartridge` (42 formations, Raimon "4-4-2").

## [0.1.18]

### Added
- **Language of the game's text** (roadmap 4.2.b): a mod whose `mod.ini` says `type = translation` carries its `language` (`ModInfo.language`); Settings, Language lists them under "Game text" next to the cartridge's text (`gameText`, in the search too), and `set_translation` enables the one picked and turns the other translations off (`mods::set_translation`, test `one_translation_at_a_time`). The engine's `tools/ie2_text.py apply --language` writes these lines.

## [0.1.17]

### Added
- **Teams in the editor** (roadmap 4.3.b): `team.pkb` (name, captain, the 32 places: player uid and shirt number; the place byte and the byte not understood are kept) and `unitno.dat` (each player's uid, now in `Player`) read by `editor.rs`, written as `team.pkb.bps` in the editor mod; a Teams tab in `Editor.tsx`, the players picked by name from one shared list. Tests: `read_tables`, `edit_and_keep_the_rest`, `the_mod`; `real_cartridge` checks Royal Academy (Joseph King captain and in goal) and that every team writes back unchanged.

## [0.1.16]

### Added
- **Editor** (roadmap 4.3.b): a new tab, `src/pages/Editor.tsx`, over `src-tauri/src/editor.rs`. The players (`unitbase.dat`, `unitstat.dat`: names in the game's letters, position, element, sex, FP, TP, the 7 stats, the 4 special techniques and their levels) and the special techniques (`command.dat`: TP, power, element) are read from the copied cartridge (`cartridge/ie2.nds`, `art::rom_file`), with the formats of the engine's `docs/modding/IE2-DATA.md`. Saving writes the mod `mods/editor/`: BPS patches over the three tables (`files/data_iz/logic/fr/*.dat.bps`, a BPS encoder and reader in Rust), `editor.json` (the changed records, read back by the editor) and `mod.ini`; the mod is enabled, or turned off when no change is left. Records like the game's are dropped. Errors `editor.noCartridge`, `editor.notIe2`, `editor.badName`, `editor.badValue`. Tests: letters, reading, editing (the bytes not understood are kept), patches, the mod; `real_cartridge` (ignored, `IE_TEST_ROM`) reads Mark Evans, Axel Blaze and "Main céleste" and checks that every player writes back unchanged; its mod (`IE_TEST_EDITOR_OUT`) is read by the engine's `tools/ie2_data.py export --mod`.

## [0.1.15]

### Added
- **Smooth textures** (Settings, Display): the game's new `video.smooth_textures` (game 0.1.54), bilinear filtering of the 3D textures, off by default; in the reset list of the Display page and in the search.
- **Player guide** (roadmap 6.3): `docs/player-guide.md` and its French translation, linked from the README: keyboard and gamepad controls, saves and savestates, picture settings, Discord, mods, troubleshooting, how to report a bug, credits.
- **macOS preparation** (roadmap 2.7.c): the game is built with the system's compiler as on Linux, linked with `-Wl,-rpath,@executable_path` and without `-no-pie` (Apple silicon only makes position-independent programs), and the kit's `libSDL3*.dylib` are copied next to it. Without a C++ compiler (macOS without the Command Line Tools, Linux without g++), the preparation now says so (`prepare.compilerMissing`) instead of a failed compilation. `version.yml` builds and tests the launcher on a macOS runner (free: public repository) and keeps its disk image as an artifact; it joins the release only with the repository variable `MACOS_RELEASE`, once a macOS game kit exists. The macOS icon (`icon.icns`) is in the bundle's list.
- On macOS the launcher does not replace itself (`launcher_asset` is `None`: an app bundle is updated by downloading the new disk image); the test `versions_and_files` expects it, and now has a macOS kit in its sample release (it failed on the macOS runner).

## [0.1.14]

### Added
- **Mods that come with the game** (owner request): the kit's `mods/` (TexteHD) are copied into the player's `mods/` at startup and before each launch (`mods::sync_builtin`), enabled the first time the launcher sees them (`builtinModsSeen` in `launcher.json`, so a mod the player turns off stays off), marked "Comes with the game" and without the Uninstall button; `uninstall_mod` refuses them (`mods.builtin`). Test: `builtin_mods_copied_and_enabled_once`.

## [0.1.13]

### Added
- **Discord "Join" button, placeholder** (owner request): the presence has a party (the player alone, out of `PARTY_MAX` = 4) and a join secret, so friends see "Join". The launcher registers itself under `discord-<app id>` (Windows, current user) so Discord can open it, subscribes to `ACTIVITY_JOIN` and answers with a message (`discord.join`, event `discord-join`): no multiplayer yet. Discord's answers and events are now read as they come (`pending`: `PeekNamedPipe` on Windows, `windows-sys`). Test: the fake Discord also checks the subscription and a friend's click.

## [0.1.12]

### Added
- **Discord presence from the launcher** (owner request): `src-tauri/src/discord.rs` talks to the Discord app over its local IPC (named pipe on Windows, socket elsewhere), with the same application as the game: "In the launcher" (`discord.inLauncher`, sent by the interface in the player's language, command `discord_text`) and the launcher's logo. When the game starts the launcher closes its connection, which clears its presence, and the game shows its own; it comes back when the game exits. Follows `ui.discord_presence`. Tests: frame format, activity, and a fake Discord on a socket.

## [0.1.11]

### Added
- **Discord presence pictures** (owner request): `assets/discord/logo.png` (the launcher's logo, the presence's big picture) and `assets/discord/ie2.png` (our own badge for IE2, the small picture), served from this public repository; the game sends their URLs.

### Changed
- **Discord presence on by default** (`ui.discord_presence`), as the game now has its own Discord application (Inazuma Eleven Recomp).

## [0.1.10]

### Added
- **Illustrations read from the player's cartridge** (roadmap 2.3.e-4): the ending stills of the game (`data_iz/pic2d/ending/fr/eduNN.pac_`) become `art/aNN.png` in the local folder (256 × 192). `src-tauri/src/art.rs` reads the cartridge's file system (FNT, FAT), LZ10 and the game's 2D pictures (palette, map, 4/8 bpp tiles), and writes PNG (`png` crate); 3 tests, one with a real cartridge (`IE_TEST_ROM`). Read when the game is prepared, or at startup when an older launcher prepared it (event `art-ready`). The interface shows them through the asset protocol (command `art_dir`, `src/lib/art.tsx`); the gradients stay until then. Same pictures as the design mock-ups.

## [0.1.9]

### Added
- **Search, Ctrl K** (roadmap 2.3.e-5): `src/components/Search.tsx`, opened by the title bar's search box or Ctrl K (Esc or a click outside closes). Items: actions (play, updates, import a save, install a mod, open the screenshots or data folder), pages, every setting (`searchableSettings` in `Settings.tsx`; opens its page), saves, mods, languages. Every word must match, accents and capitals ignored; labels that start with the query come first. Settings takes an `open` page.

### Changed
- No French left outside the translations: CSS section comments, the old `langue` and `icones-boutons` storage keys and the `<exe>.ancien` cleanup are gone.

## [0.1.8]

### Added
- **The Settings pages change the game** (roadmap 2.3.e): a fixed list of `ie2.ini` keys with the values the game accepts and its defaults (`src-tauri/src/game_settings.rs`, 2 tests): `video.*` (full screen, wide layout and side, window scale, 3D resolution, interpolated frames, filter, anti-aliasing, FSR 1, graphics API, integer scale), `audio.volume`, `game.fast_forward_speed`, `game.rewind`, `game.rewind_seconds`, `ui.language`, `ui.achievement_popups`, `ui.discord_presence`, `ui.video_advanced`. Commands `game_settings`, `set_game_settings`, `game_settings_defaults`; errors `settings.unknown`, `settings.badValue`. Pages Display (with Advanced settings), Sound (a slider drawn like the bars), Controls, Language, About; Reset puts the page's keys back to the defaults.
- Player notes in `src/i18n/notes/` for 0.1.8.

### Changed
- **The game's pause menu follows the launcher's language** (`setLanguage`, `gameLanguages` in `src/i18n/index.ts`).

### Removed
- Brightness, vertical sync, borderless and single-screen choices: the game has none of them.

## [0.1.7]

### Changed
- **Release notes in every language** (owner's request): the notes for the players live in `src/i18n/notes/en.md` and `fr.md` (one `## X.Y.Z` section per version, `- **Title**: sentence.`), no longer in this file. `scripts/release-notes.mjs` puts them in the GitHub release, one block per language after `<!-- lang:xx -->`; the What's new window shows the block of the launcher's language (`notesIn`, `notesOf` in `src/lib/updates.ts`), with the title of each entry in bold. `npm test` fails if the version in `Cargo.toml` has no notes in a language (`scripts/check-version-notes.mjs`, `scripts/notes-lib.mjs`).
- **The game kit tag is in English**: `game-vX.Y.Z` instead of `jeu-vX.Y.Z` (`updates.rs`).
- **The installer speaks English first** (`tauri.conf.json`, NSIS languages).

### Removed
- **The renaming of the old French folder names** (owner's request: no French outside the translations): `Paths::migrate_names` and the `.nom.json` fallback of the import are gone. Every install that started 0.1.4 or later has already been renamed.

### Fixed
- **Release notes on Windows**: the release script did not run on the Windows build machine (its "am I the main script" test compared a `file://` address with a Windows path), so 0.1.5 and 0.1.6 were published with no text. The script now always runs, the workflow checks that the text is not empty, and every push to `main` rewrites the text of each published version that differs from `src/i18n/notes/` (`.github/workflows/version.yml`).
- **The old "IE Recomp" install stays no more**: up to 0.1.1 the launcher was installed as "IE Recomp"; its Start menu entry, icon and app-list entry stayed after the move to "Inazuma Eleven Recomp". The installer now removes them after each install, and only the old program files, never the game, cartridge or downloads in the same folder (`src-tauri/windows/hooks.nsh`).

## [0.1.6] - 2026-12-06

### Changed
- **Error messages follow your language**: errors (a file that is not a mod, a cartridge for another game, a failed download…) are shown in English or in French like the rest of the launcher. Rust sends a code with its parameters (`src-tauri/src/error.rs`), the interface translates it (`src/lib/errors.ts`, `errors` in the translation files).
- **The whole launcher repository is in English**: code comments, README, this changelog and the guide for adding a language (`docs/adding-a-language.md`). French stays as a translation (`fr.json`).

## [0.1.5] - 2026-12-06

### Added
- **The launcher checks for updates on its own**: every 30 minutes, and when you come back to the window (at most once every 10 minutes). A single small request to GitHub each time.
- **The installed version's notes stay readable**: the What's new window shows them even when everything is up to date.

### Changed
- **English is the starting language**: French can be chosen in the Language menu, and the choice is kept. Key names (Enter, Esc…) follow the language. `en.json` is the reference for translations (`scripts/check-i18n.mjs`).
- **Window headers stand out from their content** (What's new, confirmations): a lighter, blurred background behind the title.
- **Release notes that say what changes**: they come from this changelog, the version's section (`scripts/release-notes.mjs`); `npm test` refuses a version without its section.

### Fixed
- **The game preparation keeps its progress when you change tab**: before, back on the home page, it started again from zero and said a preparation was already running.
- **The window can be moved from the whole top bar**, logo and texts included; a double-click maximises it.
- **The "R" of the logo is no longer cut off.**
- **The "Drop a mod here" area takes the full width** when there is no mod yet.

## [0.1.4] - 2026-12-06

### Added
- **Install and uninstall a mod from the launcher**: "Install a mod" button (a .zip), or a folder or .zip dragged onto the window; "Uninstall" asks for confirmation and keeps the mod in `mods/.deleted`. A message says what happened (installed, updated, uninstalled, or why it is not a mod).

### Changed
- **New icon**: the owner's ball and lightning bolt, in Windows (file, installer, taskbar, Start menu).

## [0.1.3] - 2026-12-06

### Changed
- **The code is in English** (owner's request): identifiers, files (`src/pages/Home.tsx`, `Saves.tsx`, `Achievements.tsx`, `Gallery.tsx`, `Settings.tsx`), tabs and addresses (`#home`, `#saves`, `#achievements`, `#gallery`, `#settings`, `?empty`, `?update=1`), translation keys (`home.*`, `saves.*`, `settings.*`, `update.*`…), steps exchanged with the Rust side. The texts shown do not change. The folders and files written by the launcher take English names: `copies/` → `backups/` (and `rapides/` → `states/`), `saves/supprimees/` → `saves/deleted/`, `mods/.supprimes/` → `mods/.deleted/`, `<save>.nom.json` → `<save>.label.json`, `jeu/` → `game/`, `cartouche/` → `cartridge/`, `telechargements/` → `downloads/`, `outils/` → `tools/`, `jeu.version` → `game.version`, `kit.nouveau`/`kit.ancien` → `kit.new`/`kit.old`, `<exe>.ancien` → `<exe>.old`. At launch, the old names are renamed automatically (nothing is renamed if the new one already exists). 1 test (`paths.rs`). The release tags (`jeu-vX.Y.Z`, `launcher-vX.Y.Z`) and the names of the published files do not change.

## [0.1.2] - 2026-12-06

### Fixed
- **The launcher update ran in a loop**: the launcher read its number from `Cargo.toml` (still at 0.1.0) while the published version came from `tauri.conf.json` (0.1.1). The number now has a single source, `src-tauri/Cargo.toml`; a test checks that `tauri.conf.json` has none.

### Changed
- **The launcher is called "Inazuma Eleven Recomp" in Windows** (Start menu, search, Apps, window title): typing "Inazuma" is enough to find it. It installs in `%LOCALAPPDATA%\Inazuma Eleven Recomp`; the player's data does not move.

## [0.1.1] - 2026-12-06

### Added
- **A real Windows installer** (`ie-recomp-setup.exe`, NSIS, no administrator rights): a Start menu entry, a desktop shortcut, a line in Windows "Apps" to uninstall. The launcher installs in `%LOCALAPPDATA%\IE Recomp`. The launcher update downloads the installer and runs it without questions (`/P /UPDATE /R`), then it restarts. The single file `ie-recomp-windows.exe` is still published, for 0.1.0 launchers.
- **The README for players**: install, play, update, uninstall, where the files are.

### Changed
- **The repository is called `ie-recomp-launcher` and it is public.** The launcher and the kit are published in its releases. The launcher publishes with the token GitHub gives each run, with no secret. The `ie-recomp-releases` repository no longer exists.
- **Publishing a version**: change the version in `src-tauri/tauri.conf.json` and push to `main`. `.github/workflows/version.yml` then publishes the launcher in `ie-recomp-releases` if that version is not there yet. There is no longer a tag to set.

## [0.1.0] - 2026-12-06

### Changed
- The project is called **IE Recomp** (decision record 0005): logo, window title, program name and identifier `fr.ierecomp.launcher`.
- The player's data is kept apart from the launcher (roadmap 2.3.g): settings, saves, mods and copies in `%APPDATA%\IE Recomp` (Linux: `~/.local/share/ie-recomp`), screenshots in `Pictures\IE Recomp`, cartridge and prepared game in `%LOCALAPPDATA%\IE Recomp` (`src-tauri/src/paths.rs`, `dirs` crate). The game is started from `game/` with `NTR_DATA_DIR` and `NTR_SHOTS_DIR`. `IE_RECOMP_DIR` replaces `IE2_ROOT` in development.
- Saves page: Rename, Copies, Export and Delete as icons (with a tooltip); the columns no longer overflow.

### Added
- Safety copies (roadmap 2.3.g, owner's request): a copy of the save before each game, in `backups/<save>/`, only if it changed. Space from 50 MB to 1 GB (100 MB by default) or unlimited: the oldest go first, the last 3 of each save always stay. Option to also copy the quick saves. Settings > Saves with a "space used / space given" bar. Copies button (clock) in the Saves page: the list of copies, Restore with confirmation (the current save is copied first). Launcher settings in `launcher.json`. 4 tests (`backups.rs`, `settings.rs`).
- Import an old installation (Settings > Folders): saves, mods, screenshots and settings copied from an old game folder, without erasing anything there or overwriting anything. 1 test (`migrate.rs`).
- Settings > Folders: the three folders, each with "Open".
- Game preparation in Rust (roadmap 2.3.e-6), without the old C++ launcher: the cartridge is recognised (code then checksum), copied into `cartridge/`, packed (`ie2.pak`, identical to the game's), extracted by `dsd`, recompiled, compiled on several cores and linked into `game/`. On Windows, the compiler is downloaded and checked (SHA-256) at first launch. A game built with another kit is rebuilt. Log in `logs/preparation.log`. Tested end to end with the real cartridge: 2 min 18 on 3 cores, the game starts (`cartridge.rs`, `prepare.rs`, 5 tests including 2 to run by hand).
- First launch (roadmap 2.3.e-6): the home page asks for the cartridge (dragged onto the window or chosen), then shows the preparation in four phases (read the cartridge, translate the code, build the game, assemble) with a bar, the number of files and cores, and Cancel. On failure: the message, Try again and the log. After a kit update, the game is rebuilt on its own. "Import an old installation" is offered from this first screen. If the cartridge copy is gone while there are saves: a "Cartridge not found" screen. Commands `readiness`, `prepare_game`, `cancel_prepare` (events `prepare-step`, `prepare-done`). Cartridge icon. Tested in the real window with a fresh folder: from the cartridge to the started game.
- New game: without a save, the home page offers "New game" (the game saves in `ie2.sav`, otherwise `ie2-1.sav`…); a file created by the game without ever being saved is reused. 1 test (`game.rs`).
- Updates (roadmap 2.3.c, decisions 0005 and 0006): the launcher is a single file, with no account or token. At first launch, it downloads the game kit from the public repository `NassCT/ie-recomp-releases` (tags `jeu-vX.Y.Z`) into `kit/` in the local folder. The What's new window shows the new versions of the game and of the launcher (`launcher-vX.Y.Z`) with their notes; "Update" downloads the kit (the game is then rebuilt on its own, the cartridge and the compiler stay) then the launcher, which replaces itself and restarts. Each file is checked by SHA-256 before use; a half-written kit is never used. Commands `update_status`, `update` (`updates.rs`, 3 tests, plus 1 to run by hand against GitHub). Automatic publishing of the Windows launcher on a vX.Y.Z tag (`.github/workflows/version.yml`, `RELEASES_TOKEN` secret). Settings > Updates: installed and ready versions, Check.

### Fixed
- The saves folder is called "saves" (the text gave it a translated name).
- "1 enabled": separate plurals for installed and enabled mods.
- Keyboard keys (Ctrl K, Enter, Esc…) in bold: Barlow Semi Condensed Bold added (SIL OFL).
- "Ctrl K" key: upright font (the `<i>` tag made it italic) and a 3 px radius like the rest.
- Home page card: the orange line goes under the outline.
- Top bar and footer: the coloured line exactly covers the thin line, with no offset.
- Chosen item: content pushed by only 2 to 3 px after the band, instead of 6 to 8 px (too much empty space).
- Chosen row (Mods): opaque outline, which goes over the yellow band instead of letting it overflow.
- Chosen item's notch redone like "Recent": a band stuck to the left edge, over the whole height, followed by a dark line; content pushed by the same amount.
- Chosen item's notch: moved away from the edge (6 px), more space at the top and bottom, and the content pushed to keep the same margin as an unchosen item; button width unchanged (roadmap 2.3.e-2).

### Fixed
- The chosen item's notch (yellow, or white on orange) is a bar placed inside the edge, with space at the top and bottom; row content starts further in, to keep the same margin as an unchosen row.

### Added
- Save names (roadmap 2.3.e-4, owner's request): a copy is called "… (Copy)", then "(Copy 2)", "(Copy 3)"…; the copy of a copy takes the next number instead of stacking "(Copy) (Copy)". "Rename" button (pencil): a free name of at most 40 characters, empty to go back to "PLAYER · Chapter N". The name is kept next to the save in `<name>-<n>.label.json`, never in the .sav (the game overwrites it and its checksum must stay right); it follows the save when set aside. In the list, a long name is cut with "…" but the copy number stays visible; the date moves under the name. The Q and E keys no longer change tab while typing.
- Install and uninstall a mod, Rust side (roadmap 2.3.e-4): same rules as the old launcher (folder or .zip with `mod.ini`, a mod for another game is refused, copy through a temporary folder, an older version of the same mod replaced and its place in the list kept); an uninstalled mod is set aside in `mods/.deleted/`. Buttons to come. 2 tests.
- Manage saves (roadmap 2.3.e-4): Import (the system's "Open" window, refuses a file that is not an IE2 save), Duplicate, Export ("Save as"), Delete with confirmation; "<name>-<n>.sav" names and achievements that follow, like the old launcher; a deleted save is kept in `saves/deleted/`. Confirmation window and result message in the bottom bar (`src/components/Dialogs.tsx`). Tauri `dialog` module. 2 tests.
- Empty screens (roadmap 2.3.e-5): a dotted frame like the drop area, with an icon, a title and a message (`Empty` in `src/components/ui.tsx`), for Home, Saves and Achievements without a save, the Gallery without a screenshot and Mods without a mod. In the browser, `?empty` in the address shows these screens.
- The Mods page shows the real mods (roadmap 2.3.e-4): folders and `.zip` files in `mods/` described by their `mod.ini` (also in the only folder of a .zip), the enabled ones first in their order; the switch rewrites `[mods] enabled` in `ie2.ini`; "Open the folder". Temporary screen without a mod. 2 tests (`src-tauri/src/mods.rs`).
- The Gallery shows the real screenshots (roadmap 2.3.e-4): PNG and BMP files in the game's `screenshots/` folder, most recent first, shown through the `asset:` protocol (limited to that folder); "Open the folder" opens the file explorer. The filter by save is removed: a screenshot is not tied to any save. Temporary screen without a screenshot. 2 tests (`src-tauri/src/shots.rs`).
- Start the game (roadmap 2.3.e-4): Continue and Play write the chosen save to `ie2.ini` (`[game] save`, the rest of the file does not change) and start `ie2` from the game folder, like the old launcher; "Playing" during the game, saves read again when it closes. At startup, the chosen save is the one in `ie2.ini`. Temporary message if the game does not start. 6 tests (`src-tauri/src/game.rs`).
- Controller button icons drawn for the project (`src/icons/Glyph.tsx`): Xbox, PlayStation, Nintendo and keyboard; "Button icons" setting in Settings > Controls (Auto picks from the connected controller, the keyboard without a controller).
- The real saves (roadmap 2.3.e-4): the Rust side reads the game's `saves/` folder (`src-tauri/src/saves.rs`, same format as the C++ port, 6 tests); Home, Saves, the "Change" menu and Achievements show them; the 23 achievements are computed from the chosen save (`src/data/achievements.ts`). Temporary screen when there is no save. Example `cargo run --example save_info -- <folder>`.
- Tauri 2 + React + TypeScript skeleton: borderless 1100 × 680 window, minimise / maximise / close buttons (roadmap 2.3.e-2).
- The approved design's style (`src/styles/app.css`) and the icons drawn for the project (`src/icons/`).
- The Home, Saves, Mods, Achievements, Gallery and Settings (Display) pages, the Game, Language and "Change save" menus, the What's new window, with example data.
- Translations with i18next: `fr.json` (reference) and `en.json`, plurals, variables, French as fallback; progress of each language in the Language menu; `npm run check-i18n`; guide [Adding a language](docs/adding-a-language.md) (roadmap 2.3.e-3).
- The illustrations come from `public/art/` (ignored by Git); without an image, a neutral gradient.
