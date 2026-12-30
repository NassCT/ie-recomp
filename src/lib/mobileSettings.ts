import type { GameSettings } from "../data/source";

/** DS has a special phone layout; the 3DS Android frontend is always in phone
 * mode and reads the arrangement separately, not video.layout. */
export function phoneDisplay(g: GameSettings, ctr: boolean) {
  const layout = g["video.layout"] ?? "phone";
  const phone = ctr || layout === "phone";
  return {
    layout, phone,
    // Preserve a legacy hybrid/other selection on screen until the player chooses
    // a supported phone menu entry. The 3DS has no video.layout selector here.
    dsLayouts: ["phone", "stacked", "side-by-side", "single", ...(layout === "hybrid" ? ["hybrid"] : [])],
    arrangement: g["video.phone_screens"] ?? "auto",
    controls: g["touch.controls"] ?? "auto",
  };
}

/** The DS desktop widescreen/second-window modes override stacked and side by
 * side layouts. An explicit mobile layout choice must not silently pick them. */
export function mobileLayoutChanges(value: string): GameSettings {
  return value === "phone" ? { "video.layout": value } :
    { "video.layout": value, "video.widescreen": "off", "video.second_window": "false" };
}

/** Settings hidden on native Android, not merely a narrow desktop browser. */
export function androidSettingVisible(key: string, ctr: boolean): boolean {
  if (["mode", "layout", "secondWindow", "windowScale", "integerScale", "wideSide", "wideSide3ds", "pip"].includes(key)) return false;
  // The DS phone menu deliberately leaves desktop VSync and the optional
  // desktop fonts/menus out. PC layouts on Android still expose font locally.
  if (["widescreen", "vsync", "textFont", "gameMenus"].includes(key) && !ctr) return false;
  if ((key === "mobile.layout" || key === "mobile.suspendState") && ctr) return false;
  return true;
}
