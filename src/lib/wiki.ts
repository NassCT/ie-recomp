// The wiki's index (roadmap 4.10): what each place, player, item and shop leads to.
import type { Item, World, WorldMove, WorldItemDetail, WorldPerson, WorldPlace, WorldPlayer, WorldShop, WorldTeam } from "../data/types";

export interface WikiIndex {
  places: Map<string, WorldPlace>;
  items: Map<number, string>;
  moves: Map<number, WorldMove>;
  /** Who learns each technique, and at what level (100: not by level). */
  learners: Map<number, { player: WorldPlayer; level: number }[]>;
  /** The manuals that teach each technique. */
  manuals: Map<number, Item[]>;
  /** The teams each player plays in. */
  teams: Map<number, WorldTeam[]>;
  players: Map<number, WorldPlayer>;
  /** Players after safely merging empty/no-move duplicates and omitting empty ambiguous placeholders. */
  roster: WorldPlayer[];
  /** Who may wait in each place. */
  waiting: Map<string, WorldPlayer[]>;
  /** The characters of the story who stand in each place. */
  people: Map<string, WorldPerson[]>;
  /** The shops of each place. */
  counters: Map<string, WorldShop[]>;
  /** Where each item is: the places whose chests hold it (how many there) and the shops that sell it. */
  chests: Map<number, { place: string; count: number }[]>;
  sellers: Map<number, WorldShop[]>;
  /** The number shown after the name of places of a region that share it ("Lost Path 3"), 0: none. */
  numbers: Map<string, number>;
}

const push = <K, V>(m: Map<K, V[]>, k: K, v: V) => { const l = m.get(k); if (l) l.push(v); else m.set(k, [v]); };
const normName = (s: string) => s.trim().toLocaleLowerCase();

/** The techniques a player can get. The DS games keep a second copy of those of a chain of shots or of a blocked
 *  shot, with another scene for the middle of the action: nobody learns it and no manual teaches it, so beside
 *  the one of the same name that is taught it is only the same line twice. */
export function taughtMoves(w: Pick<World, "techniques" | "players" | "items">): WorldMove[] {
  const taught = new Set([...w.players.flatMap((p) => p.techniques.map(([id]) => id)), ...w.items.filter((i) => i.kind === "manual").map((i) => i.value)]);
  const name = (m: WorldMove) => `${m.kind}\n${normName(m.name)}`;
  const names = new Set(w.techniques.filter((m) => taught.has(m.id)).map(name));
  const left = w.techniques.filter((m) => taught.has(m.id) || !names.has(name(m)));
  // Of two alike that nobody learns, one line is enough too.
  const like = (m: WorldMove) => `${name(m)}\n${m.element}\n${m.power}\n${m.tp}`, seen = new Set<string>();
  return left.filter((m) => taught.has(m.id) || (!seen.has(like(m)) && seen.add(like(m))));
}

/** A line of the list: a technique, and the other half of one that two players do, each with an element
 *  ("Blizzard enflammé", fire and wind): the same scene and the same power under two numbers. */
export interface MoveLine { id: number; move: WorldMove; all: WorldMove[] }
export function moveLines(moves: readonly WorldMove[]): MoveLine[] {
  const lines = new Map<string, MoveLine>();
  for (const move of moves) {
    const key = move.players > 1 ? [move.kind, normName(move.name), move.power, move.tp, move.players].join("\n") : String(move.id);
    const line = lines.get(key);
    if (line) line.all.push(move); else lines.set(key, { id: move.id, move, all: [move] });
  }
  return [...lines.values()];
}

/** Display label for a player with their team in parentheses when known ("Axel Blaze (Raimon)"). */
export function playerLabel(name: string, team?: string): string {
  return team ? `${name} (${team})` : name;
}

/** Resolve direct connection nodes through the merged roster, without self-links or duplicates. */
export function relatedPlayers(index: WikiIndex, player: WorldPlayer): WorldPlayer[] {
  return Array.from(new Map((player.relationLinks ?? []).flatMap((uid) => {
    const other = index.players.get(uid);
    return other && other.uid !== player.uid ? [[other.uid, other] as const] : [];
  })).values());
}

/** Match compatible forms only within the same edition. */
function compatibleForm(dup: WorldPlayer, primary: WorldPlayer): boolean {
  return dup.edition === primary.edition && (!dup.position
    || (dup.position === primary.position
      && (!dup.element || !primary.element || dup.element === primary.element)
      && dup.female === primary.female));
}

