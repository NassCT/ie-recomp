// The 3D resolution (`[video] resolution_3d` of the game's settings), shown by the size it draws
// each screen at: the engines draw the 3D at a whole multiple of the DS's 256 x 192 per screen
// (the 3DS's 400 x 240 for the top screen), so ×4 is 1024 × 768 on DS. The first choice is Auto,
// then the console's own size, named so; the multiple follows in brackets. The games' pause menus
// offer the same choices with the same names (runtime/ui/ui.cpp of the engine, resolution_name).

// Auto (`resolution_3d = auto`) lets the game pick, while it runs, the highest multiple the
// processor keeps at full speed, up to ×8 (runtime/src/res_auto.h of the engine). Every game starts
// on ×2.

/** The choices offered: the value written, its name (a translation key for Auto and the console's
 *  own size) and the multiple (none for Auto, which the game picks). */
export interface Scale { value: string; n?: number; name: string; key?: boolean }

/** The largest multiple of every game; a higher value of an older file shows as it. */
export const maxScale = 8;
const offered = [1, 2, 3, 4, 6, 8];
const scaleOf = (n: number, width: number, height: number, native: string): Scale =>
  n === 1 ? { value: "1", n, name: native, key: true } : { value: String(n), n, name: `${width * n} × ${height * n}` };
const auto: Scale = { value: "auto", name: "settings.resolution3d.auto", key: true };

/** Nintendo DS 3D resolution choices. */
export const scales: Scale[] = [auto, ...offered.map((n) => scaleOf(n, 256, 192, "settings.resolution3d.ds"))];
/** Nintendo 3DS 3D resolution choices: the same multiples of the top screen's 400 × 240. */
export const scales3ds: Scale[] = [auto, ...offered.map((n) => scaleOf(n, 400, 240, "settings.resolution3d.ctr"))];

/** The list and the chosen value for the saved setting: ×5 and ×7, which only come from the file,
 *  are listed while in use (as in the pause menus), and more than ×8 is ×8. */
export function resolutionChoices(ctr: boolean, saved: string | undefined): { list: Scale[]; value: string | undefined } {
  const list = ctr ? scales3ds : scales;
  const n = Math.min(Number(saved), maxScale);
  if (!Number.isInteger(n) || n < 1) return { list, value: saved };
  const value = String(n);
  if (list.some((s) => s.value === value)) return { list, value };
  const own = scaleOf(n, ctr ? 400 : 256, ctr ? 240 : 192, "");
  return { list: [auto, ...[...list.slice(1), own].sort((a, b) => a.n! - b.n!)], value };
}

/** « Frame rate limit », one choice over two keys of the game's settings (as in the pause menus). DS: the console's own
 *  rate, as many pictures between those of the 3D as the PC makes, or 30 at most. 3DS: the console's 30, 60 or no limit;
 *  the graphics card alone draws the pictures between. */
export type FrameRate = "original" | "60" | "unlimited" | "cap30";
export function frameRates(ctr: boolean, gpu = true): FrameRate[] {
  if (!ctr) return ["original", "unlimited", "cap30"];
  return gpu ? ["original", "60", "unlimited"] : ["original"];
}

/** The choice the saved settings make. A DS game draws no pictures between at its own size. */
export function frameRate(g: Record<string, string>, ctr = false, gpu = true): FrameRate {
  if (ctr) return !gpu || g["video.fps_cap"] === "30" || g["video.interpolate_3d"] !== "true" ? "original" : g["video.fps_cap"] === "unlimited" ? "unlimited" : "60";
  if (g["video.fps_cap"] === "30") return "cap30";
  if (g["video.interpolate_3d"] !== "true" || g["video.resolution_3d"] === "1") return "original";
  return "unlimited"; // an older file's « Smooth » too, as in the games
}

/** What a choice writes. Unlimited on a DS game at its own size raises the 3D resolution to ×2. */
export function frameRateChanges(pick: FrameRate, g: Record<string, string>, ctr = false): Record<string, string> {
  const smooth = pick === "unlimited" || pick === "60";
  return {
    "video.interpolate_3d": String(smooth),
    "video.fps_cap": pick === "cap30" ? "30" : pick === "unlimited" ? "unlimited" : "60",
    ...(smooth && !ctr && g["video.resolution_3d"] === "1" ? { "video.resolution_3d": "2" } : {}),
  };
}

