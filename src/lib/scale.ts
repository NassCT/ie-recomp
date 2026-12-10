// The 3D resolution (`[video] resolution_3d` of the game's settings), shown by the size it draws
// each screen at: the engine draws the 3D at a whole multiple of the DS's 256 x 192 per screen
// (gpu3d_set_scale, 1 to 10), so ×4 is 1024 × 768. The first choice is the DS's own size, named
// so; the multiple follows in small text. The game's pause menu uses the same names
// (runtime/ui/ui.cpp of the engine, resolution_names).

/** The choices offered: the multiple, and its name (a translation key for the DS's own size). */
export const scales: { n: number; name: string; key?: boolean }[] = [1, 2, 3, 4, 6, 8, 10].map((n) =>
  n === 1 ? { n, name: "settings.resolution3d.ds", key: true } : { n, name: `${256 * n} × ${192 * n}` });
