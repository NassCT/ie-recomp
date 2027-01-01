// The editor's data (roadmap 4.3.b, 7.6), one shape for the three games. The DS editor's records (Rust
// editor.rs) are that shape; Inazuma Eleven 3's (editor_3ds.rs) are converted when they are read and
// converted back when they are saved.
import type { Editor3dsData, EditorData, Formation, Item, Match, Player, Player3ds, Rule, Shop, Team, Team3ds, Technique, Technique3ds, TechniqueKind3ds } from "../data/types";
import { sameValue } from "./editor3ds";

/** An Inazuma Eleven 3 player also has an experience curve (0: none). Without `stats`, the cartridge gives none. */
export type EditedPlayer = Player & { curve?: number };
export type EditedTeam = Team & { number?: number };
/** The records of each table. */
export interface Tables {
  players: EditedPlayer; teams: EditedTeam; matches: Match; techniques: Technique;
  items: Item; shops: Shop; rules: Rule; formations: Formation;
}
export type Kind = keyof Tables;
export type Lists = { [K in Kind]: Tables[K][] };
export const kinds: Kind[] = ["players", "teams", "formations", "matches", "rules", "techniques", "items", "shops"];

export interface Book {
  game: "ie1" | "ie2" | "ie3";
  /** The records as the mod makes them, and the game's own of those it changes. */
  now: Lists; original: Lists;
  /** Changed by the mod in a way not shown here: a name in another language (IE3). */
  elsewhere: Partial<Record<Kind, number[]>>;
  /** The formations: their names ("4-4-2") and their players' [role, x, y], the first one numbered 1. */
  formations: string[]; spots: [number, number, number][][];
  /** The team each number of a match is of, and the titles of the music. */
  opponents: [number, string][]; music: [number, string][];
  /** The mod was made by a launcher of before that made it less well: saving it again is enough. */
  again?: boolean;
  curves: { id: number; xp: number[]; players: number }[];
  /** IE3: the language of the players' names, those to choose from, and that of the other names. */
  names?: { lang: string; langs: string[]; text: string };
  /** IE3: items a shop can sell (itemsortlist.dat). Absent: any named item. */
  shopItems?: Set<number>;
  /** IE3: player uids named by each opponent team's match scenes (null: an unknown script). */
  scenePlayers?: Map<number, number[] | null>;
  /** What can be changed, and the largest values the tables keep. */
  can: Partial<Record<Kind, boolean>> & { techniqueNames: boolean };
  most: { name: number; short: number; points: number; stat: number; curve: [number, number]; tp: number; shopItems: number };
}

/** IE1 and IE2 add up to 50 by training to a stat, on one byte that starts again from 0 past 255 (Rust editor.rs STAT_MOST). */
const STAT_MOST = 205;

const japanese = (name: string) => /[\u3040-\u30ff\u4e00-\u9fff]/.test(name);
/** The items a translated cartridge left in Japanese: records the game keeps and never gives ("友情ポイント"). */
export function leftoverItems(items: readonly { id: number; name: string }[]): Set<number> {
  const kept = items.filter((i) => japanese(i.name));
  return new Set(kept.length * 2 < items.length ? kept.map((i) => i.id) : []);
}

export function bookOf(d: EditorData): Book {
  return {
    game: d.game ?? "ie2",
    now: { players: d.players, teams: d.teams, techniques: d.techniques, matches: d.matches ?? [], items: d.items ?? [], shops: d.shops ?? [], rules: d.rules ?? [], formations: d.formation_places ?? [] },
    original: { players: d.game_players, teams: d.game_teams, techniques: d.game_techniques, matches: d.game_matches ?? [], items: d.game_items ?? [], shops: d.game_shops ?? [], rules: d.game_rules ?? [], formations: d.game_formations ?? [] },
    elsewhere: {}, formations: d.formations, spots: d.formation_spots ?? [], opponents: d.team_numbers ?? [], music: d.music_titles ?? [], curves: [], again: d.again,
    can: { players: true, teams: true, techniques: true, matches: true, items: true, shops: true, rules: true, formations: true, techniqueNames: false },
    most: { name: 31, short: 31, points: 999, stat: STAT_MOST, curve: [0, 5], tp: 999, shopItems: 32 },
  };
}

type Triple = [number, number, number];

