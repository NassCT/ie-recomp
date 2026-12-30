import type { OnlineLeaderboardEntry, OnlineLiveMatch } from "./cloud";

/** A compact board of the server's published ranks. Include the current
 * character's own rank when the server returned it outside the leading rows. */
export function arenaRanks(entries: readonly OnlineLeaderboardEntry[], characterId: string, limit = 8): OnlineLeaderboardEntry[] {
  const ordered = [...entries].sort((a, b) => a.rank - b.rank);
  const top = ordered.slice(0, Math.max(1, limit));
  const own = ordered.find((entry) => entry.characterId === characterId);
  if (own && !top.some((entry) => entry.characterId === own.characterId)) top.push(own);
  return top;
}

/** Most recently started matches first. Do not mix other games into the IE1
 * board: older servers' public stadium endpoints are not game-scoped. */
export function arenaLive(matches: readonly OnlineLiveMatch[], cartridges: readonly string[], limit = 6): OnlineLiveMatch[] {
  const allowed = new Set(cartridges.map((code) => code.toUpperCase()));
  return matches.filter((m) => allowed.has(m.home.cartridge.toUpperCase()) && allowed.has(m.away.cartridge.toUpperCase()))
    .sort((a, b) => b.startedAtMs - a.startedAtMs).slice(0, Math.max(1, limit));
}
