# Player guide

How to play **Inazuma Eleven Recomp** once it is installed (installation: see the [README](../README.md#how-to-play)). Also in [French](player-guide.fr.md), [Italian](player-guide.it.md), [Japanese](player-guide.ja.md), [Spanish](player-guide.es.md) and [German](player-guide.de.md).

## Controls

Every key and button can be changed in the launcher (Settings › Controls: click a button of the drawn DS or 3DS, then press the key or controller button to give it) or in the game's pause menu (Controls page, which shows the same interactive DS / 3DS console diagram directly in-game). Both read and write the same file (`ie2firestorm.ini`, `ie2blizzard.ini`, `ie1.ini`, etc.); the launcher writes every version's file of the game. Esc cancels the wait; a key already used by another action moves to the new one (that action gets the replaced key). The **Button icons** choice (Auto, Xbox, PlayStation, Nintendo, Keyboard) also sets the pause menu's icons; Auto switches live to the last device you used.

### Keyboard

Keys are bound by their **place** on the keyboard: the table gives the letters of a French AZERTY keyboard; on a QWERTY keyboard the same places are W A S D, Q E and Z X C V. The launcher and the pause menu show the names of your own keyboard.

| DS | Key (AZERTY) | Same place on QWERTY |
|---|---|---|
| D-pad | Z Q S D, or the arrow keys | W A S D |
| A | V | V |
| B | C | C |
| X | X | X |
| Y | W | Z |
| L | A | Q |
| R | E | E |
| Start | Enter | Enter |
| Select | Shift (left or right) or Backspace | the same |

The **left mouse button** touches the bottom screen (the stylus).

| Shortcut | Key |
|---|---|
| Pause menu (settings, quick saves, achievements) | Escape |
| Pause without the menu (press twice quickly: freeze the picture) | P |
| Fast-forward (held / toggle) | Tab / F2 |
| Auto-A, to go through messages (held / toggle) | F / F3 |
| Rewind (held) | R |
| Quick save: save / load | F5 / F9 |
| Quick save: previous / next slot (1 to 5) | F6 / F7 |
| Screenshot | F12 |
| Fullscreen | F11 |
| Swap screens | F4 |

### Controller

The buttons follow their **position**, as on a Nintendo controller: DS A = right button, B = bottom, X = top, Y = left. L and R are the shoulder buttons, Start and Select the Start and Back buttons, the D-pad and the left stick move. The **right stick** moves a stylus cursor over the bottom screen (click the left stick to hold and drag, click the right stick for a short tap; stick, **Cursor speed** and acceleration can be changed in Settings › Controls). The **right trigger** fast-forwards (held), the **left trigger** rewinds (held), the Guide (Home) button opens the pause menu.

<!-- Hidden for now (`trialsOffered` in src/data/source.ts).
**Play with the buttons** (Settings › Controls, or the pause menu; on by default): the buttons do what the stylus does, matches included (move, pass, shoot). Off: as on the console, a match is played with the stylus or the mouse.
-->

## Regions

The game menu at the top shows one entry per game: *Inazuma Eleven*, *Inazuma Eleven 2* with Firestorm and Blizzard side by side, and *Inazuma Eleven 3* for Nintendo 3DS. Each entry shows the region and language of the cartridge you gave (`FR`, `EU · English`, `IT`, `ES`, `JP`…), recognised from the file itself. "Add a cartridge", at the bottom of the menu (choosing a version that has no cartridge yet does the same), lists the cartridges each game takes (19 retail dumps in total), then recognises the file you choose and files it under the right version: a European Firestorm chosen from Blizzard's half is added as Firestorm, and the launcher says so. If you gave a game in several regions, small badges (`FR`, `EU·EN`, `IT`, `ES`, `JP`, or `EU·EN/FR/DE` and `EU·EN/ES/IT` for IE3) next to its name switch between them, in the menu and on the home page. The game is then prepared on the home page, with its progress and a Cancel button, exactly as for your first cartridge; Cancel stops at once and adds nothing. Settings › Display and Controls always change the version you play.

Each region of a game is its own version: the French *Tempête de Feu* (`BEEF`), European English *Firestorm* (`BEEP`), Italian *Tempesta di Fuoco* (`BEEI`) and Spanish *Tormenta de Fuego* (`BEES`) can sit side by side, each with its own settings, saves, mods and pictures. Every cartridge keeps its original title in large text with the translated edition name underneath when it differs (and `Ctrl K` searches both), alongside a `Region · Language` badge (`FR`, `EU`, `IT`, `ES`, `JP`) in the title bar, on the home page and in the Saves, Gallery, Mods and Music tabs. The European cartridges of a DS game read one another's saves (the Saves tab lists them with their region); Japanese *Inazuma Eleven* (`YEEJ`, 2008 — in **Preview**) uses its own 3-slot save group. The Save Editor and Game Editor work across the verified European DS cartridges: French *Inazuma Eleven 2* (`BEEF`, `BEBF`) and all 8 European *Inazuma Eleven 2* cartridges (`BEEF`, `BEBF`, `BEEP`, `BEBP`, `BEEI`, `BEBI`, `BEES`, `BEBS`) and all 4 European *Inazuma Eleven* cartridges (`YEEF`, `YEEP`, `YEEI`, `YEES`); Japanese `YEEJ` and unverified regions stay read-only.

## Inazuma Eleven 3 (Nintendo 3DS, Europe)

The launcher prepares and launches all **6 European Nintendo 3DS editions** under a single **Inazuma Eleven 3** entry: *Inazuma Eleven 3: Team Ogre Attacks!* (`AXGP` EN/FR/DE, `AXGZ` EN/ES/IT), *Inazuma Eleven 3: Bomb Blast* (`AXBP` EN/FR/DE, `AXBZ` EN/ES/IT) and *Inazuma Eleven 3: Lightning Bolt* (`AXSP` EN/FR/DE, `AXSZ` EN/ES/IT).

- **Cartridge dump, icons, art and soundtrack**: give a decrypted `.3ds` or `.cci` dump of your own European cartridge. The launcher checks its header without loading the whole file into memory, remembers its path without duplicating the 1.6 GB dump, and locally extracts the native **48 × 48 cartridge icon**, **26 illustrations** for the home page, and the streamed **soundtrack** (Title, localized Opening and Ending) directly from your dump.
- **Preparation and play**: once the 3DS game kit is installed, the launcher builds each edition cleanly from your dump on the home page (with a Cancel button) and launches it with automatic save backups (`saves/<version>/`).
- **3DS settings and features**: Settings › Display offers 3DS-specific **3D resolution** (`Auto`, 3DS original 400 × 240 up to 3200 × 1920 `×8`), **Frame rate limit** (`3DS original (30 FPS)` / `60 FPS` / `Unlimited`), **Widescreen** (`Auto`, `16:9`, `16:10`, `21:9`, `Off`), **Screen layout**, **Picture-in-picture**, **Renderer** (`Auto`, Vulkan, Direct3D 11 on Windows, OpenGL and native Metal on macOS — Auto picks Vulkan or Metal; Direct3D 12 is not used on 3DS) and an integrated **3D benchmark** in the pause menu; Settings › Game picks the **Game language** (`Auto` follows the launcher language); Settings › Controls (and the interactive 3DS diagram in the in-game pause menu) adds `ZL`, `ZR`, the Circle Pad and **Fast-forward** (`Tab` / `F2`, right trigger); async `F12` screenshots save straight to the Gallery; and the Mods tab installs and orders HD texture packs (`hd/textures/` or `textures/`) across all 6 editions. The Achievements page shows the game's 32 achievements (chapters, story matches, team level, roster, first times).

## Saves and quick saves

- **The game's save** is the one you make in the game, as on a DS. It is kept in your data folder (`saves/`) and survives updates. The launcher makes a **Backup** of your saves in `backups/` before each game.
- **A new game** without losing your saves: "New game" on the home page or in the Saves tab starts the game from the beginning in a new save file; your other saves stay as they are.
- **Quick saves** (F5 / F9, or the pause menu) freeze the game at any moment. They only work with the version of the game that made them: after an update, the game says a slot comes "from another build" and you start again from your in-game save. Use them as a convenience, not as your only save.
- **In the Saves tab**: "Saves folder" opens the folder; importing a `.sav` (or DeSmuME `.dsv`) validates it against the active game, rejects empty, damaged or wrong-game saves, and normalizes 512 KiB / `.dsv` dumps to 64 KiB; "Deleted saves" lists the saves you deleted (they are kept in `saves/deleted/`) and puts one back with its name and achievements, never over another save; "Quick saves" lists the version's quick saves, grouped by set of mods (each set of mods that changes the game's files has its own slots), with their picture, date and place, and deletes them (for good, after a confirmation).
- **Editing a save** (*Inazuma Eleven 2* FR and all 8 European *Inazuma Eleven 2* cartridges — FR / EU / IT / ES — and all 4 European *Inazuma Eleven* cartridges — FR / EU / IT / ES; Japanese `YEEJ` stays read-only): the sliders button of a save in the Saves tab changes its prestige points, friendship points, item counts (0 to 99; story items and keys are shown but locked), the level of each player (1 to 99, setting experience to the start of that level and recalculating team level), each player's **6 learnt special techniques** (2 × 3 slot grid with a searchable, kind-filterable picker, empty-slot clearing and per-player reset), and — for *Inazuma Eleven* — the in-game **System** settings (sound output: Speakers / Headphones, and B button: Run / Walk). Close the game first. A safety backup goes to `backups/` before each change, and "Restore previous version" puts it back. Edited saves are permanently marked **Modified** and imported saves are permanently marked **Imported** (restoring a backup keeps the mark). Names, levels and techniques need the prepared game (the copied cartridge). Regions whose layout is not checked yet open read only, with a note.
- **Rewind** (R held, or the left trigger on a controller) goes back up to 30 seconds (pause menu: General).

## Achievements

The launcher tracks **Achievements** per save (Achievements tab) and the game shows unlock pop-ups while you play (**Achievement notifications**, on by default in the pause menu).

When you launch the game through **RecompLauncher**, **Recomp Achievements** syncs unlocks and live status directly with RecompLauncher (without duplicate pop-ups):
- **Normal / Hardcore (Ranked)**: achievements unlocked live during normal play count as ranked.
- **Casual**: achievements already unlocked on a loaded save sync as Casual, and using a **Quick save** or **Rewind** during a session switches that session to Casual so ranked runs stay fair.

## Gallery

The Gallery tab shows your screenshots (F12 in the game). With several versions, filter them by version. A double click (or Enter, A) shows one large: the arrows, ← → or LB / RB go to the previous and next. "Copy" (Space, X) puts the picture on the clipboard, to paste it in a message; "Delete" sets it aside, and "Deleted" puts it back.

## Wiki

The Wiki tab is read from your own cartridge. **Places** shows the game's map of each place with its exits, its chests and the players waiting there; click a mark to follow it (a number is several players at the same spot), and Back to return. **Players** says where each player to recruit waits (and the level they join at and their price, when they are known); **Items** the chests and shops that have each item; **Shops** what each one sells.

## Picture

In the launcher (Settings › Display, used at the next start) or in the pause menu (Esc during the game, Display page, applied at once): both show the same settings, each with one sentence that says what it does.

- **3D resolution**: named by the size it draws each screen at: **Original DS** (256 × 192, ×1), then 512 × 384 (×2, default), 768 × 576 (×3), 1024 × 768 (×4), 1536 × 1152 (×6) and 2048 × 1536 (×8), plus an optional **Auto** choice that picks, while you play, the highest resolution your processor keeps at full speed (up to ×8). Higher is sharper; high-resolution 3D (×2 and above) uses multi-core CPU rendering in parallel to speed up higher scales (above 1024 × 768 it still benefits from a processor with several cores). **If the game slows down, lower it first or try Auto.**
- **Frame rate limit**: **DS original** (default), **Unlimited** (in-between pictures: the 3D moves at your screen's refresh rate (60, 120, 144 Hz) instead of 30 times a second, a moment later; as many pictures as your PC makes, without vsync; it works harder) or **30 at most** (the window shows every second frame while the game logic, sound and controls keep running at full speed — useful with frame generation tools (such as Lossless Scaling) to double 30 to 60 fps).
- **Texture filtering**: blends the pixels of the pictures on the 3D, which the DS did not do. Only above Original DS. In the pause menu, it is one choice with edge smoothing: **3D smoothing**.
- **Camera zoom** (in the game's pause menu): pulls the camera back in the towns, from 100 (the game's own view, default) to 60. Matches do not change.
- **Widescreen**: **Auto** (default), **16:9**, **16:10**, **21:9** or **Off**. Auto picks from your screen's shape: **21:9** on an ultrawide screen, **16:9** on a 16:9 screen, **16:10** on a 16:10 or 3:2 screen (such as a Steam Deck or Legion Go), and **Off** on a 4:3 screen. When on, the window is wide: one screen large, the other small over it (**Picture-in-picture**), and the 3D widened to fill it (experimental, see the limits below). Drag the small screen with the right mouse button, resize it with the wheel, and double-click it with the right button to put it back at its default place and size. The mouse touches the whole widened bottom screen.
- **Second window** (for both DS and *Inazuma Eleven 3* 3DS): opens the top screen in a separate resizable window that you can move onto a second monitor, while the main window keeps the bottom screen, where the game is played, large (including in widescreen, without the small screen over it). `F4` swaps the two windows, `F11` toggles fullscreen on the active window, and mouse/controller stylus touches follow the bottom screen into its window. Closing the second window returns cleanly to one window.
- **Screen layout** (when Widescreen and Second window are off): Hybrid (the bottom screen large beside both small ones), Stacked as on the DS, Side by side, Single screen. F4 swaps the two screens.
- **Game font** (DS games, in the game's pause menu): the font is the DS's letters or a sharp one.
- **Renderer**: Auto is the right choice (picks Direct3D 12 for DS on Windows, Vulkan, or native Metal on macOS Apple silicon when available; 3DS uses Vulkan, Direct3D 11, OpenGL or Metal, not Direct3D 12). Direct3D 12 (DS), Vulkan and Metal add **Edge smoothing** (anti-aliasing: Off or On, SMAA).

**HD text** ("HD text (choose a font)" in the Mods tab) is a mod that comes with *Inazuma Eleven 2*. By default it replaces nothing: its option stays on "The game's letters (unchanged)", the DS's text as it is. To have sharp text, pick a font in its options (the pause menu, Settings › Mods), Atkinson Hyperlegible or Rubik: the game's text is then drawn again with that font at the window's resolution, in the same place, with a 3D resolution above 1. Letters the font does not have (kana, kanji) stay as the game draws them.

### Limits

- **The 3D is drawn by the processor**, not the graphics card, whatever the API. Its cost grows with the square of the resolution: ×4 draws 16 times the pixels of ×1, ×8 64 times. With multi-core 3D rendering, high resolutions (×2 and above) split work across multiple CPU cores for a large speedup on multi-core processors, though ×8 still requires a fast CPU.
- **On the graphics card**: edge smoothing (SMAA) runs there and costs little, with Vulkan, Direct3D 12 (DS on Windows) or native Metal on macOS (the Auto renderer picks one when the system has it; with Direct3D 11 or OpenGL it stays off). It smooths the 3D only: the HUD and the text do not change. It barely touches the pixel-art textures (faces, kits).
- **Above ×1 only**: texture filtering and HD text do nothing at ×1, the DS's resolution.
- **Widescreen 3D is experimental.** Only the 3D widens; the 2D (menus, dialogue boxes, the HUD, the top screen's map) stays 4:3 in the middle. Widened 3D visibility (`BOX_TEST`) lets more objects load into the side bands and keeps 2D dialogue boxes from smearing across the sides, though characters or objects culled directly by the game's own code outside its 4:3 view can still pop in at the edges and scenery can end early (for instance a black corner in a street at 21:9). Screens without 3D stay 4:3. The wider picture also costs more processor (about a fifth more 3D at 16:10, a third more at 16:9, three quarters more at 21:9).

## Home page background

The launcher's pictures and music come from your own cartridge (DS or 3DS): the game menu shows each DS version's menu icon and each 3DS dump's native 48 × 48 cartridge icon, while the home page displays an illustration extracted from your cartridge (and the music menu plays its soundtrack). To put your own picture behind the home page, copy it into the `backgrounds` folder of the launcher's data folder (Settings › Saves and files › Player data; on Windows `%APPDATA%\IE Recomp\backgrounds`), named after the version: `ie2firestorm` for Firestorm, `ie2blizzard` for Blizzard (the other regions: `ie2firestorm-en`, `ie2blizzard-en`, `ie2firestorm-it`, `ie2blizzard-it`, `ie2firestorm-es`, `ie2blizzard-es`, `ie1`, `ie1en`, `ie1it`, `ie1es`, `ie1jp`, and for IE3 `ie3ogre`, `ie3ogre-esit`, `ie3bomb`, `ie3bomb-esit`, `ie3spark`, `ie3spark-esit`), in `.png`, `.jpg` or `.webp` (for example `%APPDATA%\IE Recomp\backgrounds\ie2blizzard.webp`). It shows at the next start of the launcher, or when you switch version. Remove the file to get the still back. The picture stays on your PC.

## Discord

With the Discord app open on the same PC, your profile can show that you are playing: the chapter, your team's level, where you are (the region, such as Tokyo, and the place), whether you are exploring, in a match (with the score) or watching a cutscene. Nothing goes on the Internet apart from what Discord itself shows. It is always on; without the Discord app open, nothing is shown.

## Mods

The Mods tab installs mods (the "Drop a mod here" area, or drag a folder or a `.zip` onto the window), turns them on and off and orders them; a mod you install starts turned off. A mod's options, when it has some, are in the game's pause menu (Settings › Mods). Mods that come with the game (such as HD text) are marked "Comes with the game": they can be turned off, not uninstalled, and the launcher puts their folder back if it is deleted. To make one, [your first mod in 5 minutes](https://github.com/NassCT/ie-recomp-engine/blob/main/docs/modding/MODS.md#your-first-mod-in-5-minutes) (in English) goes from an empty folder to a mod installed and checked.

The enabled mods are numbered in their load order: when two mods replace the same file, the game takes the later one. Both then show "Conflict", and the mod's page lists the files and says which mod's version is used; "Earlier" and "Later" change the order. "Uninstalled" puts back a mod you uninstalled (or the older version an update replaced), turned off.

A translation of the game's text is a mod too: once installed, pick it in Settings, Launcher, "Game text" (one translation at a time).

## Editor

The Editor tab changes the players (names, position, element, FP, TP, stats, special techniques), the special techniques (TP, power, element), the teams (name, captain, formation, kits, boots and gloves, players and shirt numbers), the opponent of each match of the story, the items (price, what a drink or food gives back) and what each shop sells, from your own cartridge; prepare the game first. "Save" keeps your changes as the "Editor" mod and turns it on: turn it off in the Mods tab to play the game as it was. The mod holds only your changes, so you can share it. Changes show at the next start of the game (existing saves keep already-learnt techniques — player learnset changes apply to new games, new recruits and future level-ups; use the Save Editor to change techniques directly in an existing save). The editor supports French *Inazuma Eleven 2* cartridges (`BEEF`, `BEBF`) and all 8 European *Inazuma Eleven 2* cartridges (FR / EU / IT / ES) and all 4 European *Inazuma Eleven* cartridges (FR / EU / IT / ES); Japanese `YEEJ` and other unverified regions stay read-only. For *Inazuma Eleven 3* (3DS), the Editor changes the players: name and short name in one language of the cartridge (picked beside the search), and growth curve, position, element and "Girl" in all its languages. Its "Editor" mod holds the game's own tables, made from your cartridge: keep it for yourself and don't share it. Stats and special techniques stay read-only for now.

## Launcher settings

Settings › General chooses what the launcher does when the game starts: stay open, minimise (it comes back when the game closes) or close. It also turns off the automatic look for updates (the launcher then only looks when you ask, in News or Settings › About). In Settings › Advanced, "Prepare the game again" rebuilds the prepared game from your cartridge copy, as the first time, if the game misbehaves: saves, mods and settings stay as they are. Settings › About lists the projects IE Recomp is built on and their licences.

## Themes and weather

Both are off at the start. **Settings › General › Theme** changes the look of the launcher and of the Pause menu in the three games: Inazuma (the default), Arcade, Victory Dark or Victory Light. **Settings › Display › Game menus** also puts the game's own menu in that theme ("Modern"). **Settings › Game** chooses the hour and the weather outdoors: an evening, snow, rain, leaves… A place that already has its own weather, such as the blizzard in Hokkaido, keeps it. The Pause menu has the same settings.

## On Linux

> Tested on Fedora (KDE).

The launcher runs on 64-bit PCs (x86-64). It is built on Ubuntu 22.04, so it also runs on older systems and on the Steam Deck (SteamOS).

1. **Download**: on the [releases page](https://github.com/NassCT/ie-recomp/releases/latest), take `IE-Recomp-X.Y.Z-Linux-x64.AppImage` (one file) or `IE-Recomp-X.Y.Z-Linux-x64.tar.xz` (the same as a folder). Both have the game kit inside.
2. **Start**: make the AppImage executable (file manager: Properties › Permissions › "Allow executing file as program", or `chmod +x IE-Recomp-*.AppImage` in a terminal), then open it. The tar.xz: unpack it anywhere and start `AppRun`.
3. **The C++ compiler**: nothing to do. The game is prepared on your computer with the system's compiler (`c++`, which comes with g++) when there is one that works; otherwise the launcher downloads one by itself (57 MB, once, about 460 MB once in place) into its own folder. Nothing is installed in the system.
4. **Updates**: when a new version is out, the launcher offers it and the AppImage replaces itself in one click, in the same place and under the same name, so a shortcut in Steam stays good. If the new version does not start, the old one comes back by itself; your saves and settings do not move. If the power goes off at the wrong moment and nothing opens any more, the old version is still beside it: delete the AppImage and take `.before-update` off the end of the other file's name. The tar.xz is replaced by hand: download the new one. An empty file named `portable` beside the AppImage turns its updates off.

If the AppImage does not open and says "No suitable fusermount binary found", install FUSE 3 (the `fuse3` package of your distribution), or take the tar.xz, which needs no FUSE.

**On the Steam Deck**, without a terminal: in Desktop Mode, download the AppImage with the browser, allow it to run (step 2), right-click it and choose "Add to Steam" (or, in Steam: Games › Add a Non-Steam Game). Start it once there to give your cartridge; afterwards it opens from Gaming Mode, and everything works with the controller. **View + Menu** together open the pause menu of a game, as Steam keeps its own button. Not tried on a real Steam Deck yet: tell us if a step is different.

Your saves, settings, mods and logs, the cartridge copy and the prepared game are in `~/.local/share/ie-recomp`, the screenshots in the `IE Recomp` folder of your pictures folder (`~/Pictures/IE Recomp`). The Discord presence works with the Discord app, also in its Flatpak and Snap versions.

## On a Mac

> Tested on a MacBook Air M1 (Apple silicon). Intel Macs have not been tried yet, but should work.

The launcher runs on Apple silicon (M1 and later) and Intel Macs, with macOS 11 (Big Sur) or later.

1. **Install**: open `IE-Recomp-Launcher-X.Y.Z-macOS-universal.dmg` (releases page), then drag **Inazuma Eleven Recomp** onto the **Applications** folder.
2. **First launch**: the app is not signed by Apple, so macOS blocks it the first time ("Apple could not verify…"). Click **Done**, open **System Settings › Privacy & Security**, scroll to the message about Inazuma Eleven Recomp and click **Open Anyway**, then confirm with your password. On macOS 14 and earlier, right-clicking the app, then **Open**, also works. After that it opens normally.
3. **Apple's compiler**: the game is prepared on your Mac with Apple's "Command Line Tools" (free, about 1 GB). If they are missing, macOS opens a window to install them: click **Install**, wait until it ends, then "Try again" in the launcher. You can also install them beforehand: in Terminal, type `xcode-select --install`.
4. **Updates**: the game updates as everywhere else. For the launcher, "Update" downloads the new disk image and opens it: drag the app onto Applications and replace the old one.

If macOS says the app "is damaged", it is the same block: in Terminal, `xattr -dr com.apple.quarantine "/Applications/Inazuma Eleven Recomp.app"`, then open it again.

Your saves and settings are in `~/Library/Application Support/IE Recomp`, the screenshots in `Pictures/IE Recomp`. The native **Metal** renderer unlocks edge smoothing (SMAA) on Apple silicon Macs automatically via the `Auto` renderer. On a Mac, a quick save only lasts while the game runs: save in the game before quitting.

## Troubleshooting

| Problem | What to do |
|---|---|
| Windows says "Windows protected your PC" | The installer is not signed. Click "More info", then "Run anyway". |
| The cartridge is refused | IE Recomp takes the cartridges listed in the [README](../README.md#how-to-play): DS `.nds` dumps (*Inazuma Eleven* FR / EU / IT, plus ES and Japanese `YEEJ` Preview; *Inazuma Eleven 2* FR / EU, plus IT and ES) and decrypted European *Inazuma Eleven 3* (`.3ds` / `.cci`, all 6 editions). The launcher says which game and region it recognised. A modified, encrypted or damaged file is refused. |
| "Waits for its game kit" | The cartridge is recognised and kept, but the game kit does not build its region yet. Your other versions stay playable; the launcher builds this one by itself once an update brings it. |
| The preparation fails | Click "Try again". The "Log" button opens `logs/`: send `preparation.log` with your bug report. |
| The game is slow | Lower the 3D resolution (or switch it to Auto in the pause menu › Display), set Frame rate limit to DS original, close other programs. |
| No sound | Check the volume (pause menu: Sound) and the Windows sound output. |
| A quick save does not load after an update | Normal: quick saves belong to one version. Load your in-game save. |
| Linux: the AppImage does not open | Make it executable ("Allow executing file as program", or `chmod +x`). If it says "No suitable fusermount binary found", install the `fuse3` package or take the tar.xz. |
| Linux: the compiler cannot be downloaded | The launcher needs the internet once for it. Or install g++ yourself (Fedora: `sudo dnf install gcc-c++`; Debian, Ubuntu, Mint: `sudo apt install g++`; Arch: `sudo pacman -S gcc`), then "Try again". |
| The game does not start at all | In the launcher, Settings, Saves and files, Logs opens the logs folder: it has a file per session. Send the latest one with your report. If it keeps failing, try Settings, Advanced, "Prepare the game again". |

**Report a bug**: "Report a bug" at the bottom right of the launcher (or Settings › Advanced) sends a title, what happened, up to 3 screenshots (drop, paste or browse) and the latest log of the game to the bug forum of the Discord server; the game, versions and system are filled in for you. If it cannot be sent, "Save the report" makes a .zip to post on Discord yourself. If someone asks you on Discord, turn on **Diagnostic mode** (Settings › Advanced) and play until the bug comes back: the game then writes detailed logs. Settings › Advanced › Game logs shows the logs (the last 10 per game) to copy, save or attach to a report. **Never send your cartridge or a copy of the game.**

## Credits

- The recompilation engine started from [ie3ogre-nds-recomp](https://github.com/matheus2x/ie3ogre-nds-recomp) by matheus2x (MIT licence).
- [SDL 3](https://libsdl.org) (zlib licence), [Dear ImGui](https://github.com/ocornut/imgui) (MIT), [ds-decomp](https://github.com/AetiasHax/ds-decomp) (`dsd`), AMD FidelityFX FSR 1, SMAA, the Kanit and Barlow Semi Condensed fonts (SIL Open Font Licence), [Tauri](https://tauri.app) and React for the launcher. The full licences are in the game kit's `licenses/` folder; the launcher lists every library it ships, with its licence, in Settings › About.
- *Inazuma Eleven* is a series by LEVEL-5. IE Recomp is an unofficial fan project, not affiliated with LEVEL-5 or Nintendo. It provides no game data: you need your own cartridge.