export function player3ds(p: Player3ds): EditedPlayer {
  const s = p.stats, row = (i: number): Triple => (s ? [s.values[i][0], s.values[i][1], s.growth[i]] : [0, 0, 0]);
  return {
    id: p.id, uid: p.uid, name: p.name, short: p.short, team: 0, position: p.position, element: p.element, female: p.female, curve: p.curve,
    fp: row(0), tp: row(1), stats: s ? s.values.slice(2).map((_, i) => row(i + 2)) : [], techniques: s ? s.techniques.map((x) => [x.id, x.level]) : [],
  };
}
export function backTo3ds(p: EditedPlayer): Player3ds {
  const rows = [p.fp, p.tp, ...p.stats];
  return {
    id: p.id, uid: p.uid, name: p.name, short: p.short, curve: p.curve ?? 0, position: p.position, element: p.element, female: p.female,
    ...(p.stats.length ? { stats: { values: rows.map((r): [number, number] => [r[0], r[1]]), growth: rows.map((r) => r[2]), techniques: p.techniques.map(([id, level]) => ({ id, level })) } } : {}),
  };
}
const technique3ds = ({ partners, ...x }: Technique3ds): Technique => ({ ...x, players: partners + 1 });
const techniqueTo3ds = ({ id, name, kind, element, tp, power, players }: Technique): Technique3ds => ({ id, name, kind: kind as TechniqueKind3ds, element, tp, power, partners: (players ?? 1) - 1 });
const teamTo3ds = (x: EditedTeam): Team3ds => ({ id: x.id, number: x.number ?? 0, name: x.name, formation: x.formation ?? 0, kit: x.kit ?? 0, captain: x.captain, places: x.places, equipment: x.equipment });

export function bookOf3ds(d: Editor3dsData): Book {
  const items = d.items ?? [], shops = d.shops ?? [], formations = d.formation_places ?? [], matches = d.matches ?? [], rules = d.rules ?? [];
  return {
    game: "ie3",
    now: { players: d.players.map(player3ds), teams: d.teams, techniques: d.techniques.map(technique3ds), matches, items, shops, rules, formations },
    original: { players: d.game_players.map(player3ds), teams: d.game_teams, techniques: d.game_techniques.map(technique3ds), matches: d.game_matches ?? [], items: d.game_items ?? [], shops: d.game_shops ?? [], rules: d.game_rules ?? [], formations: d.game_formations ?? [] },
    elsewhere: { players: d.changed_ids, teams: d.changed_teams, techniques: d.changed_techniques },
    formations: d.formations, spots: d.formation_spots, opponents: d.team_numbers ?? [], music: d.music_titles ?? [], curves: d.curves,
    names: { lang: d.lang, langs: d.langs, text: d.text_lang },
    shopItems: d.shop_items ? new Set(d.shop_items) : undefined,
    scenePlayers: d.scene_players ? new Map(d.scene_players) : undefined,
    can: {
      players: d.editable, teams: d.teams_editable, techniques: d.techniques_editable,
      matches: matches.length > 0, items: items.length > 0, shops: shops.length > 0, rules: rules.length > 0, formations: formations.length > 0,
      techniqueNames: d.techniques_editable,
    },
    most: { name: 27, short: 15, points: 255, stat: 255, curve: [1, 5], tp: 65535, shopItems: 35 },
  };
}
/** What the save commands take: every record the mod changes or that was changed here (Rust drops those like the game). */
export function savedLists(book: Book, edits: Edits): Lists {
  const of = <K extends Kind>(kind: K): Tables[K][] => {
    const mine = new Set(book.original[kind].map((x) => x.id)), changed = edits[kind];
    return (book.now[kind] as Tables[K][]).filter((x) => mine.has(x.id) || changed?.has(x.id)).map((x) => (changed?.get(x.id) as Tables[K] | undefined) ?? x);
  };
  return { players: of("players"), teams: of("teams"), techniques: of("techniques"), matches: of("matches"), items: of("items"), shops: of("shops"), rules: of("rules"), formations: of("formations") };
}
export const listsTo3ds = (l: Lists) => ({
  players: l.players.map(backTo3ds), techniques: l.techniques.map(techniqueTo3ds), teams: l.teams.map(teamTo3ds),
  items: l.items, shops: l.shops, formations: l.formations, matches: l.matches, rules: l.rules,
});

// ---------- What was changed here and is not saved yet ----------

type Rec = { id: number };
export type Edits = { readonly [K in Kind]?: ReadonlyMap<number, Rec> };
/** The changes, with those before (undo) and those taken back (redo). `mark`: what the last one was, and when. */
export interface Draft { edits: Edits; past: Edits[]; future: Edits[]; mark: { tag: string; at: number } }
export const emptyDraft: Draft = { edits: {}, past: [], future: [], mark: { tag: "", at: 0 } };

const MOST_STEPS = 200;
/** Changes of one field that follow each other within this time (a slider, a word typed) are undone together. */
const TOGETHER = 1200;