const zeroRanges = (p: WorldPlayer) => p.stats.length === 9 && p.stats.every(([base, top]) => base === 0 && top === 0);

/** IE3 includes named, unplayable records with all nine stat ranges zero. Only
 *  records without any team, location or recruitment evidence are placeholders. */
function emptyIe3Placeholder(p: WorldPlayer, teams: Map<number, WorldTeam[]>): boolean {
  return !!p.position && p.techniques.length === 0 && zeroRanges(p)
    && !teams.get(p.uid)?.length && p.spots.length === 0 && !p.search && !p.recruitment
    && !p.relationLinks?.length && !p.relationConditions?.length;
}

const hasStats = (p: WorldPlayer) => p.stats.some(([base, top]) => base !== 0 || top !== 0);

/** Merges empty/no-move duplicate entries (e.g. IE1 NPC Nelly duplicate) into the single
 *  move-bearing record sharing the same name when compatible and unambiguous. Leaves distinct
 *  versions (e.g. two players with moves) and conflicting records separate. An empty IE3
 *  placeholder with several real counterparts is hidden from the roster, but its exact UID
 *  remains accessible: there is no evidence for a particular redirect. */
function mergeDuplicatePlayers(
  rawPlayers: readonly WorldPlayer[],
  teams: Map<number, WorldTeam[]>,
  game: string,
): { roster: WorldPlayer[]; players: Map<number, WorldPlayer> } {
  const groups = new Map<string, WorldPlayer[]>();
  for (const p of rawPlayers) {
    const key = normName(p.name);
    if (!key || key === "???") continue;
    push(groups, key, p);
  }
  const mergedByUid = new Map<number, WorldPlayer>();
  const dropped = new Map<number, number>(); // dup uid -> primary uid
  const hidden = new Map<number, WorldPlayer>(); // ambiguous placeholders keep their exact identity
  for (const group of groups.values()) {
    if (group.length < 2) continue;
    const withMoves = group.filter((p) => p.position && p.techniques.length > 0);
    if (withMoves.length !== 1) {
      if (game === "ie3" && withMoves.length > 1) {
        for (const dup of group) {
          if (emptyIe3Placeholder(dup, teams) && withMoves.filter((p) => compatibleForm(dup, p) && hasStats(p)).length > 1) {
            hidden.set(dup.uid, dup);
          }
        }
      }
      continue;
    }
    const primary = withMoves[0];
    const primaryTeams = teams.get(primary.uid) ?? [];
    const primaryTeamIds = new Set(primaryTeams.map((t) => t.id));
    let merged: WorldPlayer = primary;
    let changed = false;
    for (const dup of group) {
      if (dup === primary || dup.techniques.length > 0 || !compatibleForm(dup, primary)) continue;
      const placeholder = game === "ie3" && hasStats(primary) && emptyIe3Placeholder(dup, teams);
      // A zero table alone is not evidence that two records are the same player.
      if (game === "ie3" && zeroRanges(dup) && !placeholder) continue;
      const dupTeams = teams.get(dup.uid) ?? [];
      if (dupTeams.length > 0 && dup.stats.length > 0 && !dupTeams.every((t) => primaryTeamIds.has(t.id))) continue;
      const sameStats = merged.stats.length === dup.stats.length
        && merged.stats.every(([a, b], i) => a === dup.stats[i][0] && b === dup.stats[i][1]);
      if (!placeholder && dup.stats.length > 0 && merged.stats.length > 0 && !sameStats) continue;
      // Merge useful fields from the empty duplicate into the playable primary record.
      const spots = [...merged.spots];
      for (const s of dup.spots) {
        if (!spots.some((x) => x.place === s.place && x.at?.[0] === s.at?.[0] && x.at?.[1] === s.at?.[1])) {
          spots.push(s);
        }
      }
      const cleanNick = (s: string) => { const t = s.trim(); return t === "???" ? "" : t; };
      const nickname = cleanNick(merged.nickname) || cleanNick(dup.nickname);
      const seenAlias = new Set([merged.name, nickname].map(normName).filter(Boolean));
      const aliases: string[] = [];
      for (const a of [...(merged.aliases ?? []), ...(dup.aliases ?? []), dup.nickname]) {
        const trimmed = a.trim();
        const k = normName(trimmed);
        if (!trimmed || trimmed === "???" || seenAlias.has(k)) continue;
        seenAlias.add(k);
        aliases.push(trimmed);
      }
      merged = {
        ...merged,
        nickname,
        profile: merged.profile || dup.profile,
        ...(aliases.length ? { aliases } : {}),
        search: merged.search ?? dup.search,
        recruitment: merged.recruitment ?? dup.recruitment,
        relationLinks: [...new Set([...(merged.relationLinks ?? []), ...(dup.relationLinks ?? [])])],
        relationConditions: [...new Set([...(merged.relationConditions ?? []), ...(dup.relationConditions ?? [])])],
        stats: merged.stats.length ? merged.stats : dup.stats,
        growth: merged.stats.length ? merged.growth : dup.growth,
        spots,
      };
      for (const t of dupTeams) {
        if (!primaryTeamIds.has(t.id)) {
          primaryTeamIds.add(t.id);
          push(teams, primary.uid, t);
        }
      }
      dropped.set(dup.uid, primary.uid);
      changed = true;
    }
    if (changed) mergedByUid.set(primary.uid, merged);
  }
  const roster = rawPlayers.filter((p) => !dropped.has(p.uid) && !hidden.has(p.uid)).map((p) => mergedByUid.get(p.uid) ?? p);
  const players = new Map(roster.map((p) => [p.uid, p]));
  for (const [uid, placeholder] of hidden) players.set(uid, placeholder);
  for (const [dupUid, primaryUid] of dropped) {
    const primary = players.get(primaryUid);
    if (primary) players.set(dupUid, primary);
  }
  return { roster, players };
}

