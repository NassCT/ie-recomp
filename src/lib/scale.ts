// The 3D resolution (`[video] resolution_3d` of the game's settings), shown by the screen
// height it reaches rather than as a multiple: the engine draws the 3D at a whole multiple of
// the DS's 256 x 192 per screen (gpu3d_set_scale, 1 to 10), so ×N gives 192·N lines, and a
// choice is named after the largest common height it reaches (×4: 768 ≥ 720p). The game's
// pause menu uses the same names (runtime/ui/ui.cpp of the engine, resolution_names).

/** The choices offered: the multiple, and its name (a translation key for the words). */
export const scales: { n: number; name: string; key?: boolean }[] = [
  { n: 1, name: "settings.resolution3d.ds", key: true },
  { n: 2, name: "360p" },
  { n: 3, name: "480p" },
  { n: 4, name: "720p" },
  { n: 6, name: "1080p" },
  { n: 8, name: "1440p" },
  // 1920 lines: a true 4K screen (2160) would need ×12, above the engine's ×10.
  { n: 10, name: "settings.resolution3d.near4k", key: true },
];
