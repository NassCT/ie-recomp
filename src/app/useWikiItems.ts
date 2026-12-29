// What the search (Ctrl K) finds in the wiki: players, characters, teams, techniques, items and places.
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { SearchItem } from "../components/Search";
import { itemIcons, moveIcons } from "../components/game";
import type { World } from "../data/types";
import { facesOf } from "../lib/faces";
import { indexWorld, listedItems, placeName, placesOf } from "../lib/wiki";
import { loadWorld } from "../lib/world";
import type { WikiTarget } from "../pages/wiki/context";

/** `game`: the cartridge in use, null while the search is closed (nothing is read then). */
export function useWikiItems(game: string | null, open: (to: WikiTarget) => void): SearchItem[] {
  const { t, i18n } = useTranslation();
  const [read, setRead] = useState<{ key: string; world: World } | null>(null);
  const key = `${game} ${i18n.language}`;
  useEffect(() => {
    if (!game) return;
    let alive = true;
    facesOf(game);
    // No cartridge, or a game the wiki cannot read: the search does without it.
    loadWorld(game, i18n.language).then((world) => { if (alive) setRead({ key, world }); }).catch(() => {});
    return () => { alive = false; };
  }, [game, i18n.language, key]);
  const world = game && read?.key === key ? read.world : null;
  return useMemo((): SearchItem[] => {
    if (!world) return [];
    const index = indexWorld(world, { money: "", friendship: "" });
    const nameOf = (id: string) => placeName(index, id, (place) => t("wiki.beside", { place }));
    const item = (id: string, group: string, label: string, hint: string, to: WikiTarget, more: Partial<SearchItem>): SearchItem => ({ id: `wiki:${id}`, group, label, hint, many: true, icon: "map", run: () => open(to), ...more });
    const teams = (uid: number) => (index.teams.get(uid) ?? []).slice(0, 2).map((x) => x.name);
    return [
      ...index.roster.filter((p) => p.position).sort((a, b) => a.uid - b.uid).map((p) => item(`player:${p.uid}`, t("editor.players"), p.name, [t(`editor.positions.${p.position}`), ...teams(p.uid), p.edition && t(`games.${p.edition}`)].filter(Boolean).join(" · "), { tab: "players", id: p.uid }, { face: { uid: p.uid, element: p.element }, keywords: [p.nickname, ...(p.aliases ?? [])].filter(Boolean).join(" ") })),
      ...world.people.filter((p) => p.spots.length).map((p) => item(`person:${p.uid}`, t("wiki.people"), p.name, placesOf(p).map(nameOf).join(" · "), { tab: "map", id: p.spots[0].place, who: p.uid }, { face: { uid: p.uid, element: "" } })),
      ...world.teams.map((x) => item(`team:${x.id}`, t("editor.teams"), x.name, [x.formation, x.edition && t(`games.${x.edition}`)].filter(Boolean).join(" · "), { tab: "teams", id: x.id }, { icon: "pitch" })),
      ...world.techniques.map((m) => item(`move:${m.id}`, t("wiki.moves"), m.name, t(`editor.kinds.${m.kind}`), { tab: "moves", id: m.id }, { icon: moveIcons[m.kind] ?? "technique" })),
      // A manual has its technique's name: the technique says where it is.
      ...listedItems(world, index).filter((i) => i.name && i.kind !== "manual").map((i) => item(`item:${i.id}`, t("editor.items"), i.name, t(`editor.itemKinds.${i.kind}`), { tab: "items", id: i.id }, { icon: itemIcons[i.kind] ?? "chest" })),
      ...world.places.filter((p) => p.name).map((p) => item(`place:${p.id}`, t("wiki.places"), nameOf(p.id), p.region, { tab: "map", id: p.id }, { icon: "map" })),
    ];
  }, [world, open, t]);
}
