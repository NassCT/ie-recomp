// A comparison stays inside one cartridge's canonical wiki roster. Nothing is
// estimated beyond the same base-stat curves already used in a player's page.
import type { World, WorldPlayer } from "../data/types";
import { foldQuery } from "./virtualList";
import { previewStats, type WikiIndex } from "./wiki";

/** Offer a few favourites before typing, or search every playable record by its real aliases. */
export function comparisonCandidates(index: WikiIndex, ownUid: number, query: string, favorites: ReadonlySet<number>, limit = 8) {
  const own = index.players.get(ownUid)?.uid ?? ownUid;
  const q = foldQuery(query.trim().replace(/\s+/g, " "));
  const list = index.roster.filter((p) => p.position && p.uid !== own && (q
    ? foldQuery([p.name, p.nickname, ...(p.aliases ?? [])].join(" ")).includes(q)
    : favorites.has(p.uid)));
  list.sort((a, b) => a.name.localeCompare(b.name) || a.uid - b.uid);
  return { players: list.slice(0, Math.max(0, Math.min(8, limit))), total: list.length };
}

/** Both players need an actual curve for intermediate levels to be offered. */
export function canCompareIntermediate(world: World, a: WorldPlayer, b: WorldPlayer): boolean {
  return [a, b].every((p) => !!previewStats(world, p, 50)?.some((v) => v !== undefined));
}

/** At levels 1 and 99 the cartridge gives the values themselves, even without curves. */
function valuesAt(world: World, player: WorldPlayer, level: number): (number | undefined)[] {
  const clean = (n: number | undefined) => typeof n === "number" && Number.isFinite(n) ? n : undefined;
  if (level === 1 || level === 99) return Array.from({ length: 9 }, (_, i) => clean(player.stats[i]?.[level === 1 ? 0 : 1]));
  const preview = previewStats(world, player, level);
  return Array.from({ length: 9 }, (_, i) => clean(preview?.[i]));
}

export function comparePlayerStats(world: World, a: WorldPlayer, b: WorldPlayer, level: number) {
  const supported = level === 1 || level === 99 || canCompareIntermediate(world, a, b);
  const first = valuesAt(world, a, supported ? level : 0), second = valuesAt(world, b, supported ? level : 0);
  return first.map((left, i) => {
    const right = second[i];
    return { left, right, delta: left !== undefined && right !== undefined ? left - right : undefined };
  });
}

interface ComparedTechnique { id: number; left: number[]; right: number[] }

/** Compare technique IDs, not their displayed names. Retain every real learning level. */
export function comparePlayerTechniques(a: WorldPlayer, b: WorldPlayer) {
  const rows = new Map<number, ComparedTechnique>();
  for (const [player, side] of [[a, "left"], [b, "right"]] as const) {
    for (const [id, level] of player.techniques) {
      if (!Number.isInteger(id) || id <= 0) continue; // 0 is an empty technique slot
      const row: ComparedTechnique = rows.get(id) ?? { id, left: [], right: [] };
      if (!row[side].includes(level)) row[side].push(level);
      rows.set(id, row);
    }
  }
  const list = [...rows.values()];
  return { common: list.filter((m) => m.left.length && m.right.length), left: list.filter((m) => m.left.length && !m.right.length), right: list.filter((m) => m.right.length && !m.left.length) };
}