/** `points`: the names of the points found in chests, which the game keeps as items without a name. */
export function indexWorld(w: World, points: { money: string; friendship: string }): WikiIndex {
  const teams = new Map<number, WorldTeam[]>();
  for (const team of w.teams) for (const uid of new Set(team.players.map((p) => p.uid))) push(teams, uid, team);
  // Inazuma Eleven 3's teams borrow players from others (Mark Evans also plays for Kirkwood): theirs is the first where five
  // or more have a number close to their own, as the game numbers its players team by team.
  if (w.game === "ie3") for (const [uid, of] of teams) {
    const own = of.findIndex((team) => team.players.filter((p) => Math.abs(p.uid - uid) <= 16).length >= 5);
    if (own > 0) of.unshift(...of.splice(own, 1));
  }
  const { roster, players } = mergeDuplicatePlayers(w.players, teams, w.game);
  const waiting = new Map<string, WorldPlayer[]>();
  for (const p of roster) for (const place of new Set(p.spots.map((s) => s.place))) push(waiting, place, p);
  const people = new Map<string, WorldPerson[]>();
  for (const p of w.people) for (const place of new Set(p.spots.map((s) => s.place))) push(people, place, p);
  const counters = new Map<string, WorldShop[]>();
  const sellers = new Map<number, WorldShop[]>();
  for (const s of w.shops) {
    if (s.place) push(counters, s.place, s);
    for (const i of new Set(s.items)) push(sellers, i, s);
  }
  const chests = new Map<number, { place: string; count: number }[]>();
  const namesakes = new Map<string, string[]>();
  for (const p of w.places) {
    if (p.name) push(namesakes, `${p.region}\n${p.name}`, p.id);
    for (const c of p.chests) {
      const known = chests.get(c.item)?.find((x) => x.place === p.id);
      if (known) known.count += c.count;
      else push(chests, c.item, { place: p.id, count: c.count });
    }
  }
  const numbers = new Map<string, number>();
  for (const ids of namesakes.values()) if (ids.length > 1) ids.forEach((id, i) => numbers.set(id, i + 1));
  const learners: WikiIndex["learners"] = new Map();
  for (const player of roster) for (const [id, level] of player.techniques) push(learners, id, { player, level });
  const manuals = new Map<number, Item[]>();
  for (const i of w.items) if (i.kind === "manual") push(manuals, i.value, i);
  return {
    places: new Map(w.places.map((p) => [p.id, p])),
    items: new Map(w.items.map((i) => [i.id, i.kind === "money" || i.kind === "friendship" ? points[i.kind] : i.name])),
    moves: new Map(w.techniques.map((m) => [m.id, m])),
    learners, manuals, teams,
    players, roster,
    waiting, people, counters, chests, sellers, numbers,
  };
}

