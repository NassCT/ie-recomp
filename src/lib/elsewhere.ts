// A player one looks for and who is not in the game shown: in which of the other games they are.
import { worldData } from "../data/source";
import type { Game } from "../data/types";
import { indexWorld } from "./wiki";

export interface Found { game: string; uid: number; name: string }
type Names = { uid: number; name: string; all: string }[];

/** The names alone: the rest of a game not shown is not kept. Read again once the list of games changed. */
let among: readonly Game[] | undefined;
const known = new Map<string, Promise<Names>>();
function namesOf(game: string, lang: string, fold: (s: string) => string): Promise<Names> {
  const key = `${game} ${lang}`;
  let names = known.get(key);
  if (!names) {
    names = worldData(lang, game).then((w) => indexWorld(w, { money: "", friendship: "" }).roster.filter((p) => p.position).map((p) => ({ uid: p.uid, name: p.name, all: fold([p.name, p.nickname, ...(p.aliases ?? [])].join(" ")) })));
    known.set(key, names);
    names.catch(() => known.delete(key));
  }
  return names;
}

/** At most three players of each game, the games one after the other. `query` is already folded. */
export async function findElsewhere(games: readonly Game[], lang: string, query: string, fold: (s: string) => string): Promise<Found[]> {
  const out: Found[] = [];
  if (among !== games) { among = games; known.clear(); }
  for (const { id: game } of games) {
    const names = await namesOf(game, lang, fold).catch((): Names => []);
    out.push(...names.filter((p) => p.all.includes(query)).slice(0, 3).map(({ uid, name }) => ({ game, uid, name })));
  }
  return out;
}
