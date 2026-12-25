// The launcher's look (Settings › Launcher › Theme): a class on the page, whose tokens (tokens.css) and shapes
// (theme-<name>.css) replace the base ones. It is the launcher's own: the games' menus and bags are not touched.
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./backend";
import { gameFont, launcherSettings, type LauncherSettings } from "../data/source";

let lettering = false;
/** The Arcade look writes with the game's letters, read from the cartridge; without one, the next fonts of its tokens. */
async function loadLettering() {
  if (lettering) return;
  lettering = true;
  const faces = await Promise.all([["Game", false], ["Game Bold", true]].map(async ([name, bold]) => {
    const file = await gameFont(bold as boolean);
    return file?.byteLength ? new FontFace(name as string, file).load() : null;
  }));
  for (const f of faces) if (f) document.fonts.add(f);
  lettering = faces.some(Boolean); // none yet: asked again once a cartridge is given
}

export function applyTheme({ theme }: Pick<LauncherSettings, "theme">) {
  const arcade = theme === "arcade";
  document.documentElement.classList.toggle("theme-arcade", arcade);
  document.documentElement.classList.toggle("theme-white", theme === "white");
  if (arcade) loadLettering().catch((e) => { lettering = false; console.error("Could not read the game's lettering", e); });
}

/** Follows the setting (setLauncherSettings sends « launcher-settings »). */
export function followTheme(): () => void {
  launcherSettings().then(applyTheme).catch(() => {});
  const on = (e: Event) => applyTheme((e as CustomEvent<LauncherSettings>).detail ?? {});
  window.addEventListener("launcher-settings", on);
  // The first cartridge given brings its lettering.
  if (inTauri) void listen("prepare-done", () => { launcherSettings().then(applyTheme).catch(() => {}); });
  return () => window.removeEventListener("launcher-settings", on);
}