/** A place's name: numbered among its namesakes; one the game never names is said by what it leads to. */
export function placeName(index: WikiIndex, id: string, beside: (place: string) => string): string {
  const p = index.places.get(id);
  if (!p) return "";
  if (p.name) { const n = index.numbers.get(id); return n ? `${p.name} ${n}` : p.name; }
  const next = p.exits.map((e) => index.places.get(e.to)).find((x) => x?.name);
  return beside(next ? placeName(index, next.id, beside) : "?");
}

/** A technique's power; a talent's is a number the game keeps without using it as one. */
export const powerOf = (m: WorldMove): number => (m.kind === "skill" ? 0 : m.power);

/** The command's flag is distinct from its kind; DS and 3DS use different long-shot badges. */
export function moveBadge(move: WorldMove, game: string, language: string): string {
  return move.capability === "chain" ? "C" : move.capability === "block" ? "B" :
    move.capability === "long" ? (language.startsWith("fr") || (game === "ie2" && /^(it|es)/.test(language)) ? "T" : game === "ie3" ? "L" : "S") : "";
}

/** The region of a shop, when its name does not say where it is ("Footech - Nara"): IE3 has the same
 *  three shops in each quarter. */
export function shopRegion(index: WikiIndex, shop: WorldShop): string {
  return (!shop.name.includes(" - ") && shop.place && index.places.get(shop.place)?.region) || "";
}

/** The places of Tokyo that IE2's town map shows under one name, drawn in a picture ("Commerces"). */
const SHOPS_DISTRICT = ["mr02b08", "mr02b09"];

export interface ShopSpot { place: string; street: string; district: boolean; region: string; edition?: WorldShop["edition"]; after?: WorldShop["after"] }

/** Where each shop is, for the editor: its room, the street its door is in, and the town. */
export function shopPlaces(w: World): Map<number, ShopSpot> {
  const places = new Map(w.places.map((p) => [p.id, p])), out = new Map<number, ShopSpot>();
  for (const s of w.shops) {
    const p = s.place ? places.get(s.place) : undefined;
    if (!p || (!p.name && !p.region)) continue;
    // A room (mr02i02) has its door in a street (mr02b08); a counter outside is where it stands.
    const street = /^mr\d\di/.test(p.id) ? w.places.find((x) => /^mr\d\db/.test(x.id) && x.name && x.exits.some((e) => e.to === p.id)) : undefined;
    out.set(s.id, { place: p.name, street: street?.name ?? p.name, district: w.game === "ie2" && !!street && SHOPS_DISTRICT.includes(street.id), region: p.region, edition: s.edition, after: s.after });
  }
  return out;
}

/** "Rue commerçante, Commerces, Tokyo": the street, the district when the town map names it, the town unless the street says it. */
export const spotLine = (s: ShopSpot, district: string): string =>
  [s.street, s.district ? district : "", s.region && !s.street.includes(s.region) ? s.region : ""].filter(Boolean).join(", ");

/** The nine signed equipment statistics in their defined order; zero entries need no tag. */
export function itemBonuses(detail: WorldItemDetail | undefined): { index: number; value: number }[] {
  return (detail?.bonuses ?? []).slice(0, 9).flatMap((value, index) => Number.isInteger(value) && value !== 0 ? [{ index, value }] : []);
}

/** The real cartridge icon, if this item has a decoded image. */
export function itemPicture(world: Pick<World, "itemArt">, id: number): string | undefined {
  const number = world.itemArt?.byItem[id];
  return number === undefined ? undefined : world.itemArt?.images[number];
}

/** The pictures of the manuals: a technique's own, under its number (Inazuma Eleven tells their strength
 *  apart), and the plainest of each kind, under its name, for the techniques no manual teaches. */
export function manualSigns(w: Pick<World, "items" | "itemArt" | "techniques">): Record<string, string> {
  const kinds = new Map(w.techniques.map((m) => [m.id, m.kind])), plainest = new Map<string, number>(), out: Record<string, string> = {};
  for (const i of w.items) {
    const kind = i.kind === "manual" ? kinds.get(i.value) : undefined, picture = kind && itemPicture(w, i.id);
    if (!kind || !picture) continue;
    out[i.value] ??= picture;
    const number = w.itemArt!.byItem[i.id];
    if (number < (plainest.get(kind) ?? Infinity)) { plainest.set(kind, number); out[kind] = picture; }
  }
  return out;
}

