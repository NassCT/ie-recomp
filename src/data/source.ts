// Where the data comes from: the Rust side in the real window, examples in the browser.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { inTauri } from "../lib/backend";
import { isAndroidLauncher } from "../lib/mobile";
import { settingsQueue } from "../lib/settingsQueue";
import i18n from "../i18n";
import * as mock from "./mock";
import { defaults as keyDefaults } from "../lib/keys";
import { editionName } from "../lib/cartridges";
import { readPreparationOrigin } from "../lib/preparationOrigin";

// In the browser, "?empty" in the address shows the screens without data (for screenshots).
const none = typeof location !== "undefined" && new URLSearchParams(location.search).has("empty");
// "?empty=quick": no save made in the game, but quick saves (saves.quickOnly).
const noneButQuick = none && new URLSearchParams(location.search).get("empty") === "quick";
import type { Formation, Item, Match, Rule, Shop, Editor3dsData, Player3ds, Technique3ds, Team3ds, EditorData, Game, Mod, Player, Save, SaveMarks, Shot, Team, Technique, World } from "./types";

/** What the Rust command `list_saves` returns (src-tauri/src/saves.rs). */
interface SaveFile {
  id: string; modified: number; playFrames: number; chapter: number; finished: boolean;
  level: number; members: number; player: string; team: string; name?: string; copy?: number;
  /** The game code of the cartridge that made it (BEEF, BEBS, AXGP…). */
  code: string;
  /** True when a 3DS edition folder exists without an active save slot. */
  empty?: boolean;
  /** Current area / location name read from an IE3 3DS save. */
  location?: string;
  /** Permanent origin marks (decision 0011: modified / imported). */
  marks?: SaveMarks;
  /** Unlocked achievement IDs read from a 3DS edition's achievements.json and verified save. */
  unlockedAchievements?: string[];
  /** The seed of the randomizer mod it was last played with. */
  randomizer?: string;
}

// One illustration per chapter, until those from the cartridge (2.3.e-4, continued).
const chapterArt = ["a13", "a13", "a02", "a18", "a12", "a16", "a25", "a04", "a05", "a18", "a18"];

export function toSave(f: SaveFile): Save {
  return {
    id: f.id, player: f.player, name: f.name, copy: f.copy, team: f.team === "???" ? "" : f.team, chapter: f.chapter, finished: f.finished, level: f.level,
    members: f.members, playMinutes: Math.round(f.playFrames / 3600), lastPlayed: new Date(f.modified).toISOString(),
    art: chapterArt[f.chapter] ?? "a18", code: f.code, empty: f.empty || undefined, location: f.location || undefined,
    marks: f.marks, unlockedAchievements: f.unlockedAchievements, randomizer: f.randomizer || undefined,
  };
}

/** The save the game will use (the one in ie2firestorm.ini), or null. */
export async function currentSave(expectedCode = currentGame()?.id ?? null): Promise<string | null> {
  return inTauri ? invoke<string | null>("current_save", { expectedCode }) : null;
}

/** Starts the game with this save, or a new game without a save; returns the save used (an
 *  error, see lib/errors.ts, if that is impossible). */
export async function play(save?: string, force = false, expectedCode = currentGame()?.id ?? null): Promise<string | null> {
  if (!inTauri) { console.info("Browser: the game only starts in the real window", save, force); return null; }
  return invoke<string>("play", { save: save ?? null, force, expectedCode });
}

/** The actual launcher child or Android activity lease, not the Play reply. */
export async function gameLaunchStatus(): Promise<unknown> {
  return inTauri ? invoke("game_launch_status") : "idle";
}

type ShotFile = { id: string; path: string; modified: number };
const toShot = (f: ShotFile): Shot => ({ id: f.id, src: `${convertFileSrc(f.path)}?v=${f.modified}`, taken: new Date(f.modified).toISOString(), modified: f.modified });

/** The screenshots in the game's screenshots/ folder, most recent first. */
export async function loadShots(expectedCode = currentGame()?.id ?? null): Promise<Shot[]> {
  if (!inTauri) return none ? [] : [...mock.shots];
  return (await invoke<ShotFile[]>("list_shots", { expectedCode })).map(toShot);
}

/** The screenshots set aside in .deleted/, most recent first. */
export async function loadDeletedShots(expectedCode = currentGame()?.id ?? null): Promise<Shot[]> {
  if (!inTauri) return none ? [] : [...mock.deletedShots];
  return (await invoke<ShotFile[]>("list_deleted_shots", { expectedCode })).map(toShot);
}

/** Puts a deleted screenshot back; returns its name. */
export async function restoreShot(id: string, expectedCode = currentGame()?.id ?? null, expectedModified?: number): Promise<string> {
  if (!inTauri) { const i = mock.deletedShots.findIndex((s) => s.id === id); mock.shots.unshift(...mock.deletedShots.splice(i, 1)); return id; }
  return invoke<string>("restore_shot", { id, expectedCode, expectedModified });
}

/** Copies a screenshot to the clipboard, as a picture. */
export async function copyShot(id: string, expectedCode = currentGame()?.id ?? null, expectedModified?: number): Promise<void> {
  if (!inTauri) { console.info("Browser: copy the screenshot", id); return; }
  await invoke("copy_shot", { id, expectedCode, expectedModified });
}

/** The version a screenshot was taken with, from its name (ie2firestorm-…, ie2blizzard-…,
 *  ie2firestorm-en-…, ie1-…, ie1jp-…; the older ie2-… and ie2glace-…): the longest stem it
 *  starts with; null: unknown (a picture put in the folder). */
export function shotVersion(id: string): string | null {
  const name = id.replace(/^\d+-/, "").toLowerCase();
  const stems: [string, string][] = [["ie2", "BEEF"], ["ie2glace", "BEBF"], ...knownGames.filter((g) => g.stem).map((g): [string, string] => [g.stem!.toLowerCase(), g.id])];
  const found = stems.filter(([stem]) => name.startsWith(`${stem}-`)).sort((a, b) => b[0].length - a[0].length)[0];
  return found ? found[1] : null;
}

/** Sets a screenshot aside (screenshots/.deleted/, shots.rs). */
export async function deleteShot(id: string, expectedCode = currentGame()?.id ?? null, expectedModified?: number): Promise<void> {
  if (!inTauri) { const i = mock.shots.findIndex((s) => s.id === id); mock.deletedShots.unshift(...mock.shots.splice(i, 1)); return; }
  await invoke("delete_shot", { id, expectedCode, expectedModified });
}

/** Opens a game folder in the file explorer. */
export async function openFolder(name: "shots" | "saves" | "mods" | "backups" | "logs" | "data" | "game" | "artwork" | "cartridge" | "android"): Promise<void> {
  if (!inTauri) { console.info("Browser: open the folder", name); return; }
  await invoke("open_folder", { name });
}

const pageUrls = { site: "https://ierecomp.com/", releases: "https://github.com/NassCT/ie-recomp/releases", discord: "https://discord.gg/wWQhqh8KJU" };
/** Opens one of the project's pages in the browser (only known names); `lang` picks the
 *  website's language. */
export async function openLink(name: keyof typeof pageUrls, lang?: string): Promise<void> {
  if (!inTauri) { window.open(pageUrls[name], "_blank"); return; }
  await invoke("open_link", { name, lang });
}

/** The mods in the game's mods/ folder, enabled ones first. */
export async function loadMods(expectedCode: string | null = null): Promise<Mod[]> {
  return inTauri ? invoke<Mod[]>("list_mods", { expectedCode }) : none ? [] : mock.mods.map((m) => ({ ...m }));
}

/** Moves an enabled mod one place earlier (-1) or later (1) in the load order: of two mods that
 *  replace the same file, the game takes the later one. */
export async function moveMod(id: string, step: 1 | -1, expectedCode: string | null = null): Promise<void> {
  if (inTauri) { await invoke("move_mod", { id, step, expectedCode }); return; }
  const on = mock.mods.filter((m) => m.enabled), i = on.findIndex((m) => m.id === id), j = i + step;
  if (i < 0 || j < 0 || j >= on.length) return;
  const [a, b] = [mock.mods.indexOf(on[i]), mock.mods.indexOf(on[j])];
  [mock.mods[a], mock.mods[b]] = [mock.mods[b], mock.mods[a]];
  for (const m of [mock.mods[a], mock.mods[b]]) m.conflicts = m.conflicts?.map((c) => ({ ...c, wins: !c.wins }));
}

/** The uninstalled mods (mods/.deleted/) of the game played. */
export async function loadDeletedMods(expectedCode: string | null = null): Promise<Mod[]> {
  return inTauri ? invoke<Mod[]>("list_deleted_mods", { expectedCode }) : none ? [] : [...mock.deletedMods];
}

/** Puts an uninstalled mod back, turned off; returns its id. */
export async function restoreMod(id: string, expectedCode: string | null = null): Promise<string> {
  if (inTauri) return invoke<string>("restore_mod", { id, expectedCode });
  const [m] = mock.deletedMods.splice(mock.deletedMods.findIndex((x) => x.id === id), 1);
  const back = m.id.replace(/^\d+-/, "");
  mock.mods.push({ ...m, id: back });
  return back;
}

/** Enables or disables a mod (the [mods] enabled list in ie2firestorm.ini). */
export async function setModEnabled(id: string, on: boolean, expectedCode: string | null = null, expectedNativeHash: string | null = null): Promise<void> {
  if (inTauri) { await invoke("set_mod_enabled", { id, on, expectedCode, expectedNativeHash }); return; }
  const problem = mock.mods.find((m) => m.id === id)?.native?.problem;
  if (on && problem) throw new Error(JSON.stringify({ code: "mods.nativeBlocked", params: { id, problem } }));
  mock.mods.forEach((m) => {
    if (m.id === id) m.enabled = on;
    // A native mod's dependencies follow (Rust mods.rs `check_native_dependencies`).
    m.native?.dependencies.forEach((d) => { if (d.id === mock.mods.find((x) => x.id === id)?.native?.id && d.state !== "old") d.state = on ? "ok" : "disabled"; });
  });
}

