// A preset writes only real rendering preferences understood by both engines.
// It never changes the renderer, frame pacing, gameplay, accessibility or text font.
export const graphicsPresets = ["light", "balanced", "adaptive"] as const;
export type GraphicsPreset = typeof graphicsPresets[number];

export function graphicsPresetChanges(preset: GraphicsPreset, settings: Record<string, string>, ctr: boolean, gpu: boolean): Record<string, string> {
  // DS Barlow requires a resolution above ×1. Keep the chosen font, rather
  // than secretly switching it to fit the lowest graphics profile.
  const minimum = !ctr && settings["video.text_font"] === "modern" ? "2" : "1";
  return {
    "video.resolution_3d": preset === "light" ? minimum : preset === "balanced" ? "2" : "auto",
    "video.smooth_textures": String(preset !== "light"),
    "video.hd_textures": "false",
    "video.post_aa": preset === "adaptive" && gpu ? "smaa" : "off",
  };
}

export function activeGraphicsPreset(settings: Record<string, string>, ctr: boolean, gpu: boolean): GraphicsPreset | null {
  return graphicsPresets.find(preset => Object.entries(graphicsPresetChanges(preset, settings, ctr, gpu)).every(([key, value]) => settings[key] === value)) ?? null;
}
