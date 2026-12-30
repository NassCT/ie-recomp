import type { OnlineMatchHistoryEntry, OnlineRating } from "./cloud";

export type ResultOutcome = "win" | "draw" | "loss";
export interface RecordedMatch { match: OnlineMatchHistoryEntry; outcome: ResultOutcome; scored: number; conceded: number }
const whole = (n: unknown): n is number => typeof n === "number" && Number.isSafeInteger(n) && n >= 0;

/** Only an official, completed result with a recorded football score belongs in the career recap. */
export function recordedMatch(match: OnlineMatchHistoryEntry): RecordedMatch | null {
  if (match.status !== "completed" || !whole(match.myScore) || !whole(match.opponentScore) || match.myScore > 99 || match.opponentScore > 99) return null;
  const scored = match.myScore, conceded = match.opponentScore;
  return { match, scored, conceded, outcome: scored > conceded ? "win" : scored < conceded ? "loss" : "draw" };
}

/** The server supplies at most its recent history, newest first. Never infer older matches,
 * assign a season to a historical match, or count duplicates, disputes and cancellations. */
export function careerHistory(history: readonly OnlineMatchHistoryEntry[]) {
  const seen = new Set<string>();
  const matches = history.filter((m) => { if (!m.id || seen.has(m.id)) return false; seen.add(m.id); return true; });
  const recorded = matches.map(recordedMatch).filter((m): m is RecordedMatch => m !== null);
  const form = recorded.slice(0, 5).reverse();
  const record = { wins: 0, draws: 0, losses: 0 };
  let scored = 0, conceded = 0;
  for (const result of recorded) {
    if (result.outcome === "win") record.wins++;
    else if (result.outcome === "draw") record.draws++;
    else record.losses++;
    scored += result.scored; conceded += result.conceded;
  }
  let streak: { outcome: ResultOutcome; count: number; atLeast: boolean } | null = null;
  for (const match of matches) {
    if (match.status !== "completed") continue;
    const result = recordedMatch(match);
    // Missing a completed score is a boundary: the current run cannot be inferred beyond it.
    if (!result) break;
    if (!streak) streak = { outcome: result.outcome, count: 1, atLeast: true };
    else if (streak.outcome === result.outcome) streak.count++;
    else { streak.atLeast = false; break; }
  }
  return { matches, recorded: recorded.length, form, record, scored, conceded, streak };
}

/** The seasonal rating is independent of the recent match window. The server may not yet have
 * any ranked result: show that explicitly rather than treating its default Elo as progress. */
export function careerSeason(rating: OnlineRating | null | undefined) {
  if (!rating || !whole(rating.season) || rating.season < 1 || !whole(rating.elo)
      || !whole(rating.wins) || !whole(rating.draws) || !whole(rating.losses)) return null;
  const played = rating.wins + rating.draws + rating.losses;
  if (!Number.isSafeInteger(played)) return null;
  return { ...rating, played, winRate: played ? rating.wins / played : null };
}
