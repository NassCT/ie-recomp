// Deferred helper: load wiki search records only if the existing gated search asks for them.
import type { TFunction } from "i18next";
import type { SearchItem } from "../components/Search";
import { itemIcons, moveIcons } from "../components/game";
import type { World } from "../data/types";
import { facesOf } from "../lib/faces";
import { indexWorld, listedItems, moveLines, placeName, placesOf } from "../lib/wiki";
import { loadWorld } from "../lib/world";
import type { WikiTarget } from "../pages/wiki/context";

export function loadSearchWorld(game: string, lang: string): Promise<World> {
  facesOf(game);
  return loadWorld(game, lang);
}

export function buildWikiSearchItems(world: World, open: (to: WikiTarget) => void, t: TFunction): SearchItem[] {
  const index = indexWorld(world, { money: "", friendship: "" });
  const nameOf = (id: string) => placeName(index, id, (place) => t("wiki.beside", { place }));
  const item = (id: string, group: string, label: string, hint: string, to: WikiTarget, more: Partial<SearchItem>): SearchItem => ({ id: `wiki:${id}`, group, label, hint, many: true, icon: "map", run: () => open(to), ...more });
  const teams = (uid: number) => (index.teams.get(uid) ?? []).slice(0, 2).map((x) => x.name);
  return [
    ...index.roster.filter((p) => p.position).sort((a, b) => a.uid - b.uid).map((p) => item(`player:${p.uid}`, t("editor.players"), p.name, [t(`editor.positions.${p.position}`), ...teams(p.uid), p.edition && t(`games.${p.edition}`)].filter(Boolean).join(" · "), { tab: "players", id: p.uid }, { face: { uid: p.uid, element: p.element }, keywords: [p.nickname, ...(p.aliases ?? [])].filter(Boolean).join(" ") })),
    ...world.people.filter((p) => p.spots.length).map((p) => item(`person:${p.uid}`, t("wiki.people"), p.name, placesOf(p).map(nameOf).join(" · "), { tab: "map", id: p.spots[0].place, who: p.uid }, { face: { uid: p.uid, element: "" } })),
    ...world.teams.map((x) => item(`team:${x.id}`, t("editor.teams"), x.name, [x.formation, x.edition && t(`games.${x.edition}`)].filter(Boolean).join(" · "), { tab: "teams", id: x.id }, { icon: "pitch" })),
    ...moveLines(world.techniques).map(({ move: m }) => item(`move:${m.id}`, t("wiki.moves"), m.name, t(`editor.kinds.${m.kind}`), { tab: "moves", id: m.id }, { icon: moveIcons[m.kind] ?? "technique" })),
    // A manual has its technique's name: the technique says where it is.
    ...listedItems(world, index).filter((i) => i.name && i.kind !== "manual").map((i) => item(`item:${i.id}`, t("editor.items"), i.name, t(`editor.itemKinds.${i.kind}`), { tab: "items", id: i.id }, { icon: itemIcons[i.kind] ?? "chest" })),
    ...world.places.filter((p) => p.name).map((p) => item(`place:${p.id}`, t("wiki.places"), nameOf(p.id), p.region, { tab: "map", id: p.id }, { icon: "map" })),
  ];
}