/** The items the wiki lists: a record in no chest and no shop, under the name of one that is, is a spare of the game. */
export function listedItems(w: World, index: WikiIndex): World["items"] {
  const found = (id: number) => index.chests.has(id) || index.sellers.has(id);
  const known = new Set(w.items.filter((i) => found(i.id)).map((i) => index.items.get(i.id)));
  return w.items.filter((i) => found(i.id) || !known.has(index.items.get(i.id)));
}

export type PlayerOrder = "game" | "name" | "level" | "cost" | "strength";
export type PlayerEdition = "" | "fire" | "ice" | "shared";
export type RecruitPlanFilter = "all" | "pending" | "done";
export interface PlayerFilter { query: string; position: WorldPlayer["position"]; element: WorldPlayer["element"]; region: string; recruit: boolean; order: PlayerOrder; edition?: PlayerEdition; favoriteOnly?: boolean; plan?: RecruitPlanFilter }

/**
 * Base statistics only: level1 + floor((level99 - level1) * cartridge_percentage / 100).
 * A missing curve is not approximated. A decreasing cartridge record has known endpoints,
 * but the game rounding of a negative intermediate delta has not been verified.
 */
export function previewStats(world: World, player: WorldPlayer, level: number): (number | undefined)[] | undefined {
  if (!Number.isInteger(level) || level < 1 || level > 99 || player.stats.length !== 9 || player.growth?.length !== 9) return undefined;
  const percentages = player.growth.map((curve) => world.statCurves?.[curve]?.[level - 1]);
  if (percentages.some((p) => p === undefined || !Number.isInteger(p) || p < 0 || p > 100)) return undefined;
  return player.stats.map(([from, to], i) => {
    const pct = percentages[i]!;
    if (pct === 0) return from;
    if (pct === 100) return to;
    if (to < from) return undefined;
    return from + Math.floor((to - from) * pct / 100);
  });
}

/** What a player is worth at level 99: the seven statistics together. */
export const strength = (p: WorldPlayer): number => p.stats.slice(2).reduce((sum, [, top]) => sum + top, 0);

/** The players the filter keeps, in its order. Without a position, it is a character of the story: never here.
 *  `query` is already folded (foldQuery), and `fold` folds the names the same way. */
export function listedPlayers(_w: World, index: WikiIndex, f: PlayerFilter, fold: (s: string) => string, favorites: ReadonlySet<number> = new Set(), marked: ReadonlySet<number> = new Set()): WorldPlayer[] {
  const list = index.roster.filter((p) => p.position
    && (!f.position || p.position === f.position) && (!f.element || p.element === f.element)
    && (!f.edition || (f.edition === "shared" ? !p.edition : p.edition === f.edition))
    && (!f.favoriteOnly || favorites.has(p.uid))
    && (!f.favoriteOnly || !f.plan || f.plan === "all" || (p.spots.length > 0 && (f.plan === "done") === marked.has(p.uid)))
    && (!f.recruit || p.spots.length > 0) && (!f.region || p.spots.some((s) => index.places.get(s.place)?.region === f.region))
    && (!f.query || fold([p.name, p.nickname, ...(p.aliases ?? [])].join(" ")).includes(f.query)));
  const byName = (a: WorldPlayer, b: WorldPlayer) => a.name.localeCompare(b.name);
  if (f.order === "game") list.sort((a, b) => a.uid - b.uid);
  if (f.order === "name") list.sort(byName);
  if (f.order === "level") list.sort((a, b) => (a.search?.[0] ?? 999) - (b.search?.[0] ?? 999) || byName(a, b));
  if (f.order === "cost") {
    const cost = (p: WorldPlayer) => p.search?.[1] || Number.MAX_SAFE_INTEGER;
    list.sort((a, b) => cost(a) - cost(b) || byName(a, b));
  }
  if (f.order === "strength") list.sort((a, b) => strength(b) - strength(a) || byName(a, b));
  return list;
}

