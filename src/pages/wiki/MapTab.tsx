// The map: every place by region, and who and what is in the one chosen.
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Chip, Face, FaceTile, Find, itemIcons } from "../../components/game";
import { Icon, LineIcon } from "../../icons/Icon";
import { VirtualList } from "../../components/VirtualList";
import { foldQuery } from "../../lib/virtualList";
import { firstPlace, itemPicture, placesOf, playerLabel, regionsOf, spotsOf } from "../../lib/wiki";
import type { WorldPlace } from "../../data/types";
import { Group, Line, PlaceMap, type Pin } from "./parts";
import { useKept, useWiki } from "./context";

const layers = ["player", "person", "chest", "exit"] as const;
const layerIcons = { player: "player", person: "person", chest: "chest", exit: "exit" } as const;

export function MapTab() {
  const { t, i18n } = useTranslation();
  const { world, index, at, go, pick, jump, nameOf, regionOf, itemName } = useWiki();
  const [query, setQuery] = useKept("map.query", "");
  const [hidden, setHidden] = useKept<string[]>("map.hidden", []);
  const [near, setNear] = useState<string | null>(null);
  const regions = useMemo(() => regionsOf(world), [world]);
  const place = index.places.get(String(at.id)) ?? firstPlace(world, index);
  // The region of the place shown is open; the others open when asked.
  const [opened, setOpened] = useKept<string[] | null>("map.opened", null);
  const open = opened ?? (place ? [place.region] : []);
  // A link leads here: the place's region opens, and the search box empties when it hides the place.
  useEffect(() => {
    if (!jump || !place) return;
    if (query && !foldQuery(`${nameOf(place.id)} ${place.region}`).includes(foldQuery(query))) setQuery("");
    if (!open.includes(place.region)) setOpened([...open, place.region]);
    setNear(null);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [jump]);
  const regionName = (name: string) => name || t("wiki.otherPlaces");

  const q = foldQuery(query);
  type Row = { region: string; count: number } | { place: WorldPlace };
  const rows = useMemo((): Row[] => regions.flatMap(({ name, places }): Row[] => {
    const shown = q ? places.filter((p) => foldQuery(`${nameOf(p.id)} ${name}`).includes(q)) : places;
    if (!shown.length) return [];
    const list = q || regions.length === 1 || open.includes(name) ? shown.map((p) => ({ place: p })) : [];
    return regions.length === 1 ? list : [{ region: name, count: shown.length }, ...list];
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }), [regions, q, opened, place, nameOf]);
  // The list goes to the place once its region is open.
  const [reveal, setReveal] = useState<{ index: number } | null>(null);
  const shownFor = useRef(-1);
  useEffect(() => {
    const row = rows.findIndex((r) => "place" in r && r.place === place);
    if (shownFor.current === jump || row < 0) return;
    shownFor.current = jump;
    setReveal({ index: row });
  }, [jump, rows, place]);
  const toggle = (name: string) => setOpened(open.includes(name) ? open.filter((r) => r !== name) : [...open, name]);

  const here = useMemo(() => {
    if (!place) return null;
    const waiting = [...(index.waiting.get(place.id) ?? [])].filter((p) => p.position).sort((a, b) => a.name.localeCompare(b.name, i18n.language));
    return { waiting, spots: spotsOf(place.id, waiting), people: index.people.get(place.id) ?? [], shops: index.counters.get(place.id) ?? [], exits: [...new Set(place.exits.map((e) => e.to))] };
  }, [place, index, i18n.language]);
  // The same number can be a player to recruit and a character of the story: the one who is here.
  const both = at.who === undefined ? [] : [world.people.find((p) => p.uid === at.who), index.players.get(at.who)].flatMap((p) => p ?? []);
  const looked = both.find((p) => p.spots.some((s) => s.place === place?.id)) ?? both[0];
  const lookedPlaces = looked ? placesOf(looked) : [];

  const pins = useMemo((): Pin[] => {
    if (!place || !here) return [];
    const show = (k: Pin["kind"]) => !hidden.includes(k);
    const times = (n: number) => (n > 1 ? ` × ${n}` : "");
    return [
      ...(show("player") ? here.spots.map(({ key, at: point, players }): Pin => {
        const one = players.find((p) => p.uid === at.who) ?? players[0];
        const on = near === key || players.some((p) => p.uid === at.who);
        return players.length === 1 ? { key, kind: "player", at: point, title: playerLabel(one.name, index.teams.get(one.uid)?.[0]?.name), uid: one.uid, element: one.element, on, act: () => go({ tab: "players", id: one.uid }) }
          : { key, kind: "player", at: point, count: players.length, uid: one.uid, element: one.element, title: t("editor.members", { count: players.length }), on, act: () => setNear(near === key ? null : key) };
      }) : []),
      ...(show("person") ? here.people.flatMap((p) => p.spots.filter((s) => s.place === place.id).map((s, i): Pin => ({ key: `p${i}-${p.uid}`, kind: "person", at: s.at, title: p.name, uid: p.uid, on: p.uid === at.who, act: () => pick({ ...at, id: place.id, who: p.uid === at.who ? undefined : p.uid }) }))) : []),
      ...(show("exit") ? place.exits.map((e, i): Pin => ({ key: `e${i}`, kind: "exit", at: e.at, title: nameOf(e.to), act: () => go({ tab: "map", id: e.to }) })) : []),
      ...(show("chest") ? place.chests.map((c, i): Pin => ({ key: `c${i}`, kind: "chest", at: c.at, title: itemName(c.item) + times(c.count), act: () => go({ tab: "items", id: c.item }) })) : []),
    ];
  }, [place, here, hidden, near, at, index, go, pick, nameOf, itemName, t]);

  if (!place || !here) return null;
  const counts = { player: here.waiting.length, person: here.people.length, chest: place.chests.length, exit: here.exits.length };
  const spot = here.spots.find((s) => s.key === near);
  const kindOf = (id: number) => world.items.find((i) => i.id === id)?.kind ?? "";
  return (
    <div className="wk-body wk-atlas">
      <div className="vp wk-list">
        <Find value={query} label={t("wiki.findPlace")} onChange={setQuery} />
        <VirtualList items={rows} itemHeight={34} gap={4} className="wk-rows" innerClassName="wk-lines" resetKey={query} reveal={query ? null : reveal} empty={<p className="note">{t("editor.none")}</p>}
          getKey={(r) => ("place" in r ? r.place.id : `region:${r.region}`)} renderItem={(r) => ("place" in r ? (
            <Line on={r.place.id === place.id} onClick={() => { setNear(null); pick({ tab: "map", id: r.place.id }); }}
              note={<>{r.place.chests.length > 0 && <span><Icon name="chest" />{r.place.chests.length}</span>}{!!index.waiting.get(r.place.id)?.length && <span><Icon name="player" />{index.waiting.get(r.place.id)!.length}</span>}</>}>{nameOf(r.place.id)}</Line>
          ) : (
            <button type="button" className="wk-region" aria-expanded={open.includes(r.region)} onClick={() => toggle(r.region)}><LineIcon name="chev" className={open.includes(r.region) || q ? "down" : ""} />{regionName(r.region)}<small>{r.count}</small></button>
          ))} />
      </div>
      <div className="wk-view">
        <div className="wk-head"><h2>{nameOf(place.id)}</h2>{place.region && <small>{place.region}</small>}
          {place.map && <div className="chips">{layers.filter((k) => counts[k] > 0).map((k) => <Chip key={k} on={!hidden.includes(k)} icon={layerIcons[k]} title={t(`wiki.layers.${k}`)}
          onClick={() => setHidden(hidden.includes(k) ? hidden.filter((h) => h !== k) : [...hidden, k])}>{counts[k]}</Chip>)}</div>}</div>
        {place.map ? <PlaceMap id={place.id} name={nameOf(place.id)} pins={pins} /> : <div className="wk-map wk-nomap"><Icon name="map" />{t("wiki.noMap")}</div>}
      </div>
      <div className="vp wk-side" key={place.id}>
        {looked && <div className="wk-looked"><Face uid={looked.uid} /><div><b>{looked.name}</b><small>{t(lookedPlaces.length > 1 ? "wiki.personOneOf" : "wiki.personHere")}</small>
          {lookedPlaces.length > 1 && <div className="chips">{lookedPlaces.map((id) => <Chip key={id} on={id === place.id} onClick={() => pick({ tab: "map", id, who: looked.uid })}>{nameOf(id)}</Chip>)}</div>}</div></div>}
        {here.waiting.length > 0 && <Group title={t("wiki.waiting")} count={(spot?.players ?? here.waiting).length} side={spot && <Chip onClick={() => setNear(null)}>{t("wiki.showAll")}</Chip>}>
          <div className="tiles">{(spot?.players ?? here.waiting).map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} corner={p.search ? t("wiki.lv", { level: p.search[0] }) : null} onClick={() => go({ tab: "players", id: p.uid })} />)}</div></Group>}
        {here.people.length > 0 && <Group title={t("wiki.people")} count={here.people.length}>
          <div className="lns two">{here.people.map((p) => <button key={p.uid} type="button" className={`who${p.uid === at.who ? " selected" : ""}`} onClick={() => pick({ tab: "map", id: place.id, who: p.uid === at.who ? undefined : p.uid })}><Face uid={p.uid} /><b>{p.name}</b></button>)}</div></Group>}
        {here.shops.length > 0 && <Group title={t("editor.shops")}><div className="lns">{here.shops.map((s) => <Line key={s.id} icon="shop" note={t("editor.itemCount", { count: s.items.length })} onClick={() => go({ tab: "items", shop: s.id })}>{s.name || `#${s.id}`}</Line>)}</div></Group>}
        {place.chests.length > 0 && <Group title={t("wiki.chests")} count={place.chests.length}><div className="lns">{place.chests.map((c, i) => <Line key={i} icon={itemIcons[kindOf(c.item)] ?? "chest"} picture={itemPicture(world, c.item)} note={c.count > 1 ? `× ${c.count}` : ""} onClick={() => go({ tab: "items", id: c.item })}>{itemName(c.item)}</Line>)}</div></Group>}
        {here.exits.length > 0 && <Group title={t("wiki.exits")}><div className="lns">{here.exits.map((id) => <Line key={id} icon="exit" note={regionOf(id) !== place.region && regionOf(id)} onClick={() => go({ tab: "map", id })}>{nameOf(id)}</Line>)}</div></Group>}
      </div>
    </div>
  );
}
