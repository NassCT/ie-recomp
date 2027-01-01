// The wiki's data, read once from the cartridge for the page and for the search (Ctrl K).
import { worldData } from "../data/source";
import type { World } from "../data/types";
import { taughtMoves } from "./wiki";

let last: { key: string; world: Promise<World> } | null = null;

export function loadWorld(game: string, lang: string): Promise<World> {
  const key = `${game} ${lang}`;
  if (last?.key !== key) {
    const read = { key, world: worldData(lang, game).then((w) => ({ ...w, techniques: taughtMoves(w) })) };
    last = read;
    read.world.catch(() => { if (last === read) last = null; }); // read again the next time
  }
  return last.world;
}
