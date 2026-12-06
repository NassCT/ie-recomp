// Data shown by the launcher. The saves are read by the Rust side (source.ts); the rest is
// still examples (mock.ts).

/** An illustration: the identifier of an image extracted from the player's cartridge. */
export type ArtId = string;

export interface Save {
  id: string;
  player: string;
  /** The name given by the player (otherwise "PLAYER · Chapter N"). */
  name?: string;
  /** Copy number: "(Copy)", "(Copy 2)"… */
  copy?: number;
  team: string;
  chapter: number; // 1 to 10
  /** The story is finished (the game shows chapter 10 with a bolt). */
  finished: boolean;
  level: number;
  members: number;
  playMinutes: number;
  /** Date of the last game (ISO). */
  lastPlayed: string;
  art: ArtId;
}

export interface Mod {
  /** The name of the folder or .zip in mods/. */
  id: string;
  name: string;
  description: string;
  version: string;
  enabled: boolean;
  hasUpdate?: boolean;
  author: string;
  /** Example (mock.ts): name and description are translation keys, with a long text and a warning. */
  example?: boolean;
  /** Comes with the game: always installed, can be turned off (Rust mods.rs). */
  builtin?: boolean;
}

export interface Achievement {
  id: string;
  icon: "save" | "flag" | "bolt" | "jersey" | "clock" | "trophy";
  /** 1 = unlocked, 0 = locked, in between = in progress. */
  progress: number;
}

export interface Shot {
  id: string;
  /** The file's image (real window), otherwise an example illustration. */
  src?: string;
  art?: ArtId;
  taken: string;
}

export interface Game {
  id: string;
  nameKey: string;
  region: string;
  art: ArtId;
  ready: boolean;
}

export interface Language {
  code: string;
  /** Name of the language in that language. */
  name: string;
  /** Percentage of translated keys (computed by scripts/check-i18n.mjs). */
  done: number;
}