/** The regions of the game, in its order, each with its places: the ones the game never names last. */
export function regionsOf(w: World): { name: string; places: WorldPlace[] }[] {
  const out = new Map<string, WorldPlace[]>();
  for (const p of w.places) push(out, p.region, p);
  return [...out].map(([name, places]) => ({ name, places: [...places].sort((a, b) => Number(!a.name) - Number(!b.name)) }))
    .sort((a, b) => Number(!a.name) - Number(!b.name));
}

/** The places of a player or a character, each once. */
export const placesOf = (who: { spots: { place: string }[] }): string[] => [...new Set(who.spots.map((s) => s.place))];

/** The place the map opens on: the first of the game where players wait. */
export const firstPlace = (w: World, index: WikiIndex): WorldPlace | undefined => w.places.find((p) => p.map && index.waiting.has(p.id)) ?? w.places[0];

/** The average at level 99 of a team's first eleven, for one of the statistics. */
export function average(index: WikiIndex, team: WorldTeam, stat: number): number {
  const all = team.players.slice(0, 11).flatMap((p) => index.players.get(p.uid)?.stats[stat]?.[1] ?? []);
  return all.length ? Math.round(all.reduce((a, b) => a + b, 0) / all.length) : 0;
}

/** Moves boxes of one size (their centres, in pixels) apart until none covers another, inside `area`.
 *  "y": only up and down (the lines of a formation stay in line). */
export function separate(centres: readonly (readonly [number, number])[], box: [number, number], area: [number, number], only?: "y"): [number, number][] {
  const inside = (v: number, i: 0 | 1) => Math.min(area[i] - box[i] / 2, Math.max(box[i] / 2, v));
  const out = centres.map(([x, y]): [number, number] => [inside(x, 0), inside(y, 1)]);
  for (let round = 0; round < 80; round++) {
    let moved = false;
    for (let a = 0; a < out.length; a++) for (let b = a + 1; b < out.length; b++) {
      const dx = out[b][0] - out[a][0], dy = out[b][1] - out[a][1];
      const over = [box[0] - Math.abs(dx), box[1] - Math.abs(dy)];
      if (over[0] <= 0.5 || over[1] <= 0.5) continue;
      moved = true;
      const i = only === "y" || over[1] <= over[0] ? 1 : 0;
      const by = (over[i] / 2) * ((i ? dy : dx) < 0 ? -1 : 1);
      out[a][i] = inside(out[a][i] - by, i);
      out[b][i] = inside(out[b][i] + by, i);
    }
    if (!moved) break;
  }
  return out;
}

/** The points of a place's map where players wait, and who at each: many share the very same one. */
export function spotsOf(place: string, waiting: readonly WorldPlayer[]): { key: string; at: [number, number]; players: WorldPlayer[] }[] {
  const out = new Map<string, { key: string; at: [number, number]; players: WorldPlayer[] }>();
  for (const p of waiting) for (const s of p.spots) {
    if (s.place !== place || !s.at) continue;
    const key = `${place}@${s.at.join(",")}`;
    const known = out.get(key);
    if (!known) out.set(key, { key, at: s.at, players: [p] });
    else if (!known.players.includes(p)) known.players.push(p);
  }
  return [...out.values()];
}

/** Who plays the scene of a technique, as [player, team, kit]: the first of a team's line-up who learns it, their
 *  teammates (those who learn it too first), and the players of another team. `learners`: the first to learn it first. */
export function castOf(world: World, technique: number, learners: number[]): { ours: number[][]; theirs: number[][] } | null {
  const teams = world.teams.filter((t) => t.players.length > 1), learns = new Set(learners);
  if (!teams.length) return null;
  const uid = learners.find((u) => teams.some((t) => t.players.some((p) => p.uid === u)));
  const own = teams.find((t) => t.players.some((p) => p.uid === uid)) ?? teams[0], other = teams.find((t) => t !== own) ?? own;
  const role = (t: WorldTeam) => (p: WorldTeam["players"][number]) => [p.uid, t.id, p.position === "GK" ? 1 : 0];
  const keeps = world.techniques.find((m) => m.id === technique)?.kind === "catch";
  const rank = (p: WorldTeam["players"][number]) => (p.uid === uid ? 0 : uid === undefined && keeps && p.position === "GK" ? 0 : learns.has(p.uid) ? 1 : p.position === "GK" ? 3 : 2);
  return { ours: [...own.players].sort((a, b) => rank(a) - rank(b)).map(role(own)), theirs: other.players.filter((p) => p.position !== "GK").map(role(other)) };
}
