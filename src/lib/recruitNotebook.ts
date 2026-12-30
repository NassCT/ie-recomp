// A player's recruitment notebook belongs to one cartridge code, never another
// edition or the saves. It is local to the launcher, and does not change the game.
import type { WikiIndex } from "./wiki";

type NotebookStorage = Pick<Storage, "getItem" | "setItem">;
const notebookKey = (version: string) => `ie.wiki.recruitNotebook.${version}`;
const validUid = (uid: unknown): uid is number => typeof uid === "number" && Number.isInteger(uid) && uid > 0 && uid <= 0xffff;

export function readNotebook(version: string, storage?: NotebookStorage): number[] {
  try {
    const raw = (storage ?? localStorage).getItem(notebookKey(version));
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? [...new Set(parsed.filter(validUid))] : [];
  } catch { return []; }
}

export function saveNotebook(version: string, ids: readonly number[], storage?: NotebookStorage) {
  try { (storage ?? localStorage).setItem(notebookKey(version), JSON.stringify([...new Set(ids.filter(validUid))])); }
  catch { /* private mode / quota: keep the current notebook in memory */ }
}

/** Resolve bookmarks through the same safe duplicate-player aliases used by wiki links. */
export function favoritePlayers(index: WikiIndex, ids: readonly number[]): Set<number> {
  return new Set(ids.flatMap((id) => {
    const p = index.players.get(id);
    return p?.position ? [p.uid] : [];
  }));
}

export function toggleNotebook(index: WikiIndex, ids: readonly number[], id: number): number[] {
  const player = index.players.get(id);
  if (!player?.position) return [...ids];
  const matches = (uid: number) => index.players.get(uid)?.uid === player.uid;
  return ids.some(matches) ? ids.filter((uid) => !matches(uid)) : [...ids, player.uid];
}

/** No price is assumed for an unknown recruit; story-only favorites are not
 *  presented as recruitment goals. This is a budget, not the current save's progress. */
export function recruitmentBudget(index: WikiIndex, favorites: ReadonlySet<number>) {
  let recruitable = 0, knownCost = 0, unknownCost = 0;
  for (const uid of favorites) {
    const player = index.players.get(uid);
    if (!player?.spots.length) continue;
    recruitable++;
    const cost = player.search?.[1];
    if (cost && cost > 0) knownCost += cost;
    else unknownCost++;
  }
  return { recruitable, knownCost, unknownCost };
}