/** What Mods › Randomizer made (Rust randomizer.rs `Generated`). */
export interface RandomizerResult {
  id: string; name: string; seed: string;
  changed: { players?: number; teams?: number; shops?: number; matches?: number; transfer_prices?: number; search_prices?: number; techniques?: number };
}

/** Makes a randomizer mod from the cartridge of the version played, installs and enables it (and turns
 *  the version's other randomizer mods off). In the browser, an example mod is added. */
export async function randomizerGenerate(seed: string, options: Record<string, boolean>, expectedCode: string | null = null): Promise<RandomizerResult> {
  if (inTauri) return invoke<RandomizerResult>("randomizer_generate", { seed, options, expectedCode });
  if (expectedCode && currentGame()?.id !== expectedCode) throw new Error("game.editionChanged");
  if (currentGame()?.platform === "3ds") {
    const id = `randomizer-ie3ogre-${seed.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
    mock.mods.forEach((m) => { if (m.randomizer) m.enabled = false; });
    mock.mods.unshift({ id, name: `Randomizer ${seed}`, description: `Randomizer: seed ${seed}, default options.`, version: "1.0", enabled: true, author: "ie_randomizer", randomizer: seed, games: ["AXGP"] });
    return { id, name: `Randomizer ${seed}`, seed, changed: { players: options.stats === false ? 1846 : 2290, techniques: options.power === false && options.elements === false ? undefined : 318 } };
  }
  const id = `randomizer-ie2fr-${seed.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
  const name = `Randomizer ${seed}`;
  mock.mods.forEach((m) => { if (m.randomizer) m.enabled = false; });
  const was = mock.mods.findIndex((m) => m.id === id);
  if (was >= 0) mock.mods.splice(was, 1);
  mock.mods.unshift({ id, name, description: `Randomizer: seed ${seed}, default options.`, version: "1.0", enabled: true, author: "ie_randomizer", randomizer: seed, games: ["BEEF", "BEBF"] });
  return { id, name, seed, changed: { players: 1697, teams: 301, shops: 24, transfer_prices: 114, search_prices: 226, ...(options.chaos_levels ? { matches: 180 } : {}) } };
}

/** The spoiler of a randomizer mod (what changed): read only when the player asks for it. */
export async function randomizerSpoiler(id: string, expectedCode: string | null = null): Promise<string> {
  if (inTauri) return invoke<string>("randomizer_spoiler", { id, expectedCode });
  if (expectedCode && currentGame()?.id !== expectedCode) throw new Error("game.editionChanged");
  return mock.randomizerSpoiler(id.replace(/^randomizer-ie2fr-/, ""));
}

const mockOtherImport = typeof location !== "undefined" && new URLSearchParams(location.search).has("otherimport");
const browserOnly = (what: string) => { throw new Error(`${what}: only in the real window`); };

export interface InstalledMod { id: string; name: string; replaced: boolean }

/** Asks the player for a mod's .zip; null if they cancelled. */
export async function pickMod(): Promise<string | null> {
  if (!inTauri) return browserOnly("Install a mod");
  const { open } = await import("../lib/fileDialog");
  const picked = await open({ multiple: false, directory: false, filters: [{ name: i18n.t("dialogs.modFilter"), extensions: ["zip"] }] });
  return typeof picked === "string" ? picked : null;
}

/** Installs a mod (a folder or a .zip) for the version played. Rust side: src-tauri/src/mods.rs. */
export async function installMod(path: string, expectedCode: string | null = null): Promise<InstalledMod> {
  if (!inTauri) return browserOnly("Install a mod");
  return invoke<InstalledMod>("install_mod", { path, expectedCode });
}

/** Writes a mod as a .zip to share, where the player chooses; false if they closed the window. */
export async function exportMod(id: string, expectedCode: string | null = null): Promise<boolean> {
  if (!inTauri) return browserOnly("Export");
  const { save } = await import("../lib/fileDialog");
  const path = await save({ defaultPath: `${id.replace(/\.zip$/i, "")}.zip`, filters: [{ name: i18n.t("dialogs.modFilter"), extensions: ["zip"] }] });
  if (!path) return false;
  await invoke("export_mod", { id, path, expectedCode });
  return true;
}

/** Uninstalls a mod (it is set aside in mods/.deleted/). */
export async function uninstallMod(id: string, expectedCode: string | null = null): Promise<void> {
  if (!inTauri) return browserOnly("Uninstall");
  await invoke("uninstall_mod", { id, expectedCode });
}

// ---------- managing saves (Rust side: src-tauri/src/saves.rs) ----------

/** The file types the import dialog offers: a DS save is a `.sav` (flashcards, the game) or an
 *  emulator's `.dsv` (DeSmuME, its footer is cut on import, saves.rs) or `.srm` (RetroArch); a 3DS one a `.dat`
 *  or `.sav`. In capitals too (flashcards, no$gba): Linux's dialog tells them apart. */
export function saveImportExtensions(platform?: string): string[] {
  const types = platform === "3ds" ? ["dat", "sav"] : ["sav", "dsv", "srm", "duc"];
  return [...types, ...types.map((x) => x.toUpperCase())];
}

/** Asks the player for a save file (`saveImportExtensions`) and imports it; returns its id, or null if cancelled. */
export async function importSave(): Promise<string | null> {
  const edition = currentGame();
  const path = await pickSaveFile(edition?.platform);
  return path ? importSaveFrom(path, false, edition?.id ?? null) : null;
}

/** The save file chosen in the system's dialog (null: cancelled). */
export async function pickSaveFile(platform = currentGame()?.platform): Promise<string | null> {
  if (!inTauri && mockOtherImport) return "ventisca-eterna.sav";
  if (!inTauri) return browserOnly("Import");
  const { open } = await import("../lib/fileDialog");
  const extensions = saveImportExtensions(platform);
  const path = await open({ multiple: false, directory: false, filters: [{ name: i18n.t("dialogs.saveFilter"), extensions }] });
  return typeof path === "string" ? path : null;
}

/** Imports a save file; a save of another version of the game is refused with `saves.otherVersion`
 *  unless `force` (the player chose « Import anyway », or turned the warning off). */
export async function importSaveFrom(path: string, force = false, expectedCode = currentGame()?.id ?? null): Promise<string> {
  if (!inTauri && mockOtherImport) {
    // Browser preview (?otherimport): a Ventisca Eterna save given while Tempête de Feu is played.
    if (!force) throw new Error(JSON.stringify({ code: "saves.otherVersion", params: { game: "Inazuma Eleven 2", region: "ES", code: "BEBS", version: "BEBS", current: "BEEF" } }));
    return mock.saves[0]?.id ?? "1";
  }
  if (!inTauri) return browserOnly("Import");
  return invoke<string>("import_save", { path, force, expectedCode });
}

export async function duplicateSave(id: string, expectedCode = currentGame()?.id ?? null): Promise<string> {
  return inTauri ? invoke<string>("duplicate_save", { id, expectedCode }) : browserOnly("Duplicate");
}

/** Names a save (empty: the original name). */
export async function renameSave(id: string, name: string, expectedCode = currentGame()?.id ?? null): Promise<void> {
  return inTauri ? invoke("rename_save", { id, name, expectedCode }) : browserOnly("Rename");
}

/** The name of an Inazuma Eleven 3 (3DS) edition's save file, as the game and 3DS save tools
 *  name it (saves.rs `ie3_save_filename`): Team Ogre Attacks! `ina3O_save.dat`, Bomb Blast `ina3B`,
 *  Lightning Bolt `ina3S`. */
export function ie3SaveFile(code: string): string {
  const letter = code.startsWith("AXB") ? "B" : code.startsWith("AXS") ? "S" : "O";
  return `ina3${letter}_save.dat`;
}

/** Asks where to write the copy; returns false if the player cancelled. A 3DS save (Inazuma
 *  Eleven 3) is its edition's `.dat` file, named after the edition that made it
 *  (`exportedCode`, the save's origin): the import reads that name back. */
export async function exportSave(id: string, exportedCode?: string, expectedCode = currentGame()?.id ?? null): Promise<boolean> {
  if (!inTauri) return browserOnly("Export");
  const cur = expectedCode ? gameOfCode(expectedCode) : currentGame();
  const { save } = await import("../lib/fileDialog");
  const ctr = cur?.platform === "3ds";
  const path = await save(ctr
    ? { defaultPath: ie3SaveFile(exportedCode ?? cur.id), filters: [{ name: i18n.t("dialogs.saveFilter"), extensions: ["dat", "sav"] }] }
    : { defaultPath: id, filters: [{ name: i18n.t("dialogs.saveFilter"), extensions: ["sav"] }] });
  if (!path) return false;
  await invoke("export_save", { id, path, expectedCode });
  return true;
}

/** A friend's team a save holds (Rust side: src-tauri/src/shared_team.rs); `place`: 0 to 9; 0 to 19 in Inazuma Eleven 3. */
export interface SharedTeam { place: number; team: string; player: string; level: number; playMinutes: number; players: number }

const teamFilter = () => [{ name: i18n.t("dialogs.teamFilter"), extensions: ["ieteam"] }];

export async function loadSharedTeams(id: string, expectedCode = currentGame()?.id ?? null): Promise<SharedTeam[]> {
  return inTauri ? invoke("shared_teams", { id, expectedCode }) : [{ place: 0, team: "Raimon", player: "Alex", level: 30, playMinutes: 1491, players: 12 }];
}

/** Writes the save's team in a file the player chooses; false if they closed the window. */
export async function exportSharedTeam(id: string, name: string, expectedCode = currentGame()?.id ?? null): Promise<boolean> {
  if (!inTauri) return browserOnly("Export");
  const { save } = await import("../lib/fileDialog");
  const path = await save({ defaultPath: `${name}.ieteam`, filters: teamFilter() });
  if (!path) return false;
  await invoke("export_shared_team", { id, path, expectedCode });
  return true;
}

/** Adds the team of a file the player chooses; false if they closed the window. */
export async function addSharedTeam(id: string, expectedCode = currentGame()?.id ?? null): Promise<boolean> {
  if (!inTauri) return browserOnly("Import");
  const { open } = await import("../lib/fileDialog");
  const path = await open({ multiple: false, directory: false, filters: teamFilter() });
  if (typeof path !== "string") return false;
  await invoke("add_shared_team", { id, path, expectedCode });
  return true;
}

export async function removeSharedTeam(id: string, place: number, expectedCode = currentGame()?.id ?? null): Promise<void> {
  return inTauri ? invoke("remove_shared_team", { id, place, expectedCode }) : browserOnly("Remove");
}

export async function deleteSave(id: string, expectedCode = currentGame()?.id ?? null): Promise<void> {
  return inTauri ? invoke("delete_save", { id, expectedCode }) : browserOnly("Delete");
}

export async function loadSaves(expectedCode = currentGame()?.id ?? null): Promise<Save[]> {
  if (!inTauri) {
    if (none) return [];
    const cur = currentGame();
    if (cur?.platform === "3ds") {
      // `?origin=AXBP`: the save another edition made (« Other versions », « Play anyway »).
      const origin = new URLSearchParams(location.search).get("origin");
      const stem = cur.stem ?? "ie3ogre";
      return [
        { ...mock.ie3Save, id: stem, code: cur.id },
        { ...mock.ie3Save, id: `${stem}-1`, code: origin ?? cur.id, chapter: 2, level: 12, name: "Test", lastPlayed: "2026-12-01T18:00:00Z" },
      ];
    }
    // The last one was made with another cartridge of the same game (« Other versions »).
    const own = cur?.id ?? "BEEF";
    const other = own.startsWith("YEE") ? (own === "YEES" ? "YEEP" : "YEES") : own === "BEES" ? "BEEP" : "BEES";
    return mock.saves.map((s, i) => ({ ...s, code: s.code ?? (i === mock.saves.length - 1 ? other : own) }));
  }
  return (await invoke<SaveFile[]>("list_saves", { expectedCode })).map(toSave);
}

/** The damaged saves a copy can bring back (Rust side: save_repair.rs), by file name: they are not in the list. */
export async function loadDamagedSaves(expectedCode = currentGame()?.id ?? null): Promise<string[]> {
  if (!inTauri) return new URLSearchParams(location.search).has("damaged") ? ["mark-2.sav", "mark-3.sav"] : [];
  return invoke("list_damaged_saves", { expectedCode });
}

export async function repairSave(id: string, expectedCode = currentGame()?.id ?? null): Promise<void> {
  return inTauri ? invoke<void>("repair_save", { id, expectedCode }) : browserOnly("Repair");
}

/** The saves set aside in saves/deleted/ (the game played), most recent first. */
export async function loadDeletedSaves(expectedCode = currentGame()?.id ?? null): Promise<Save[]> {
  if (!inTauri) {
    if (none) return [];
    // An IE3 edition's saves set aside (saves/<stem>/save-backups/<when>/).
    const cur = currentGame();
    if (cur?.platform === "3ds") return [{ ...mock.ie3Save, id: "20261219-201500", code: cur.id, chapter: 2, level: 14, playMinutes: 310, lastPlayed: new Date(Date.now() - 26 * 3600_000).toISOString() }];
    return mock.deletedSaves;
  }
  return (await invoke<SaveFile[]>("list_deleted_saves", { expectedCode })).map(toSave);
}

/** Puts a deleted save back in saves/ (under a new name if its own is taken); returns its name. */
export async function restoreSave(id: string, expectedCode = currentGame()?.id ?? null): Promise<string> {
  if (!inTauri) { mock.deletedSaves.splice(mock.deletedSaves.findIndex((s) => s.id === id), 1); return mock.saves[0].id; }
  return invoke<string>("restore_save", { id, expectedCode });
}

/** A quick save (savestate) of the version played (Rust states.rs). */
export interface QuickSave {
  /** Its path in savestates/ ("ie2firestorm-slot1.state", "mods-0123…/ie2firestorm-slot1.state"). */
  id: string; slot: number;
  /** The set of mods it was made with (16 hex digits); null: the game's own files. */
  mods: string | null;
  /** The mods of that set ("Name v1.0"), as the game wrote them; empty when unknown. */
  modNames?: string[];
  /** When it was saved (ms since 1970). */
  saved: number; size: number; damaged: boolean;
  /** Made by the game before an update: it no longer loads. */
  outdated?: boolean;
  /** Its picture: a URL (real window), or an example illustration. */
  src?: string; art?: string; place?: string | null;
}

export async function loadStates(expectedCode = currentGame()?.id ?? null): Promise<QuickSave[]> {
  // The 3DS engine keeps one set of slots (no per-mods folders).
  if (!inTauri) return none && !noneButQuick ? [] : currentGame()?.platform === "3ds" ? mock.states.filter((s) => !s.mods) : mock.states;
  const list = await invoke<(Omit<QuickSave, "src"> & { thumbnail?: string | null })[]>("list_states", { expectedCode });
  return list.map(({ thumbnail, ...s }) => ({ ...s, src: thumbnail ? `${convertFileSrc(thumbnail)}?v=${s.saved}` : undefined }));
}

/** The quick saves that an update makes useless: [the DS games', Inazuma Eleven 3's]. "?lost=2" in the browser (screenshots). */
export async function statesLostByUpdate(): Promise<[number, number]> {
  if (!inTauri) return [Number(new URLSearchParams(location.search).get("lost")) || 0, 0];
  return invoke<[number, number]>("states_lost_by_update");
}

/** Deletes a quick save for good (with its picture). */
export async function deleteState(id: string, expectedCode = currentGame()?.id ?? null): Promise<void> {
  if (!inTauri) { mock.states.splice(mock.states.findIndex((s) => s.id === id), 1); return; }
  await invoke("delete_state", { id, expectedCode });
}

// ---------- safety copies and folders (Rust side: backups.rs, migrate.rs, paths.rs) ----------
export interface MobileStorageSnapshot {
  freeBytes: number | null;
  categories: { id: string; bytes: number; partial: boolean }[];
}

// Opening Settings twice while a scan is in flight shares the same snapshot.
let storageScan: Promise<MobileStorageSnapshot | null> | null = null;
export function mobileStorageSnapshot(): Promise<MobileStorageSnapshot | null> {
  if (!inTauri) return Promise.resolve(null);
  storageScan ??= invoke<MobileStorageSnapshot | null>("mobile_storage_snapshot").finally(() => { storageScan = null; });
  return storageScan;
}

export interface BackupSettings { enabled: boolean; maxMb: number }
export interface BackupUsage { bytes: number; copies: number; maxMb: number; protectedCopies?: number }
export interface Backup { id: string; save: string; taken: number; size: number; protected?: boolean }
export type LayoutStatus = "organized" | "legacy" | "incomplete" | "refused";
export interface Folders {
  data: string; shots: string; game: string; artwork?: string | null; cartridge?: string | null;
  layoutStatus?: LayoutStatus | null;
}
export interface RuntimeRootAudit {
  role: "combined" | "data" | "local";
  active: boolean; absent: boolean; known: number; other: number; bytes: number;
  matching: number; different: number; missingCopy: number; unchecked: number; partial: boolean;
}
export interface RuntimeAudit {
  layout: "flat" | "grouped"; gameFolderPresent: boolean; roots: RuntimeRootAudit[];
}
export async function auditRuntimeLayout(): Promise<RuntimeAudit | null> {
  // No invented inventory in browser previews; Android has its private storage page.
  if (!inTauri) return null;
  return invoke<RuntimeAudit | null>("audit_runtime_layout");
}
export interface ImportReport {
  saves: number; mods: number; shots: number; settings: boolean; settingsCount: number;
  backups: number; states: number; duplicates: number; conflicts: number; skipped: number; failed: number; bytes: number;
}

const mockBackup: BackupSettings = { enabled: true, maxMb: 250 };

export interface BackupSettingsApplied { conf: BackupSettings; usage: BackupUsage; rotationDeferred: boolean }

export async function backupSettings(expectedCode: string | null = currentGame()?.id ?? null): Promise<[BackupSettings, BackupUsage]> {
  if (!inTauri) return [{ ...mockBackup }, { bytes: 23_400_000, copies: 312, maxMb: mockBackup.maxMb }];
  return invoke("backup_settings", { expectedCode });
}

export async function setBackupSettings(conf: BackupSettings, expectedCode: string | null = currentGame()?.id ?? null): Promise<BackupSettingsApplied> {
  if (!inTauri) { Object.assign(mockBackup, conf); return { conf: { ...mockBackup }, usage: { bytes: 23_400_000, copies: 312, maxMb: conf.maxMb }, rotationDeferred: false }; }
  return invoke("set_backup_settings", { conf, expectedCode });
}

export async function listBackups(save: string, expectedCode = currentGame()?.id ?? null): Promise<Backup[]> {
  if (!inTauri) return [0, 1, 3, 26, 50].map((h, i) => ({ id: `mark-1/${i}.sav`, save, taken: Date.now() - h * 3600_000 - 60_000, size: 65_536 }));
  return invoke("list_backups", { save, expectedCode });
}

export async function restoreBackup(id: string, expectedCode: string | null = null): Promise<string> {
  return inTauri ? invoke<string>("restore_backup", { id, expectedCode }) : browserOnly("Restore");
}

export async function folders(): Promise<Folders> {
  if (!inTauri) return { data: "C:\\Users\\Player\\AppData\\Roaming\\IE Recomp", shots: "C:\\Users\\Player\\Pictures\\IE Recomp", game: "C:\\Users\\Player\\AppData\\Local\\IE Recomp\\game", artwork: "C:\\Users\\Player\\AppData\\Local\\IE Recomp\\artwork\\ie2firestorm", cartridge: "C:\\Users\\Player\\AppData\\Local\\IE Recomp\\cartridge" };
  return invoke("folders");
}

/** Inventory first, ask the player to review it, then copy only that exact inventory. */
let importInstallBusy = false;
export async function importInstall(): Promise<ImportReport | null> {
  if (!inTauri) return browserOnly("Import an old installation");
  if (importInstallBusy) return null;
  importInstallBusy = true;
  try {
    const { open, confirm } = await import("../lib/fileDialog");
    const path = await open({ multiple: false, directory: true });
    if (!path) return null;
    const { report, token } = await invoke<{ report: ImportReport; token: string }>("inventory_install", { path });
    const text = i18n.t("settings.importInstall.inventory", {
      ...report, size: new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(report.bytes / 1048576),
    });
    if (!await confirm(text, {
      title: i18n.t("settings.importInstall.name"), kind: "warning",
      okLabel: i18n.t("settings.importInstall.copy"), cancelLabel: i18n.t("app.cancel"),
    })) return null;
    return await invoke<ImportReport>("import_install", { path, token });
  } finally { importInstallBusy = false; }
}

// ---------- the launcher's behaviour (Rust side: settings.rs) ----------
/** What the launcher does when the game starts. */
export type OnPlay = "stay" | "minimize" | "close";
/** `diagnostic`: the game writes its detailed logs (Settings › Advanced, report.rs).
 *  `warnOtherVersion`: ask before importing or playing a save made with another version. */
/** The launcher's two sides (the title bar's switch): Solo, or Multiplayer (IE1 online). */
export type LauncherMode = "solo" | "multi";
/** The look of the launcher and of our menus in the DS games (Settings › Launcher, lib/theme.ts). */
export const themes = ["inazuma", "arcade", "victory_dark", "victory_light"] as const;
/** One switch for the themes, offered since 2027-01-02 (Inazuma and the console's menus at the start). false leaves these alone in their lists, whatever was chosen (it is kept). The DS games have the same switch (`kThemesOffered` in host.cpp). */
export const themesOffered: boolean = true;
/** The VS Code task « Launcher: newest of everything + trials »: the development launcher shows the trials. Never in a built launcher. */
const trying: boolean = (import.meta as { env?: { DEV?: boolean; VITE_IE_TRIALS?: string } }).env?.DEV === true && (import.meta as { env?: { VITE_IE_TRIALS?: string } }).env?.VITE_IE_TRIALS === "1";
/** What is not ready: the matches with the buttons, their statistics, the speedrun timer, the train between IE1 and IE2. false hides them; the games keep them
 *  off too (NTR_TRIALS in the engines), but a train asked for in their file runs. */
export const trialsOffered: boolean = false || trying;
/** The wiki shows in the tabs, in the search and in the keys' round (roadmap 4.10), since 2027-01-02. false: nothing leads to it. */
export const wikiOffered: boolean = true;
/** The private multiplayer work stays inaccessible in normal launcher builds. Account and cloud saves are independent. */
export const multiplayerOffered: boolean = false;
export type ThemeId = (typeof themes)[number];
export interface LauncherSettings {
  onPlay: OnPlay; checkUpdates: boolean; diagnostic: boolean; warnOtherVersion: boolean; mode?: LauncherMode;
  theme?: ThemeId;
  /** Settings › Accessibility (lib/accessibility.ts): the interface's size in percent, no
   *  animations, high contrast. Missing in older files: 100, off, off. */
  uiScale?: number; reduceMotion?: boolean; highContrast?: boolean;
}
// In the browser, "?mode=multi" opens the Multiplayer side (screenshots).
const launcherParams = new URLSearchParams(typeof location !== "undefined" ? location.search : "");
const mockLauncher: LauncherSettings = { onPlay: "stay", checkUpdates: true, diagnostic: launcherParams.has("diag"), warnOtherVersion: true, mode: launcherParams.get("mode") === "multi" ? "multi" : "solo",
  theme: themes.find((x) => x === launcherParams.get("theme")) ?? "inazuma",
  uiScale: Number(launcherParams.get("scale") ?? 100), reduceMotion: launcherParams.has("still"), highContrast: launcherParams.has("contrast") };

export async function launcherSettings(): Promise<LauncherSettings> {
  return inTauri ? invoke<LauncherSettings>("launcher_settings") : { ...mockLauncher };
}

/** A launcher settings file found damaged: the error to show once (Rust settings.rs), else null. */
export async function settingsDamaged(): Promise<string | null> {
  return inTauri ? invoke<string | null>("settings_damaged") : launcherParams.has("damagedsettings") ? JSON.stringify({ code: "settings.damaged" }) : null;
}

/** A game that stopped right after it was started (Rust kit_trial.rs, the "game-failed-start" event). */
export interface FailedStart { gameCode: string; failures: number; version: string; previous: string | null; mods: boolean }

/** In the browser, "?failedstart" shows a first failed start, "?failedstart=2" one with a version to go back to. */
export const mockFailedStart: FailedStart | null = inTauri || !launcherParams.has("failedstart") ? null
  : { gameCode: "BEEF", failures: launcherParams.get("failedstart") === "2" ? 2 : 1, version: "0.1.66", previous: launcherParams.get("failedstart") === "2" ? "0.1.65" : null, mods: true };

/** The same for a game the last launcher left alone (« close on play »). */
/** The page is there (Linux: an update is then known to have started). The launcher's version that did not start, if the
 *  one before was brought back. */
export async function pageUp(): Promise<string | null> {
  return inTauri ? (wentBack ??= invoke<string | null>("page_up")) : null;
}
// Told once: React mounts twice in development.
let wentBack: Promise<string | null> | undefined;

export async function pageSettled(): Promise<void> {
  if (inTauri) await invoke("page_settled");
}

export async function failedStartBefore(): Promise<FailedStart | null> {
  return inTauri ? invoke<FailedStart | null>("failed_start") : null;
}

/** tell: a 3DS copy whose own sums are wrong (damaged, or a translation), not told yet; rebuild: a good one took its
 *  place, the game is to be prepared again. In the browser, "?damagedcopy". */
export async function damagedCopy(gameCode: string): Promise<"nothing" | "tell" | "rebuild"> {
  return inTauri ? invoke("damaged_copy", { gameCode }) : launcherParams.has("damagedcopy") ? "tell" : "nothing";
}

/** The player closed that message: not shown again for this copy. */
export async function damagedCopyTold(gameCode: string): Promise<void> {
  if (inTauri) await invoke("damaged_copy_told", { gameCode });
}

/** The kit before takes its place again; its version. */
export async function kitGoBack(gameCode: string): Promise<string> {
  return inTauri ? invoke<string>("kit_go_back", { gameCode }) : "0.1.65";
}

/** Puts the logs, the versions and the graphics card in a .zip of the Downloads folder (Rust crash_report.rs); its name. */
export async function crashReport(gameCode: string, error?: string): Promise<string> {
  return inTauri ? invoke<string>("crash_report", { gameCode, error }) : "IE-Recomp-report.zip";
}

/** The game's lettering, from the player's cartridge (Rust game_font.rs); empty without one. In the browser, a file of
 *  public/art/ (ignored by Git), if there is one. */
export async function gameFont(bold: boolean): Promise<ArrayBuffer | null> {
  if (inTauri) return invoke<ArrayBuffer>("game_font", { bold });
  const r = await fetch(`/art/game${bold ? "-bold" : ""}.ttf`);
  return r.ok && !r.headers.get("content-type")?.includes("html") ? r.arrayBuffer() : null;
}

/** Saves the launcher's behaviour; the update check (lib/updates.ts) hears it at once. */
export async function setLauncherSettings(conf: LauncherSettings): Promise<void> {
  if (inTauri) await invoke("set_launcher_settings", { conf });
  else Object.assign(mockLauncher, conf);
  window.dispatchEvent(new CustomEvent("launcher-settings", { detail: conf }));
}

/** Marks the game to be prepared again (its data from the cartridge copy, its code rebuilt). */
export async function rebuildGame(): Promise<void> {
  if (!inTauri) return browserOnly("Rebuild the game");
  await invoke("rebuild_game");
}

// ---------- preparing the game (Rust side: src-tauri/src/prepare.rs) ----------
/** noGameKit: the cartridge of a game the kit does not build (IE1 with IE2's kit): kept, the editor reads it. */
export type Readiness = "noSdk" | "needsCartridge" | "needsBuild" | "ready" | "noGameKit";
/** Optional exact native compile-stage units; never a whole-job percentage. */
export interface NativeCompileMeasurement {
  attempt: number; completed: number; total: number; reused: number;
  sourceBytesDone: number; sourceBytesTotal: number; cacheVerified: boolean;
}
export interface PrepStep {
  step: string; progress: number; detail: string; jobId?: number;
  compileMeasurement?: NativeCompileMeasurement | null;
  nativeElapsedMs?: number | null;
  /** Android: little battery left, and not charging. */
  batteryLow?: boolean;
}

// In the browser, "?prep=cartridge|compile|error|kit" shows the preparation screen (screenshots).
const mockPrep = typeof location !== "undefined" ? new URLSearchParams(location.search).get("prep") : null;
export const mockPrepStep: PrepStep | null = mockPrep === "compile" ? { step: "compile", progress: 0.42, detail: "162|3" } : null;
/** "?prep=compile&detected=BEEP": the version the cartridge was recognised as (screenshots). */
export const mockDetected = typeof location !== "undefined" ? new URLSearchParams(location.search).get("detected") : null;
export const mockPrepError = mockPrep === "error" ? JSON.stringify({ code: "prepare.compileFailed", params: {} }) : null;

export async function readiness(): Promise<Readiness> {
  if (inTauri) return invoke<Readiness>("readiness");
  return mockPrep === "cartridge" ? "needsCartridge" : mockPrep === "kit" ? "noSdk" : mockPrep === "gamekit" ? "noGameKit" : mockPrep ? "needsBuild" : "ready";
}

/** Starts the preparation; what follows arrives through the `prepare-step` and `prepare-done` events. */
export async function prepareGame(cartridge?: string, any = false, reprepareCode?: string): Promise<number> {
  if (!inTauri) return browserOnly("Prepare");
  return invoke<number>("prepare_game", { cartridge: cartridge ?? null, any, reprepareCode: reprepareCode ?? null });
}

/** Asks the preparation to stop; false when none runs. What follows arrives with `prepare-done`
 *  (`cancelled`), once the work is undone. */
export async function cancelPrepare(jobId?: number | null): Promise<boolean> {
  return inTauri ? invoke<boolean>("cancel_prepare", { jobId: jobId ?? null }) : false;
}

/** Where the preparation stands (Rust `prepare_status`): read when the interface opens, so it
 *  follows a preparation started before (or elsewhere). */
export interface PrepStatus {
  jobId: number | null; running: boolean; cancelling: boolean; unknown: boolean; step: PrepStep | null; detected: string | null;
  terminal: PrepDone | null; elapsedMs: number | null; observedOnly: boolean; nativeRecovered: boolean; nativeInterrupted: boolean;
}

export async function prepareStatus(): Promise<PrepStatus> {
  if (!inTauri) return { jobId: null, running: false, cancelling: false, unknown: false, step: null, detected: null, terminal: null, elapsedMs: null, observedOnly: false, nativeRecovered: false, nativeInterrupted: false };
  return invoke<PrepStatus>("prepare_status");
}

/** The end of a preparation (`prepare-done`). */
export interface PrepDone { jobId: number; ok: boolean; error: string | null; cancelled?: boolean; recovered?: boolean; nativeElapsedMs?: number | null }

/** What the launcher's own choice of a file shows (commands/pad_files.rs). */
export interface FileEntry { name: string; path: string }
export interface FileList { path: string; parent: string | null; folders: FileEntry[]; files: FileEntry[]; places: FileEntry[] }

/** What is in a folder (null: the first usual one that opens). In the browser, an example. */
export async function browseFiles(path: string | null, extensions: string[]): Promise<FileList> {
  if (inTauri) return invoke<FileList>("browse_files", { path, extensions });
  const places = ["Downloads", "Documents", "deck", "SD"].map((name) => ({ name, path: `/home/deck/${name}` }));
  const at = path ?? places[0].path;
  const named = (names: string[]) => names.map((name) => ({ name, path: `${at}/${name}` }));
  return { path: at, parent: "/home/deck", places, folders: named(["Games", "Screenshots"]), files: at.endsWith("Games") ? [] : named([`Inazuma Eleven 2 - Firestorm.${extensions[0]}`]) };
}

/** A name that is free in the Downloads folder. */
export async function downloadPath(name: string): Promise<string> {
  return inTauri ? invoke<string>("download_path", { name }) : `/home/deck/Downloads/${name}`;
}

/** Asks the player for the cartridge (.nds, .3ds, .cci); null if they cancelled. */
export async function pickCartridge(): Promise<string | null> {
  if (!inTauri && !launcherParams.has("files")) return browserOnly("Choose the cartridge");
  const { open } = await import("../lib/fileDialog");
  const path = await open({ multiple: false, directory: false, filters: [{ name: i18n.t("dialogs.cartridgeFilter"), extensions: ["nds", "3ds", "cci"] }] });
  return typeof path === "string" ? path : null;
}

// ---------- updates (Rust side: src-tauri/src/updates.rs) ----------
export interface PastVersion { version: string; notes?: string | null; date?: string | null }
/** `dev`: the kit comes from IE_RECOMP_DEV_KIT (development); no kit update is offered. */
export interface Versions { current?: string | null; latest?: string | null; notes?: string | null; date?: string | null; history?: PastVersion[]; dev?: boolean }
/** `managed`: installed by a game catalog (src-tauri/src/catalog.rs), which brings the updates: its
 *  name, or "" when it does not say it. `portable`: a portable copy (updates.rs, `portable`), which
 *  never updates itself nor asks GitHub. `kit3ds`: Inazuma Eleven 3's kit, without `current` until
 *  the player downloads it. `kitsInside`: a Linux AppImage (appimage.rs), whose kits come with it. */
export interface UpdateStatus { launcher: Versions; kit: Versions; kit3ds?: Versions; error?: string | null; managed?: string | null; portable?: boolean; kitsInside?: boolean; inventoryUnknown?: boolean }
export interface UpdateStep { step: string; progress: number }
export interface UpdateDone { target: "kit" | "kit3ds" | "launcher"; ok: boolean; version?: string | null; error?: string | null }
/** The Inazuma Eleven 3 (3DS) kit (Rust `kit3ds_status`, updates.rs): installed, published as
 *  `game3ds-vX.Y.Z` for this system, and `offer`: missing and downloadable now. */
export interface Kit3dsStatus { current?: string | null; latest?: string | null; offer: boolean; error?: string | null }

// In the browser, "?update=1" shows updates ("?update=3ds": Inazuma Eleven 3's too), "?devkit=1" a development kit, "?managed=1" a copy
// installed by a game catalog, "?portable=1" a portable copy (screenshots).
const mockDevKit = typeof location !== "undefined" && new URLSearchParams(location.search).has("devkit");
const mockManaged = typeof location !== "undefined" && new URLSearchParams(location.search).has("managed");
const mockPortable = typeof location !== "undefined" && new URLSearchParams(location.search).has("portable");
const mockUpdate = typeof location !== "undefined" ? new URLSearchParams(location.search).get("update") : null;
const mockNotes = "## Added\n- First launch screen: drop your cartridge, the game prepares itself.\n- New game when there is no save yet.\n## Fixed\n- Screenshots stay in your Pictures folder.";

export async function updateStatus(opts?: { localOnly?: boolean }): Promise<UpdateStatus> {
  const localOnly = opts?.localOnly ?? false;
  if (inTauri) return invoke<UpdateStatus>("update_status", { localOnly });
  const history = (vs: string[]): PastVersion[] => vs.map((version, i) => ({ version, notes: i ? `## Fixed\n- Changes of ${version}.` : mockNotes, date: `2026-12-0${7 - i}T10:00:00Z` }));
  if (localOnly) {
    if (mockManaged) return { launcher: { current: "0.1.31" }, kit: { current: "0.1.60" }, managed: "RecompLauncher" };
    if (mockPortable) return { launcher: { current: "0.1.31" }, kit: { current: "0.1.60", dev: mockDevKit }, portable: true };
    if (mockDevKit) return { launcher: { current: "0.1.0" }, kit: { current: "0.1.43", dev: true } };
    return { launcher: { current: "0.1.0" }, kit: { current: "0.1.41" } };
  }
  if (mockUpdate) return { launcher: { current: "0.1.0", latest: "0.1.1", notes: mockNotes, history: history(["0.1.1", "0.1.0"]) }, kit: { current: "0.1.41", latest: "0.1.42", notes: mockNotes, history: history(["0.1.42", "0.1.41", "0.1.40"]) },
    ...(mockUpdate === "3ds" ? { kit3ds: { current: "0.1.0", latest: "0.1.1", notes: mockNotes, history: history(["0.1.1", "0.1.0"]) } } : {}) };
  if (mockManaged) return { launcher: { current: "0.1.31" }, kit: { current: "0.1.60" }, managed: "RecompLauncher" };
  if (mockPortable) return { launcher: { current: "0.1.31" }, kit: { current: "0.1.60", dev: mockDevKit }, portable: true };
  if (mockDevKit) return { launcher: { current: "0.1.0", latest: "0.1.0" }, kit: { current: "0.1.43", dev: true } };
  return { launcher: { current: "0.1.0", latest: "0.1.0" }, kit: { current: "0.1.41", latest: "0.1.41" } };
}

// In the browser, "?kit3ds=1" shows a published 3DS kit to download (screenshots).
const mockKit3ds = typeof location !== "undefined" && new URLSearchParams(location.search).has("kit3ds");

export async function kit3dsStatus(): Promise<Kit3dsStatus> {
  if (inTauri) return invoke<Kit3dsStatus>("kit3ds_status");
  return mockKit3ds ? { current: null, latest: "0.1.0", offer: true } : { current: null, latest: null, offer: false };
}

/** Starts an update; what follows arrives through `update-step` and `update-done`. */
export async function runUpdate(target: "kit" | "kit3ds" | "launcher"): Promise<void> {
  if (!inTauri) return browserOnly("Update");
  await invoke("update", { target });
}

/** A newer version is published. */
export function newer(v: Versions): boolean {
  if (!v.latest) return false;
  if (!v.current) return true;
  const parts = (s: string) => s.replace(/^v/i, "").split(/[.-]/).map(Number);
  const a = parts(v.latest), b = parts(v.current);
  for (let i = 0; i < 3; i++) if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  return false;
}

/** The game's settings that the launcher keeps (`ie2firestorm.ini`), "section.key" → value
 *  (game_settings.rs): the pause menu's language, Discord, the button icons and the controls
 *  ([keyboard] and [gamepad], "keyboard.A" → "V"). */
export type GameSettings = Record<string, string>;
const mockGame: GameSettings = {
  "ui.language": "en", "ui.button_icons": "auto", "ui.achievement_popups": "true", "keyboard.by_position": "true",
  // The game's display defaults (game_settings.rs).
  "video.fullscreen": "true", "video.layout": "hybrid", "video.wide_side": "left", "video.widescreen": "auto", "video.second_window": "false",
  "video.phone_screens": "auto", "touch.controls": "auto", "touch.opacity": "60", "touch.size": "100", "touch.autohide": "5",
  "video.window_scale": "2", "video.integer_scale": "false", "video.vsync": "auto", "video.fps_cap": "60", "video.show_fps": "true", "video.resolution_3d": "2", "video.interpolate_3d": "false",
  "video.game_menus": "original", "video.smooth_textures": "false", "video.hd_textures": "false", "video.filter": "nearest", "video.swap_screens": "false", "video.api": "auto", "video.post_aa": "off", "game.button_play": "false",
  "video.pip": "true", "video.hud_size": "80", "video.camera_zoom": "100",
  "video.text_font": "ds", "video.sky_time": "game", "video.sky_weather": "game", "video.sky_seasons": "false",
  "audio.volume": "35", "audio.music_volume": "100", "audio.effects_volume": "100", "audio.mute": "false", "audio.mute_unfocused": "false", "audio.native_sound": "false",
  "game.text_speed": "game", "game.fast_forward_speed": "3", "game.rewind": "true", "game.rewind_seconds": "30", "game.suspend_state": "true",
  "audio.mono": "false", "audio.latency": "1", "game.language": "auto",
  "gamepad.cursor_stick": "right", "gamepad.cursor_speed": "4", "gamepad.cursor_acceleration": "true", "gamepad.rumble": "off",
  // Accessibility, photo mode, speedrun timer, match statistics and difficulty (game_settings.rs).
  "accessibility.color_filter": "off", "accessibility.color_strength": "100", "accessibility.ui_scale": "100", "accessibility.high_contrast": "false",
  "accessibility.reduce_flashes": "false", "accessibility.hold_toggles": "false",
  "photo.size": "4", "photo.replay_offer": "true", "photo.replay_seconds": "10", "photo.replay_speed": "50",
  "ui.match_stats": "false", "ui.speedrun_timer": "false", "ui.speedrun_corner": "top_left", "game.match_difficulty": "normal",
  // The train between IE1 and IE2, and what its other game has (train.rs).
  "game.station": "false", "train.other": "ready",
  ...Object.fromEntries(["accessibility", "photo", "speedrun", "match_stats", "match_difficulty"].map((f) => [`has.${f}`, "true"])),
  ...Object.fromEntries((["keyboard", "gamepad"] as const).flatMap((d) => Object.entries(keyDefaults[d]).map(([a, v]) => [`${d}.${a}`, v]))),
};

function mockSettings(): GameSettings {
  return { ...mockGame, ...(currentGame()?.platform === "3ds" && mockGame["video.text_font"] === "ds" ? { "video.text_font": "game_hd" } : {}) };
}
const queuedSettings = settingsQueue(async (changes, expectedCode) => {
  if (!inTauri) {
    if (expectedCode && currentGame()?.id !== expectedCode) throw new Error("settings.editionChanged");
    Object.assign(mockGame, changes); return mockSettings();
  }
  return invoke<GameSettings>("set_game_settings", { changes, expectedCode });
});
export async function gameSettings(expectedCode: string | null = null): Promise<GameSettings> {
  await queuedSettings.idle();
  if (!inTauri) return mockSettings();
  return invoke("game_settings", { expectedCode });
}

export async function setGameSettings(changes: GameSettings, expectedCode: string | null = null): Promise<GameSettings> {
  return queuedSettings.write(changes, expectedCode);
}

/** The launcher's Discord presence text, in the player's language (src-tauri/src/discord.rs),
 *  the name of the version shown ("Inazuma Eleven 2 - Tempête de Glace") and the labels of its
 *  buttons (the server, the latest release), 32 characters at most. */
export async function discordText(text: string, game?: string, buttons?: [string, string]): Promise<void> {
  if (inTauri) await invoke("discord_text", { text, game: game ?? null, buttons: buttons ?? null });
}

// ---------- the versions of the game (Rust side: cartridge.rs, lib.rs `versions`) ----------
interface VersionInfo {
  code: string; id: string; game?: string; platform?: "nds" | "3ds"; region?: string; title?: string; stem?: string; editor?: boolean; tableEditor?: boolean; cartridgeLinked?: boolean; playable?: boolean; built?: boolean;
  ready: boolean; current: boolean; icon: string | null; lastSession?: number; preparationOrigin?: unknown;
  /** Older launchers' Rust sends neither (every version listed was supported). */
  languages?: string[]; supported?: boolean;
}
const versionArt: Record<string, Game["art"]> = {
  fire: "a18", ice: "a05", fireEu: "a18", iceEu: "a05", fireEs: "a18", iceEs: "a05", fireIt: "a18", iceIt: "a05",
  ie1: "a12", ie1Eu: "a12", ie1It: "a12", ie1Es: "a12", ie1Jp: "a12",
  ogre: "a25", bomb: "a12", spark: "a02", goLight: "a25", goShadow: "a25",
};
/** In the browser, `?game=ie1` shows Inazuma Eleven 1 as the game played (its editor's music);
 *  `?game=ie3` shows IE3 Team Ogre Attacks!; `?game=<code>` (BEEP, YEEI, AXBP...) any other version;
 *  `?demo=multi` populates a rich multi-region cartridge set (IE1 FR/EN/JP, IE2 FR/EN/ES/IT, IE3 6 editions). */
const mockParams = typeof location !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
const mockDemo = mockParams.get("demo");
if (mockDemo === "multi") {
  const owned = new Set(["BEEF", "BEBF", "BEEP", "BEBP", "BEES", "BEEI", "YEEF", "YEEP", "YEEJ", "AXGP", "AXBP", "AXSP", "AXGZ", "AXBZ"]);
  mock.games.forEach((g) => { g.ready = owned.has(g.id); });
}
/** `?owned=BEEF,BEBF,BEBS`: exactly these cartridges are given (a player's own set, for bug reports). */
const mockOwned = mockParams.get("owned");
if (mockOwned) {
  const owned = new Set(mockOwned.toUpperCase().split(",").map((c) => c.trim()));
  mock.games.forEach((g) => { g.ready = owned.has(g.id); });
}
/** `?latency=800`: the versions are read that late (a slow disk), as the Rust `versions` may be. */
const mockLatency = Number(mockParams.get("latency")) || 0;
const mockGameParam = mockParams.get("game");
const mockCode = mockGameParam === "ie1" ? "YEEF" : mockGameParam === "ie3" ? "AXGP" : mockGameParam?.toUpperCase();
const mockIe1 = mockCode?.startsWith("YEE") ?? false;
if (mockCode && mock.games.some((g) => g.id === mockCode)) mock.games.forEach((g) => { g.current = g.id === mockCode; g.ready = g.ready || g.current; });
/** "?prep=gamekit": no kit builds the cartridge shown; for Inazuma Eleven 3, no 3DS kit at all
 *  (launcher 0.1.33): its editions are "Coming soon" (screenshots). */
if (mockPrep === "gamekit") mock.games.forEach((g) => { if (g.platform === "3ds") g.playable = false; });

/** The languages of the known cartridges, for a Rust side that does not send them (cartridge.rs). */
const fallbackLanguages: Record<string, string[]> = {
  BEEF: ["fr"], BEBF: ["fr"], BEEP: ["en"], BEBP: ["en"],
  BEES: ["es"], BEBS: ["es"], BEEI: ["it"], BEBI: ["it"],
  YEEF: ["fr"], YEEP: ["en"], YEEI: ["it"], YEES: ["es"], YEEJ: ["ja"],
  AXGP: ["en", "fr", "de"], AXGZ: ["en", "es", "it"],
  AXBP: ["en", "fr", "de"], AXBZ: ["en", "es", "it"],
  AXSP: ["en", "fr", "de"], AXSZ: ["en", "es", "it"],
};

/** The versions last read (`loadGames`): names and regions of game codes, stems of screenshots. */
// Built-in identities are available for translating error messages before the
// native inventory is read. They never represent an installed cartridge or
// a selected edition, and never expose preview-only image URLs.
const builtInIdentities = mock.games.map(({ id, nameKey, game, platform, region, languages, title, stem, art }) => Object.freeze({
  id, nameKey, game, platform, region, languages: Object.freeze([...(languages ?? [])]), title, stem, art,
}));
function identityOf(match: (g: typeof builtInIdentities[number]) => boolean): Game | undefined {
  const g = builtInIdentities.find(match);
  return g ? { ...g, languages: [...g.languages], ready: false } : undefined;
}
let knownGames: Game[] = inTauri ? [] : mock.games;
let gamesRead = 0;
let gameSelection = 0;

/** The games and versions (IE2 Firestorm and Blizzard, IE1, IE3 3DS; each in its regions): which
 *  cartridges were given, which is played. */
export async function loadGames(): Promise<Game[]> {
  const read = ++gamesRead;
  // "?empty": no cartridge given yet (the first run).
  if (!inTauri) {
    const list = mock.games.map((g) => (none ? { ...g, ready: false } : { ...g }));
    if (mockLatency > 0) await new Promise((r) => setTimeout(r, mockLatency));
    if (read === gamesRead) knownGames = list;
    return list;
  }
  const list: Game[] = (await invoke<VersionInfo[]>("versions")).map((v) => ({
    id: v.code, nameKey: `games.${v.id}`, game: v.game, platform: v.platform ?? (v.game === "ie3" ? "3ds" : "nds"),
    region: v.region ?? regionOfCode(v.code), title: v.title, stem: v.stem,
    editor: v.editor ?? true, tableEditor: v.tableEditor, cartridgeLinked: v.cartridgeLinked, playable: v.playable ?? true, built: v.built ?? true,
    art: versionArt[v.id] ?? (v.game === "ie1" ? "a12" : v.game === "ie3" ? "a25" : "a18"),
    ready: v.ready, current: v.current, preparationOrigin: readPreparationOrigin(v.preparationOrigin), icon: v.icon ?? undefined, languages: v.languages ?? fallbackLanguages[v.code], supported: v.supported ?? true, lastSession: v.lastSession,
  }));
  if (read === gamesRead) knownGames = list;
  return list;
}

/** Plays another version: its saves, settings and mods (without its cartridge, the home page asks for it). */
export async function setGame(code: string): Promise<void> {
  const selection = ++gameSelection;
  ++gamesRead; // a read started before the choice is no longer current
  try {
    if (inTauri) await invoke("set_version", { code });
    else mock.games.forEach((g) => { g.current = g.id === code; });
  } finally {
    // Also invalidate a read started during this choice, but never let an
    // older choice's delayed completion invalidate a newer choice's read.
    if (selection === gameSelection) ++gamesRead;
  }
}

/** The region of a game code's last letter (BEEF FR, BEEP EU, YEEI IT, YEES ES, YEEJ JP, AXGZ EU...). */
export function regionOfCode(code: string): string {
  return ({ F: "FR", P: "EU", I: "IT", J: "JP", D: "DE", S: "ES", E: "US", K: "KR", X: "EU", Y: "EU", Z: "EU" } as Record<string, string>)[code[3]] ?? code.slice(3);
}

/** The version of a game code, when the launcher knows it. */
export const gameOfCode = (code: string): Game | undefined => knownGames.find((g) => g.id === code) ?? identityOf((g) => g.id === code);

/** A version's name in the launcher's language, whatever its cartridge's ("Tempête de Feu" is "Firestorm" in English). */
export function gameName(t: (key: string, o?: Record<string, unknown>) => string, g: Pick<Game, "id" | "game" | "nameKey" | "platform" | "title">): string {
  return editionName(t, g);
}

/** The name of a game code with its region, in one line ("Firestorm · EU"); the code itself if unknown. */
export function codeLabel(t: (key: string, o?: Record<string, unknown>) => string, code: string): string {
  const g = gameOfCode(code);
  return g ? `${gameName(t, g)} · ${g.region}` : code;
}

/** The editor's players and techniques (Rust editor.rs), read from the copied cartridge. */
export async function editorData(expectedCode: string | null = null): Promise<EditorData> {
  if (!inTauri && mock.games.find((g) => g.current)?.editor === false) throw new Error(JSON.stringify({ code: "editor.regionNotChecked", params: { region: mock.games.find((g) => g.current)!.region }, message: "" }));
  return inTauri ? invoke<EditorData>("editor_data", { expectedCode }) : structuredClone(mockIe1 ? mock.editorIe1 : mock.editor);
}

/** The wiki's places, players, items and shops (Rust world.rs), read from the copied cartridge. */
export async function worldData(lang: string, version?: string): Promise<World> {
  return inTauri ? invoke<World>("world_data", { lang, version }) : structuredClone(mock.world);
}

/** The map of a place of the wiki, as a picture's address. */
export async function worldMap(id: string, version?: string): Promise<string> {
  return inTauri ? invoke<string>("world_map", { id, version }) : mock.worldMap;
}

/** The faces of these players in their team's shirt, as pictures' addresses; one without a face is left out (256 at most). */
export async function worldFaces(uids: number[], version?: string): Promise<Record<number, string>> {
  return inTauri ? invoke<Record<number, string>>("world_faces", { uids, version }) : mock.worldFaces(uids);
}

/** The kits of a team in 3D (lib/figure.ts, `readKits`), worn by a field player and a goalkeeper; the
 *  browser's example has none. */
export async function worldKits(team: number, player: number, keeper: number, version?: string): Promise<ArrayBuffer> {
  return inTauri ? invoke<ArrayBuffer>("world_kits", { team, player, keeper, version }) : new ArrayBuffer(0);
}

/** The version of the launcher itself. */
export const launcherVersion = async (): Promise<string> => (inTauri ? invoke<string>("version") : "dev");

/** The sound of a technique's scene (lib/sceneSound.ts), empty when it has none. */
export async function worldSceneSound(technique: number, version?: string): Promise<ArrayBuffer> {
  return inTauri ? invoke<ArrayBuffer>("world_scene_sound", { technique, version }) : new ArrayBuffer(0);
}

/** The scene of a special technique (lib/scene.ts, `readScene`), empty when it has none: who does it and
 *  their partners, then who faces them, as [player, team, kit]. */
export async function worldScene(technique: number, ours: number[][], theirs: number[][], version?: string): Promise<ArrayBuffer> {
  return inTauri ? invoke<ArrayBuffer>("world_scene", { technique, ours, theirs, version }) : new ArrayBuffer(0);
}

/** Inazuma Eleven 3's tables for the editor (Rust editor_3ds.rs), the players' names in `lang` when the cartridge has it. */
export async function editor3dsData(lang: string, expectedCode: string | null = null): Promise<Editor3dsData> {
  if (inTauri) return invoke<Editor3dsData>("editor_3ds_data", { lang, expectedCode });
  const d = structuredClone(mock.editor3ds);
  const l = d.langs.find((x) => lang.toLowerCase().startsWith(x));
  return l ? { ...d, lang: l, text_lang: l } : d;
}

/** Saves the IE3 editor's changes in its mod, enabled; returns how many records it changes. Players'
 *  names are in `lang`, techniques' and teams' in `textLang`; each list holds every record of its kind
 *  the mod changes or that was changed (Rust editor_3ds.rs `edits_from_all`). */
export async function editor3dsSave(
  lang: string,
  players: Player3ds[],
  techniques: Technique3ds[] = [],
  teams: Team3ds[] = [],
  textLang: string = lang,
  play?: { items?: Item[]; shops?: Shop[]; formations?: Formation[]; matches?: Match[]; rules?: Rule[] },
  expectedCode: string | null = null,
): Promise<number> {
  if (!inTauri) {
    console.info("Browser: save the IE3 editor mod", lang, players, techniques, teams, play);
    return players.length + techniques.length + teams.length + (play?.items?.length ?? 0) + (play?.shops?.length ?? 0) + (play?.formations?.length ?? 0) + (play?.matches?.length ?? 0) + (play?.rules?.length ?? 0);
  }
  return invoke<number>("editor_3ds_save", { lang, players, techniques, teams, textLang, ...play, expectedCode });
}

/** Saves the edited records in the editor mod (mods/editor), enabled; returns how many it changes. */
export async function editorSave(players: Player[], techniques: Technique[], teams: Team[], matches: Match[], items: Item[], shops: Shop[], rules: Rule[] = [], formations: Formation[] = [], expectedCode: string | null = null): Promise<number> {
  if (!inTauri) { console.info("Browser: save the editor mod", players, techniques, teams, matches, items, shops, rules, formations); return players.length + techniques.length + teams.length + matches.length + items.length + shops.length + rules.length + formations.length; }
  return invoke<number>("editor_save", { players, techniques, teams, matches, items, shops, rules, formations, expectedCode });
}

/** The language of the game's text: enables this translation mod and turns the others off (null: the cartridge's text). */
export async function setTranslation(id: string | null, expectedCode: string | null = null): Promise<void> {
  if (inTauri) await invoke("set_translation", { id, expectedCode });
  else console.info("Browser: translation", id);
}

/** The game codes of the versions, in the order of the game menu. */
export const knownCodes = (): string[] => knownGames.map((g) => g.id);

/** The version whose cartridge the launcher's music of a game ("ie2", "ie1", "ie3") is read from,
 *  as the Rust side picks it (lib.rs `game_cartridge`): the version played if it is of that game
 *  and its cartridge was given, else the first one given. */
export function musicSource(game: string): Game | undefined {
  const android = isAndroidLauncher();
  const of = knownGames.filter((g) => (g.game ?? "ie2") === game && (android ? g.cartridgeLinked === true : g.ready));
  return of.find((g) => g.current) ?? of[0];
}

/** The name of a version's id (`fire`, `fireEu`: Rust `Version::id`) with its region. */
export function idLabel(t: (key: string, o?: Record<string, unknown>) => string, id: string): string {
  const g = knownGames.find((x) => x.nameKey === `games.${id}`) ?? identityOf((g) => g.nameKey === `games.${id}`);
  return g ? `${gameName(t, g)} · ${g.region}` : t(`games.${id}`, { defaultValue: id });
}

/** The version played, as last read (`loadGames`). */
export const currentGame = (): Game | undefined => knownGames.find((g) => g.current);

// ---------- the game's logs and the bug reports (Rust side: src-tauri/src/report.rs) ----------
/** A game's log in `logs/game/`: `started` is `YYYY-MM-DD_HH-MM-SS` (UTC), from its name. */
export interface LogFile { name: string; game: string; started: string; modified: number; size: number }
export interface LogText { text: string; truncated: boolean; size: number }
/** What the bug report form fills in by itself; `canSend`: the build has the bot's address. */
export interface ReportInfo { launcherVersion: string; platform: string; canSend: boolean }
/** A screenshot joined to a report: its bytes in base64. */
export interface ReportShot { name: string; data: string }
export interface Report {
  title: string; description: string; game: string; gameVersion: string; launcherVersion: string; platform: string;
  discordUser?: string; shots: ReportShot[]; log?: string; logGame?: string;
  /** The game code of the version reported (BEEF, BEBP…): the bot's tags come from it. */
  gameCode?: string;
}

/** In the browser, "?report=fail" makes sending fail, "?report=off" a build that cannot send. */
const mockReport = typeof location !== "undefined" ? new URLSearchParams(location.search).get("report") : null;

export async function listLogs(): Promise<LogFile[]> {
  if (!inTauri) return none ? [] : mock.logs.map(({ text, ...l }) => ({ ...l, size: Math.max(text.length, 2600) }));
  return invoke<LogFile[]>("list_logs");
}

export async function readLog(name: string, expectedGame: string): Promise<LogText> {
  if (!inTauri) { const l = mock.logs.find((x) => x.name === name && x.game === expectedGame); return { text: l?.text ?? "", truncated: false, size: l?.text.length ?? 0 }; }
  return invoke<LogText>("read_log", { name, expectedGame });
}

export async function copyLog(name: string, expectedGame: string): Promise<void> {
  if (!inTauri) { await navigator.clipboard?.writeText(mock.logs.find((x) => x.name === name && x.game === expectedGame)?.text ?? "").catch(() => {}); return; }
  await invoke("copy_log", { name, expectedGame });
}

/** A clear name for a log saved elsewhere: `ie-recomp-ie2firestorm-2026-12-10_14-03-22.log`. */
export const logFileName = (l: Pick<LogFile, "game" | "started">) => `ie-recomp-${l.game}-${l.started}.log`;

/** Asks where to save a log; returns false if the player cancelled. */
export async function exportLog(l: LogFile): Promise<boolean> {
  if (!inTauri) return browserOnly("Save the log");
  const { name, game: expectedGame } = l;
  const defaultName = logFileName(l);
  const filterTitle = i18n.t("dialogs.logFilter");
  if (await isMobileLauncher()) {
    // Native source capture runs before SAF opens; no late root lookup.
    return invoke<boolean>("export_log", { name, expectedGame, defaultName, filterTitle });
  }
  const { save } = await import("../lib/fileDialog");
  const path = await save({ defaultPath: defaultName, filters: [{ name: filterTitle, extensions: ["log", "txt"] }] });
  if (!path) return false;
  return invoke<boolean>("export_log", { name, path, expectedGame });
}

export async function reportInfo(): Promise<ReportInfo> {
  if (!inTauri) return { launcherVersion: "0.1.31", platform: "Windows x86_64", canSend: mockReport !== "off" };
  return invoke<ReportInfo>("report_info");
}

export async function sendReport(report: Report): Promise<void> {
  if (!inTauri) {
    await new Promise((r) => setTimeout(r, 700));
    if (mockReport === "fail") throw new Error(JSON.stringify({ code: "report.network", params: { detail: "connection timed out" }, message: "" }));
    console.info("Browser: send the report", report);
    return;
  }
  await invoke("send_report", { report });
}

/** Asks where to save the report (.zip with report.json and its files); false if cancelled. */
export async function saveReport(report: Report): Promise<boolean> {
  if (!inTauri) return browserOnly("Save the report");
  const date = new Date().toISOString().slice(0, 19).replace("T", "_").replaceAll(":", "-");
  const defaultName = `ie-recomp-report-${date}.zip`;
  const filterTitle = i18n.t("dialogs.reportFilter");
  if (await isMobileLauncher()) {
    return invoke<boolean>("save_report", { report, defaultName, filterTitle });
  }
  const { save } = await import("../lib/fileDialog");
  const path = await save({ defaultPath: defaultName, filters: [{ name: filterTitle, extensions: ["zip"] }] });
  if (!path) return false;
  return invoke<boolean>("save_report", { report, path });
}

/** The pictures a report takes: their types, and their size. */
export const shotTypes = ["png", "jpg", "jpeg", "webp"];
export const maxShots = 3;
export const maxShotBytes = 8 * 1024 * 1024;

/** A picture dropped on the window (a path), read for the report form. */
export async function loadPicture(path: string): Promise<ReportShot> {
  if (!inTauri) return browserOnly("Read a picture");
  return invoke<ReportShot>("load_picture", { path });
}

/** Asks the player for pictures (outside Tauri: null, the form uses the browser's file input). */
export async function pickPictures(): Promise<ReportShot[] | null> {
  if (!inTauri) return null;
  const { open } = await import("../lib/fileDialog");
  const paths = await open({ multiple: true, directory: false, filters: [{ name: i18n.t("dialogs.pictureFilter"), extensions: shotTypes }] });
  if (!paths) return [];
  return Promise.all((Array.isArray(paths) ? paths : [paths]).map(loadPicture));
}

// ---------- Android game modules (.iemod, decision 0010; src-tauri/src/android.rs) ----------

export type AndroidStatus = { gameReady: boolean; addon: boolean; accepted: boolean; ndkInstalled: boolean; ndkSize: number; module: string | null; running: boolean };
export type AndroidStep = { step: string; progress: number; detail: string };
export type AndroidDone = { ok: boolean; error: string | null; cancelled: boolean; module: string | null };

export async function androidStatus(): Promise<AndroidStatus> {
  if (inTauri) return invoke<AndroidStatus>("android_status");
  return { gameReady: true, addon: false, accepted: false, ndkInstalled: false, ndkSize: 833850862, module: null, running: false };
}

/** The NDK's licence text (the kit's Android add-on is downloaded first if needed). */
export async function androidLicence(): Promise<string> {
  return inTauri ? invoke<string>("android_licence") : "Terms and Conditions\n\nThis is the Android Software Development Kit License Agreement…";
}

export async function androidAcceptLicence(): Promise<void> {
  if (inTauri) await invoke("android_accept_licence");
}

/** Starts building the `.iemod` game module; what follows arrives through `onAndroidEvents`. */
export async function androidBuild(): Promise<void> {
  if (inTauri) await invoke("android_build");
}

export async function androidCancel(): Promise<boolean> {
  return inTauri ? invoke<boolean>("android_cancel") : false;
}

/** Listens to the steps and the end of the making; returns the function that stops listening. */
export function onAndroidEvents(onStep: (s: AndroidStep) => void, onDone: (d: AndroidDone) => void): () => void {
  if (!inTauri) return () => {};
  const stops: (() => void)[] = [];
  let stopped = false;
  void import("@tauri-apps/api/event").then(async ({ listen }) => {
    if (stopped) return;
    const a = await listen<AndroidStep>("android-step", (e) => { if (!stopped) onStep(e.payload); });
    if (stopped) { a(); return; }
    const b = await listen<AndroidDone>("android-done", (e) => { if (!stopped) onDone(e.payload); });
    if (stopped) { a(); b(); } else stops.push(a, b);
  }).catch(() => {});
  return () => { stopped = true; stops.forEach((f) => f()); };
}

/** The modules made on this PC, offered to a phone on the same Wi-Fi with a QR code (src-tauri/src/phone_send.rs). */
export type PhoneOffer = { id: number; svg: string; minutes: number; modules: { file: string; title: string; subtitle: string; size: number }[] };
export type PhoneOfferEvent = { id: number; kind: "connected" | "progress" | "sent" | "installed"; file: string; percent: number };

export async function phoneOfferOpen(): Promise<PhoneOffer> {
  return inTauri ? invoke<PhoneOffer>("phone_offer_open") : browserOnly("Send to the phone");
}

/** The code still works (it ends after some minutes without a phone). */
export async function phoneOfferLive(id: number): Promise<boolean> {
  return inTauri ? invoke<boolean>("phone_offer_live", { id }) : false;
}

export async function phoneOfferClose(id: number): Promise<void> {
  if (inTauri) await invoke("phone_offer_close", { id });
}

/** Resolves once listening, so the offer opens after it; gives the function that stops. */
export async function onPhoneOffer(cb: (e: PhoneOfferEvent) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<PhoneOfferEvent>("phone-offer", (e) => cb(e.payload));
}

// ---------- IE Recomp Account, Cloud Saves, and Online IE1 (lib/cloud.ts) ----------
export {
  accountAcceptConsent,
  accountAppealSanction,
  accountCancelDeletion,
  accountConsents,
  accountDelete,
  accountDevices,
  accountLogout,
  accountOpenLegal,
  accountRemoveDevice,
  accountSanctions,
  accountSetAge,
  accountSignIn,
  accountStatus,
  applyAppealToSanctions,
  canAppealSanction,
  cloudDeleteRemote,
  cloudGroupForGame,
  cloudOverview,
  cloudPull,
  cloudPush,
  cloudResolveConflict,
  cloudSyncAll,
  clubRoleTone,
  eloDeltaTone,
  formatEloDelta,
  formatMatchScore,
  isOnlineIe1Game,
  isValidOnlineId,
  legalDocUrl,
  matchOutcome,
  matchStatusTone,
  normalizeServerLang,
  onlineAcceptFriendRequest,
  onlineCharacterMe,
  onlineCreateCharacter,
  onlineCreateClub,
  onlineFriends,
  onlineJoinClub,
  onlineLeaderboard,
  onlineLeaveClub,
  onlineLiveMatches,
  onlinePlay,
  onlineMyClub,
  onlineMyCoopMilestones,
  onlineMyMatches,
  onlineMyTrades,
  onlineQueueJoin,
  onlineQueueLeave,
  onlineQueueStatus,
  onlineRemoveFriend,
  onlineRequestTicket,
  onlineSendFriendRequest,
  onlineStatus,
  onlineSubmitReport,
  pendingLegalConsents,
  sanctionLifecycleState,
  sortOnlineFriends,
  summarizeTradeOffer,
  validateAppealText,
  validateClubName,
  validateClubTag,
} from "../lib/cloud";

/** Android app (as opposed to the PC's module-building page). */
export async function isMobileLauncher(): Promise<boolean> {
  return inTauri ? invoke<boolean>("is_mobile_launcher") : false;
}

export type MobileTransferProgress = { phase: "connect" | "download" | "install"; gameCode: string; percent: number };
export type MobileTransferResult = { installed: string[]; errors: string[]; cancelled: boolean };

/** Scan the PC's pinned local QR code (true), or choose a .iemod file (false). */
export async function receiveMobileModules(scan: boolean): Promise<MobileTransferResult> {
  return inTauri ? invoke<MobileTransferResult>("mobile_receive_modules", { scan }) : browserOnly("Receive Android module");
}

export async function cancelMobileTransfer(): Promise<boolean> {
  return inTauri ? invoke<boolean>("mobile_cancel_transfer") : false;
}

export async function onMobileTransferProgress(onProgress: (progress: MobileTransferProgress) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<MobileTransferProgress>("mobile-transfer-progress", e => onProgress(e.payload));
}

/** Associate a player's actual cartridge with the current mobile game for
 * artwork, table editors and wiki. The app keeps its private local cache. */
export async function linkMobileCartridge(expectedCode: string): Promise<boolean> {
  return inTauri ? invoke<boolean>("mobile_link_cartridge", { expectedCode }) : browserOnly("Associate cartridge");
}