/** Widescreen choices supported by the DS and 3DS engines (`[video] widescreen`). */
export const wides = ["auto", "16:9", "16:10", "21:9", "off"];
export const wides3ds = ["auto", "16:9", "16:10", "21:9", "off"];

/** What widescreen Auto picks, matching the DS (`widescreen.h`) and 3DS (`ie_config.cpp`) rules:
 *  width over height >= 2.05 gives 21:9, >= 1.68 gives 16:9, >= 1.50 gives 16:10, narrower off. */
export function autoWide(width: number, height: number): string {
  const r = width > 0 && height > 0 ? width / height : 0;
  return r >= 2.05 ? "21:9" : r >= 1.68 ? "16:9" : r >= 1.5 ? "16:10" : "off";
}

export function isWindowsAgent(userAgent: string): boolean {
  return userAgent.includes("Windows");
}

export function isMacAgent(userAgent: string): boolean {
  return userAgent.includes("Macintosh") || (userAgent.includes("Mac OS X") && !/iPhone|iPad|iPod/.test(userAgent));
}

/** Graphics APIs offered in Settings > Display for the current host OS and platform.
 *  The 3DS engine ships SPIR-V and Metal MSL shaders (no DXIL), so Direct3D 12 is excluded on 3DS
 *  to match the 3DS pause menu (`pause_menu.cpp`). */
export function rendererApis(userAgent: string, ctr = false): string[] {
  if (isWindowsAgent(userAgent)) {
    return ctr ? ["auto", "d3d11", "vulkan", "opengl"] : ["auto", "d3d11", "d3d12", "vulkan", "opengl"];
  }
  if (isMacAgent(userAgent)) return ["auto", "metal", "vulkan", "opengl"];
  return ["auto", "vulkan", "opengl"];
}

/** Displayed renderer API value: on 3DS, legacy `d3d12` configs route cleanly to `auto`
 *  (matching the 3DS engine's Vulkan/Metal auto fallback in `sdl.cpp`). */
export function effectiveRendererApi(api: string | undefined, ctr = false): string {
  const value = (api ?? "").trim().toLowerCase();
  if (!value) return "auto";
  if (ctr && value === "d3d12") return "auto";
  return value;
}

/** Whether SDL_GPU post-processing shaders (edge smoothing) run on this graphics API. */
export function hasGpuShaders(api: string | undefined): boolean {
  return ["auto", "d3d12", "vulkan", "metal"].includes(api ?? "");
}

/** Screen layout and picture-in-picture visibility for DS and 3DS Display settings.
 *  Widescreen shows one screen large with the other small over it: it overrides the layout, on DS
 *  and 3DS (`Settings::layout_in_use`). IE3's PiP setting is used in the actual Single layout,
 *  including the Single layout selected by widescreen. A second window shows its own screen. */
export function displayScreenControls(ctr: boolean, wide: boolean, secondWin: boolean): {
  showLayout: boolean;
  showPip: (savedLayout: string | undefined) => boolean;
  /** Window scale only sizes stacked/side-by-side; integer scale also works for a second window. */
  showWindowScale: (savedLayout: string | undefined) => boolean;
  showIntegerScale: (savedLayout: string | undefined) => boolean;
  effectiveLayout: (savedLayout: string | undefined) => string;
} {
  const scaled = (savedLayout: string | undefined) => !secondWin && !wide && (savedLayout === "stacked" || savedLayout === "side-by-side");
  return {
    showLayout: !secondWin && !wide,
    showPip: (savedLayout) => ctr && !secondWin && (wide || savedLayout === "single"),
    showWindowScale: scaled,
    showIntegerScale: (savedLayout) => secondWin || scaled(savedLayout),
    effectiveLayout: (savedLayout) => (secondWin || wide ? "" : (savedLayout ?? "")),
  };
}
