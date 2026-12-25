// The launcher's look (Settings › Launcher › Theme): a class on the page, whose tokens (tokens.css) and shapes
// (theme-<name>.css) replace the base ones. Our menus in Inazuma Eleven 1 and 2 have the same looks (settings.rs, `theme_to_game`).
import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./backend";
import { gameFont, launcherSettings, setLauncherSettings, type LauncherSettings } from "../data/source";

let lettering = false;
/** The Flame look writes with the game's letters, read from the cartridge; without one, the next fonts of its tokens. */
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
  const flame = theme === "flame";
  document.documentElement.classList.toggle("theme-flame", flame);
  document.documentElement.classList.toggle("theme-snow", theme === "snow");
  if (flame) loadLettering().catch((e) => { lettering = false; console.error("Could not read the game's lettering", e); });
}

/** Follows the setting (setLauncherSettings sends « launcher-settings »). */
export function followTheme(): () => void {
  launcherSettings().then(applyTheme).catch(() => {});
  const on = (e: Event) => applyTheme((e as CustomEvent<LauncherSettings>).detail ?? {});
  window.addEventListener("launcher-settings", on);
  if (inTauri) {
    // The first cartridge given brings its lettering.
    void listen("prepare-done", () => { launcherSettings().then(applyTheme).catch(() => {}); });
    // The game's Pause menu may have changed the theme: told to everything that follows the settings.
    void listen("game-exited", () => { launcherSettings().then((detail) => window.dispatchEvent(new CustomEvent("launcher-settings", { detail }))).catch(() => {}); });
  }
  return () => window.removeEventListener("launcher-settings", on);
}

/** The launcher's settings for a page that shows them, kept in step with changes made elsewhere, and how to save them. */
export function useLauncherSettings(fail: (e: unknown) => void): [LauncherSettings | null, (c: LauncherSettings) => void] {
  const [conf, setConf] = useState<LauncherSettings | null>(null);
  useEffect(() => {
    launcherSettings().then(setConf).catch(fail);
    const on = (e: Event) => setConf((e as CustomEvent<LauncherSettings>).detail);
    window.addEventListener("launcher-settings", on);
    return () => window.removeEventListener("launcher-settings", on);
  }, [fail]);
  const change = useCallback((c: LauncherSettings) => { setConf(c); setLauncherSettings(c).catch(fail); }, [fail]);
  return [conf, change];
}
