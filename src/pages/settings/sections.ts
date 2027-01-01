// The pages of Settings, and what the search finds in them.
import type { FilledName } from "../../icons/Icon";
import { trialsOffered } from "../../data/source";

// The Android page stays hidden while the Android app is private (the owner's choice, 2026-12-11):
// set to true to show it again.
const ANDROID_PAGE = false;

/** The list on the left: the game's pages, in the order of its pause menu, then the launcher's (`headOf`: the title over each group). */
export const sections: [string, FilledName][] = ([
  ["online", "jersey"], ["play", "ball"], ["display", "monitor"], ["sound", "speaker"], ["controls", "pad"], ["accessibility", "eye"],
  ["launcher", "sliders"], ["saves", "save"], ["advanced", "bolt"], ["android", "phone"], ["about", "info"],
] as [string, FilledName][]).filter(([id]) => ANDROID_PAGE || id !== "android");
const launcherPages = ["launcher", "saves", "advanced", "android", "about"];
export const headOf = (page: string): "game" | "launcher" => (launcherPages.includes(page) ? "launcher" : "game");

/** Pages merged into another one: an address or a link to the old name still opens the setting. */
const merged: Record<string, string> = { game: "play", language: "play", folders: "saves", updates: "about", credits: "about" };

/** The page asked by an address, a link or the search; Display when there is none of that name. */
export function sectionOf(id: string | undefined): string {
  const now = merged[id ?? ""] ?? id ?? "";
  return sections.some(([s]) => s === now) ? now : "display";
}

/** The Settings pages of the Solo side only: the Multiplayer side has no solo saves, difficulty or
 *  Android export. The account is a window on the Solo side and a page on the Multiplayer one. */
export const soloOnlySettings = ["saves", "android", "play", "about"];
/** Pages of the Multiplayer side only. */
export const multiOnlySettings = ["online"];

/** Resolves keyboard ArrowUp/ArrowDown/Home/End navigation across Settings sidebar sections. */
export function nextSettingsSection(ids: readonly string[], current: string, key: string): string | null {
  if (!ids.length) return null;
  if (key === "Home") return ids[0];
  if (key === "End") return ids[ids.length - 1];
  const idx = ids.indexOf(current);
  const base = idx >= 0 ? idx : 0;
  if (key === "ArrowDown") return ids[(base + 1) % ids.length];
  if (key === "ArrowUp") return ids[(base - 1 + ids.length) % ids.length];
  return null;
}

/** The settings the search finds: page, translation key (settings.<key>.name), icon. */
export const searchableSettings: [string, string, FilledName][] = [
  ...["mode", "widescreen", "secondWindow", "layout", "pip", "swap", "windowScale", "integerScale", "resolution3d", "antialiasing", "textures", "hdTextures", "cameraZoom", "textFont", "filter", "frameRate", "vsync", "showFps", "renderer"].map((k): [string, string, FilledName] => ["display", k, "monitor"]),
  ...["appearOffline", "friendRequests", "friendOnlineNotify", "showNames", "chatBubbles", "chatChannel"].map((k): [string, string, FilledName] => ["online", `online.${k}`, "jersey"]),
  ["controls", "buttonIcons", "pad"],
  ["controls", "binder", "pad"],
  ...["difficulty", "textSpeed", "fastForward", "rewind", "skyTime", "skyWeather", ...(trialsOffered ? ["matchStats", "speedrunTimer", "train"] : [])].map((k): [string, string, FilledName] => ["play", `play.${k}`, "ball"]),
  ...["volume", "mute", "music", "effects", "quality", "muteUnfocused"].map((k): [string, string, FilledName] => ["sound", `sound.${k}`, "speaker"]),
  ...["backups", "folders", "importInstall"].map((k): [string, string, FilledName] => ["saves", k, "save"]),
  ...["gameText", "gameLanguage"].map((k): [string, string, FilledName] => ["play", k, "ball"]),
  ["launcher", "onPlay", "sliders"],
  ["about", "checkUpdates", "info"],
  ...(ANDROID_PAGE ? [["android", "android", "phone"] as [string, string, FilledName]] : []),
  ...["uiScale", "reduceMotion", "highContrast"].map((k): [string, string, FilledName] => ["accessibility", k, "eye"]),
  ...["colorFilter", "menuSize", "reduceFlashes", "holdToggles", "achievementPopups"].map((k): [string, string, FilledName] => ["accessibility", `gameA11y.${k}`, "eye"]),
  ...["rebuild", "gameLogs", "diagnostic", "warnOtherVersion"].map((k): [string, string, FilledName] => ["advanced", k, "bolt"]),
  ["about", "licences", "info"],
  ...(trialsOffered ? [["controls", "buttonPlay", "pad"], ["controls", "rumble", "pad"]] as [string, string, FilledName][] : []),
  ["display", "gameMenus", "monitor"],
  ["launcher", "theme", "sliders"],
];

/** Search entries for real Android game settings, not the hidden PC Android exporter. */
export const mobileSearchableSettings: [string, string, FilledName][] = [
  ["display", "mobile.layout", "monitor"],
  ["display", "mobile.arrangement", "monitor"],
  ...["touchMode", "opacity", "size", "autohide"].map((k): [string, string, FilledName] => ["controls", `mobile.${k}`, "pad"]),
  ["play", "mobile.suspendState", "ball"],
];
