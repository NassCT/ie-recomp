// The wiki's index (roadmap 4.10): what each place, player, item and shop leads to.
import type { World, WorldPerson, WorldPlace, WorldPlayer, WorldShop } from "../data/types";

export interface WikiIndex {
  places: Map<string, WorldPlace>;
  items: Map<number, string>;
  techniques: Map<number, string>;
  players: Map<number, WorldPlayer>;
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

/** `points`: the names of the points found in chests, which the game keeps as items without a name. */
export function indexWorld(w: World, points: { money: string; friendship: string }): WikiIndex {
  const waiting = new Map<string, WorldPlayer[]>();
  for (const p of w.players) for (const place of new Set(p.spots.map((s) => s.place))) push(waiting, place, p);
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
  return {
    places: new Map(w.places.map((p) => [p.id, p])),
    items: new Map(w.items.map((i) => [i.id, i.kind === "money" || i.kind === "friendship" ? points[i.kind] : i.name])),
    techniques: new Map(w.techniques),
    players: new Map(w.players.map((p) => [p.uid, p])),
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

/** The region of a shop, when its name does not say where it is ("Footech - Nara"): IE3 has the same
 *  three shops in each quarter. */
export function shopRegion(index: WikiIndex, shop: WorldShop): string {
  return (!shop.name.includes(" - ") && shop.place && index.places.get(shop.place)?.region) || "";
}

/** The items the wiki lists: a record in no chest and no shop, under the name of one that is, is a spare of the game. */
export function listedItems(w: World, index: WikiIndex): World["items"] {
  const found = (id: number) => index.chests.has(id) || index.sellers.has(id);
  const known = new Set(w.items.filter((i) => found(i.id)).map((i) => index.items.get(i.id)));
  return w.items.filter((i) => found(i.id) || !known.has(index.items.get(i.id)));
}

/** The players in the order the wiki lists them: those with a place first, by name. */
export function listedPlayers(w: World): WorldPlayer[] {
  return [...w.players].sort((a, b) => Number(!a.spots.length) - Number(!b.spots.length) || a.name.localeCompare(b.name));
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