/** A new state of the changes; `tag` says which field it is of ("" never joins the one before). */
export function step(d: Draft, edits: Edits, tag: string, at: number): Draft {
  const joined = tag !== "" && d.mark.tag === tag && at - d.mark.at < TOGETHER && d.past.length > 0;
  return { edits, past: joined ? d.past : [...d.past.slice(1 - MOST_STEPS), d.edits], future: [], mark: { tag, at } };
}
export function undo(d: Draft): Draft {
  const last = d.past[d.past.length - 1];
  return last ? { edits: last, past: d.past.slice(0, -1), future: [d.edits, ...d.future], mark: emptyDraft.mark } : d;
}
export function redo(d: Draft): Draft {
  const next = d.future[0];
  return next ? { edits: next, past: [...d.past, d.edits], future: d.future.slice(1), mark: emptyDraft.mark } : d;
}

/** The changes with one record put, or taken off when it is as saved. */
export function withRecord(book: Book, edits: Edits, kind: Kind, record: Rec): Edits {
  const m = new Map(edits[kind]);
  const saved = (book.now[kind] as Rec[]).find((x) => x.id === record.id);
  if (saved && sameValue(saved, record)) m.delete(record.id); else m.set(record.id, record);
  return { ...edits, [kind]: m };
}

export const pendingCount = (edits: Edits) => kinds.reduce((n, k) => n + (edits[k]?.size ?? 0), 0);

/** The records that differ from the game's, saved or not. */
export function changedIds(book: Book, edits: Edits, kind: Kind): Set<number> {
  const game = new Map((book.original[kind] as Rec[]).map((x) => [x.id, x])), mine = edits[kind];
  const out = new Set((book.elsewhere[kind] ?? []).filter((id) => !game.has(id)));
  for (const x of book.now[kind] as Rec[]) {
    const before = game.get(x.id), now = mine?.get(x.id);
    if (before ? !sameValue(before, now ?? x) : now && !sameValue(x, now)) out.add(x.id);
  }
  return out;
}

// ---------- A team's places ----------

/** The places of the eleven who start, in the order of the formation: the shirts 1 to 11 say it where the
 *  list does not (a few teams of IE1; Rust world.rs `sides`). */
export function lineOf(places: readonly (readonly [number, number])[]): number[] {
  const first = places.slice(0, 11).map((_, i) => i);
  const shirts = first.map((i) => places[i][1]).sort((a, b) => a - b);
  return shirts.length === 11 && shirts.every((s, i) => s === i + 1) ? first.sort((a, b) => places[a][1] - places[b][1]) : first;
}

/** The shirts of a match, 1 to 16. In the three games the shirt is the place on the field (1: in goal): whoever wears a
 *  higher one, or another player's, is not in the match. */
export const SHIRTS = 16;

/** The shirts a place can take: those its own team wears, and the free ones where nobody would be missed on the field. */
export function shirtsFor(places: readonly (readonly [number, number])[], place: number): number[] {
  const [, own] = places[place], others = new Set(places.map(([uid, shirt], i) => (uid && i !== place ? shirt : 0)));
  const lost = own < 1 || own > SHIRTS || others.has(own);
  return Array.from({ length: SHIRTS }, (_, i) => i + 1).filter((n) => n === own || others.has(n) || place > 10 || lost);
}

/** A player takes a shirt, and its place with it: whoever wears it changes places with them. */
export function wearShirt(places: [number, number][], place: number, shirt: number): { places: [number, number][]; at: number } {
  const own = places[place][1];
  if (own === shirt) return { places, at: place };
  const worn = places.findIndex(([uid, s], i) => uid && i !== place && s === shirt);
  return worn < 0 ? { places: places.map((p, i) => (i === place ? [p[0], shirt] : p)), at: place } : { places: swapPlaces(places, place, worn), at: worn };
}

/** Two players change places; the shirt stays with the place. */
export function swapPlaces(places: [number, number][], a: number, b: number): [number, number][] {
  return places.map(([uid, shirt], i) => (i === a ? [places[b][0], shirt] : i === b ? [places[a][0], shirt] : [uid, shirt]));
}

/** A player put in a place: the one who is already in the team changes places, a new one wears a free shirt. */
export function putPlayer(places: [number, number][], place: number, uid: number): [number, number][] {
  const already = uid ? places.findIndex(([u]) => u === uid) : -1;
  if (already >= 0 && places[place][0]) return already === place ? places : swapPlaces(places, already, place);
  if (already >= 0) {
    // Into an empty place: nothing to change on the bench, and among the eleven the shirt goes along.
    if (place > 10) return places;
    const [here, theirs] = [places[place][1], places[already][1]];
    return places.map((p, i) => (i === place ? [uid, here || theirs] : i === already ? [0, here ? theirs : 0] : p));
  }
  const worn = new Set(places.map(([u, s], i) => (u && i !== place ? s : 0)));
  let shirt = uid ? places[place][1] : 0;
  if (uid && (!shirt || shirt > SHIRTS || worn.has(shirt))) for (shirt = 1; worn.has(shirt); shirt++);
  if (shirt > SHIRTS) shirt = 0;
  return places.map((p, i) => (i === place ? [uid, shirt] : p));
}
