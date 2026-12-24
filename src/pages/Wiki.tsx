import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Empty, PageTitle, Sk, Tag } from "../components/ui";
import { VirtualList } from "../components/VirtualList";
import { Icon, LineIcon, type FilledName } from "../icons/Icon";
import { worldData, worldMap } from "../data/source";
import type { Game, MapPoint, World } from "../data/types";
import { errorText } from "../lib/errors";
import { usePageKeys } from "../lib/nav";
import { foldQuery } from "../lib/virtualList";
import { indexWorld, listedItems, listedPlayers, placeName, shopRegion, spotsOf } from "../lib/wiki";

// The wiki (roadmap 4.10): the game's places with their maps, and where every player who can be
// scouted, character of the story, item and shop is. Everything is read from the player's own cartridge (Rust world.rs).

type Tab = "places" | "players" | "people" | "items" | "shops";
type Target = { tab: Tab; id: string | number };
type Row = { id: string | number; label: string; name: string; sub: string; search: string };
type Pin = { key: string; kind: "exit" | "chest" | "player" | "person"; at: MapPoint; title: string; count?: number; on?: boolean; act: () => void };

const tabs: [Tab, FilledName][] = [["places", "map"], ["players", "jersey"], ["people", "person"], ["items", "chest"], ["shops", "cart"]];
const pinIcons: Record<Pin["kind"], FilledName> = { exit: "exit", chest: "chest", player: "jersey", person: "person" };
const ROW_HEIGHT = 48;
const ROW_GAP = 5;
const MAP_SIZE = 256;

/** A map already read, by place: going back to it shows it at once. Emptied with the page. */
const pictures = new Map<string, string>();

/** A place's map with what is on it. */
function PlaceMap({ id, name, pins }: { id: string; name: string; pins: Pin[] }) {
  const [src, setSrc] = useState(pictures.get(id) ?? null);
  useEffect(() => {
    let alive = true;
    const known = pictures.get(id) ?? null;
    setSrc(known);
    if (!known) worldMap(id).then((s) => { if (alive) { pictures.set(id, s); setSrc(s); } }).catch((e) => console.error("Could not read the map", e));
    return () => { alive = false; };
  }, [id]);
  // Exits are on the very edge of some maps: the pins stay whole.
  const spot = (v: number) => `${Math.min(97, Math.max(3, (100 * v) / MAP_SIZE))}%`;
  return (
    <div className="wk-map" role="group" aria-label={name}>
      {src && <img src={src} alt="" draggable={false} />}
      {pins.map((p) => p.at && (
        <button key={p.key} type="button" className={`wk-pin wk-${p.kind}${p.on ? " on" : ""}`} title={p.title} aria-label={p.title} aria-pressed={p.count ? p.on : undefined}
          style={{ left: spot(p.at[0]), top: spot(p.at[1]) }} onClick={p.act}>{p.count ? <b>{p.count}</b> : <Icon name={pinIcons[p.kind]} />}</button>
      ))}
    </div>
  );
}

/** A line that leads to another record. */
function Link({ icon, children, note, onClick }: { icon: FilledName; children: ReactNode; note?: ReactNode; onClick: () => void }) {
  return <button type="button" className="wk-link" onClick={onClick}><Icon name={icon} /><span>{children}</span>{note != null && note !== "" && <small>{note}</small>}</button>;
}

export function Wiki({ game }: { game: Game }) {
  const { t, i18n } = useTranslation();
  const [world, setWorld] = useState<World | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tab, setTab] = useState<Tab>("places");
  const [query, setQuery] = useState("");
  const [chosen, setChosen] = useState<Partial<Record<Tab, string | number>>>({});
  const [trail, setTrail] = useState<Target[]>([]);
  // A new object at each link followed or step back: the list then shows the record it led to.
  const [jump, setJump] = useState<object | null>(null);
  // Many players wait at the very same point: its pin lists only them ("place@x,y").
  const [near, setNear] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    pictures.clear();
    worldData(i18n.language).then((w) => { if (alive) { setWorld(w); setError(null); } }).catch((e) => { if (alive) setError(e ?? "?"); });
    return () => { alive = false; };
  }, [game.id, i18n.language]);

  const index = useMemo(() => world && indexWorld(world, { money: t("saveEdit.money"), friendship: t("saveEdit.friendship") }), [world, t]);
  const nameOf = useCallback((id: string) => (index ? placeName(index, id, (place) => t("wiki.beside", { place })) : ""), [index, t]);
  const kindOf = useCallback((kind: string) => t(kind === "money" || kind === "friendship" ? "saveEdit.tabs.money" : `editor.itemKinds.${kind}`), [t]);
  const rows = useMemo((): Row[] => {
    if (!world || !index) return [];
    const row = (id: string | number, label: string, name: string, sub: string, more = ""): Row => ({ id, label, name, sub, search: foldQuery(`${name} ${more}`) });
    if (tab === "places") return world.places.map((p) => {
      const n = index.waiting.get(p.id)?.length ?? 0;
      const has = [p.chests.length && t("wiki.chestCount", { count: p.chests.length }), n && t("editor.members", { count: n })].filter(Boolean).join(" · ");
      return row(p.id, p.region, nameOf(p.id), has, p.region);
    });
    if (tab === "players") return listedPlayers(world).map((p) => row(p.uid, p.position, p.name, [...new Set(p.spots.map((s) => nameOf(s.place)))].join(" · ") || t("wiki.noPlace"), p.nickname));
    if (tab === "people") return [...world.people].sort((a, b) => a.name.localeCompare(b.name)).map((p) => row(String(p.uid), "", p.name, [...new Set(p.spots.map((s) => nameOf(s.place)))].join(" · ")));
    if (tab === "items") return listedItems(world, index).map((i) => {
      const places = (index.chests.get(i.id) ?? []).map((c) => nameOf(c.place)), shops = (index.sellers.get(i.id) ?? []).map((s) => s.name);
      return row(i.id, kindOf(i.kind), index.items.get(i.id) ?? "", [...new Set([...places, ...shops])].join(" · ") || t("wiki.noPlace"));
    });
    return world.shops.map((s) => {
      const region = shopRegion(index, s), sells = s.items.slice(0, 3).map((i) => index.items.get(i) ?? `#${i}`).join(", ");
      return row(s.id, t("editor.itemCount", { count: s.items.length }), s.name || `#${s.id}`, [region, sells].filter(Boolean).join(" · "), region);
    });
  }, [world, index, tab, nameOf, kindOf, t]);
  const q = foldQuery(query);
  const shown = useMemo(() => (q ? rows.filter((r) => r.search.includes(q)) : rows), [rows, q]);

  // What is shown on the right: the record chosen, else the first of the list.
  const current = shown.find((r) => r.id === chosen[tab])?.id ?? shown[0]?.id;
  const go = useCallback((to: Target) => {
    if (current !== undefined) setTrail((l) => [...l.slice(-49), { tab, id: current }]);
    setQuery("");
    setTab(to.tab);
    setChosen((c) => ({ ...c, [to.tab]: to.id }));
    setJump({});
  }, [current, tab]);
  const back = () => {
    const to = trail[trail.length - 1];
    if (!to) return false;
    setTrail((l) => l.slice(0, -1));
    setQuery("");
    setTab(to.tab);
    setChosen((c) => ({ ...c, [to.tab]: to.id }));
    setJump({});
    return true;
  };
  usePageKeys({ back });
  // Only when a link was followed: a row clicked is already in sight.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => jump && { index: shown.findIndex((r) => r.id === current) }, [jump]);
  useEffect(() => {
    if (!jump) return;
    // The link that had the keyboard's focus is gone with its panel: the record's row takes it.
    const frame = requestAnimationFrame(() => document.querySelector<HTMLElement>(".wk .ed-row.selected")?.focus({ preventScroll: true }));
    return () => cancelAnimationFrame(frame);
  }, [jump]);

  if (error != null) return (
    <>
      <PageTitle title={t("tabs.wiki")} />
      <div className="page"><Empty icon="map" title={t("wiki.unavailable")} text={errorText(error, t)} /></div>
    </>
  );
  if (!world || !index) return <PageTitle title={t("tabs.wiki")}>{t("editor.loading")}</PageTitle>;

  const place = tab === "places" ? index.places.get(String(current)) : undefined;
  const player = tab === "players" ? index.players.get(Number(current)) : undefined;
  const person = tab === "people" ? world.people.find((p) => String(p.uid) === current) : undefined;
  const item = tab === "items" ? world.items.find((i) => i.id === current) : undefined;
  const shop = tab === "shops" ? world.shops.find((s) => s.id === current) : undefined;
  const itemName = (id: number) => index.items.get(id) ?? `#${id}`;
  const times = (n: number) => (n > 1 ? `× ${n}` : "");
  const regionOf = (id: string) => index.places.get(id)?.region ?? "";
  const byName = new Intl.Collator(i18n.language).compare;

  const placeDetail = () => {
    if (!place) return null;
    const waiting = [...(index.waiting.get(place.id) ?? [])].sort((a, b) => byName(a.name, b.name));
    const spots = spotsOf(place.id, waiting);
    const people = index.people.get(place.id) ?? [];
    const pins: Pin[] = [
      ...spots.map(({ key, at, players }): Pin => (players.length === 1
        ? { key, kind: "player", at, title: players[0].name, act: () => go({ tab: "players", id: players[0].uid }) }
        : { key, kind: "player", at, count: players.length, title: t("editor.members", { count: players.length }), on: near === key, act: () => setNear(near === key ? null : key) })),
      ...people.flatMap((p) => p.spots.filter((s) => s.place === place.id).map((s, i): Pin => ({ key: `p${i}-${p.uid}`, kind: "person", at: s.at, title: p.name, act: () => go({ tab: "people", id: String(p.uid) }) }))),
      ...place.exits.map((e, i): Pin => ({ key: `e${i}`, kind: "exit", at: e.at, title: nameOf(e.to), act: () => go({ tab: "places", id: e.to }) })),
      ...place.chests.map((c, i): Pin => ({ key: `c${i}`, kind: "chest", at: c.at, title: `${itemName(c.item)} ${times(c.count)}`.trim(), act: () => go({ tab: "items", id: c.item }) })),
    ];
    const chosenSpot = spots.find((s) => s.key === near);
    const exits = [...new Set(place.exits.map((e) => e.to))];
    return (
      <>
        <div className={place.map ? "wk-place" : undefined}>
        {place.map ? <PlaceMap id={place.id} name={nameOf(place.id)} pins={pins} /> : <div className="ed-note">{t("wiki.noMap")}</div>}
        <div className="wk-side">
        {exits.length > 0 && <><div className="ed-sub">{t("wiki.exits")}</div><div className="wk-links">{exits.map((id) => <Link key={id} icon="exit" note={regionOf(id) !== place.region && regionOf(id)} onClick={() => go({ tab: "places", id })}>{nameOf(id)}</Link>)}</div></>}
        {people.length > 0 && <><div className="ed-sub">{t("wiki.people")}</div><div className="wk-links">{people.map((p) => <Link key={p.uid} icon="person" onClick={() => go({ tab: "people", id: String(p.uid) })}>{p.name}</Link>)}</div></>}
        {(index.counters.get(place.id) ?? []).length > 0 && <><div className="ed-sub">{t("editor.shops")}</div><div className="wk-links">{index.counters.get(place.id)!.map((s) => <Link key={s.id} icon="cart" onClick={() => go({ tab: "shops", id: s.id })}>{s.name}</Link>)}</div></>}
        {place.chests.length > 0 && <><div className="ed-sub">{t("wiki.chests")}</div><div className="wk-links">{place.chests.map((c, i) => <Link key={i} icon="chest" note={times(c.count)} onClick={() => go({ tab: "items", id: c.item })}>{itemName(c.item)}</Link>)}</div></>}
        </div>
        </div>
        {waiting.length > 0 && <>
          <div className="ed-sub wk-people">{t("wiki.waiting")}{chosenSpot && <Sk size="sm" onClick={() => setNear(null)}>{t("wiki.showAll")}</Sk>}</div>
          <div className="wk-links">{(chosenSpot?.players ?? waiting).map((p) => <Link key={p.uid} icon="jersey" note={p.position} onClick={() => go({ tab: "players", id: p.uid })}>{p.name}</Link>)}</div></>}
      </>
    );
  };

  /** The places where somebody may be, each with its map. */
  const spotList = (name: string, all: World["people"][number]["spots"], kind: Pin["kind"]) => (
    <div className="wk-side">
      {[...new Set(all.map((s) => s.place))].map((id) => (
        <div key={id} className="wk-spot">
          <Link icon="map" note={regionOf(id)} onClick={() => go({ tab: "places", id })}>{nameOf(id)}</Link>
          {index.places.get(id)?.map && <PlaceMap id={id} name={nameOf(id)}
            pins={all.filter((s) => s.place === id).map((s, i) => ({ key: `${i}`, kind, at: s.at, title: name, on: true, act: () => go({ tab: "places", id }) }))} />}
        </div>
      ))}
    </div>
  );

  const personDetail = () => person && (
    <div className={person.spots.some((s) => index.places.get(s.place)?.map) ? "wk-place" : undefined}>
      {spotList(person.name, person.spots, "person")}
      <div className="wk-side"><div className="ed-note">{t(person.spots.length > 1 ? "wiki.personOneOf" : "wiki.personHere")}</div></div>
    </div>
  );

  const playerDetail = () => {
    if (!player) return null;
    const places = [...new Set(player.spots.map((s) => s.place))];
    // A level without points: IE3's Connection System, whose price is not known, not the player search.
    const hint = places.length === 0 ? "wiki.playerNowhere"
      : player.search?.[1] === 0 ? "wiki.playerRelations"
      : player.spots.length > 1 ? "wiki.playerOneOf" : "wiki.playerHere";
    return (
      <>
        <div className={places.some((id) => index.places.get(id)?.map) ? "wk-place" : undefined}>
          {places.length > 0 && spotList(player.name, player.spots, "player")}
          <div className="wk-side">
            <div className="kv">
              {player.position && <><span>{t("editor.position")}</span><b>{t(`editor.positions.${player.position}`)}</b></>}
              {player.element && <><span>{t("editor.element")}</span><b>{t(`editor.elements.${player.element}`)}</b></>}
              {player.search && <><span>{t("editor.recruitLevel")}</span><b>{player.search[0]}</b></>}
              {player.search && player.search[1] > 0 && <><span>{t("editor.recruitCost")}</span><b>{player.search[1]}</b></>}
            </div>
            <div className="ed-note">{t(hint)}</div>
            {player.techniques.length > 0 && <>
              <div className="ed-sub">{t("editor.moves")}</div>
              <div className="wk-moves">{player.techniques.map(([id, level], i) => <div key={i}><b>{index.techniques.get(id) ?? `#${id}`}</b><small>{level < 100 ? t("wiki.learnt", { level }) : t("wiki.notByLevel")}</small></div>)}</div>
            </>}
          </div>
        </div>
      </>
    );
  };

  const itemDetail = () => {
    if (!item) return null;
    const chests = index.chests.get(item.id) ?? [], sellers = index.sellers.get(item.id) ?? [];
    const taught = item.kind === "manual" ? index.techniques.get(item.value) : undefined;
    return (
      <>
        <div className="kv">
          <span>{t("editor.kind")}</span><b>{kindOf(item.kind)}</b>
          {taught && <><span>{t("editor.teaches")}</span><b>{taught}</b></>}
          {sellers.length > 0 && <><span>{t("editor.price")}</span><b>{item.price}</b></>}
        </div>
        {chests.length > 0 && <><div className="ed-sub">{t("wiki.inChests")}</div><div className="wk-links">{chests.map((c) => <Link key={c.place} icon="chest" note={[regionOf(c.place), times(c.count)].filter(Boolean).join(" · ")} onClick={() => go({ tab: "places", id: c.place })}>{nameOf(c.place)}</Link>)}</div></>}
        {sellers.length > 0 && <><div className="ed-sub">{t("wiki.soldAt")}</div><div className="wk-links">{sellers.map((s) => <Link key={s.id} icon="cart" note={shopRegion(index, s)} onClick={() => go({ tab: "shops", id: s.id })}>{s.name}</Link>)}</div></>}
        {!chests.length && !sellers.length && <div className="ed-note">{t("wiki.itemNowhere")}</div>}
      </>
    );
  };

  const shopDetail = () => shop && (
    <>
      {shop.place ? <Link icon="map" note={regionOf(shop.place)} onClick={() => go({ tab: "places", id: shop.place! })}>{nameOf(shop.place)}</Link> : <div className="ed-note">{t("wiki.shopNowhere")}</div>}
      <div className="ed-sub">{t("editor.sells")}</div>
      <div className="wk-links">{shop.items.map((id, i) => <Link key={i} icon="chest" note={world.items.find((x) => x.id === id)?.price} onClick={() => go({ tab: "items", id })}>{itemName(id)}</Link>)}</div>
    </>
  );

  const title = place ? nameOf(place.id) : player?.name ?? person?.name ?? (item && itemName(item.id)) ?? (shop && (shop.name || `#${shop.id}`));
  return (
    <>
      <PageTitle title={t("tabs.wiki")} className="ed-ttl">{t("wiki.about")}</PageTitle>
      <div className="tools" role="tablist" aria-label={t("tabs.wiki")}>
        {tabs.map(([k, icon]) => <Sk key={k} role="tab" size="sm" icon={icon} on={tab === k} onClick={() => { setTab(k); setQuery(""); setTrail([]); setJump(null); }}>{t(k === "places" ? "wiki.places" : k === "people" ? "wiki.people" : `editor.${k}`)}</Sk>)}
      </div>
      <div className="page split ed wk">
        <div className="list ed-list">
          <label className="ed-search"><LineIcon name="search" /><input value={query} placeholder={t("editor.search")} aria-label={t("editor.search")} onChange={(e) => { setQuery(e.target.value); setJump(null); }} /></label>
          <VirtualList items={shown} itemHeight={ROW_HEIGHT} gap={ROW_GAP} className="ed-rows" innerClassName="ed-rows-inner" resetKey={`${tab}:${query}`} reveal={reveal}
            empty={<div className="tip">{t("editor.none")}</div>} getKey={(r) => r.id} renderItem={(r) => (
              <button className={`row ed-row${r.label ? (tab === "places" ? " wk-region" : "") : " wk-plain"}${r.id === current ? " selected" : ""}`} onClick={() => setChosen((c) => ({ ...c, [tab]: r.id }))}>
                {r.label && <span className="ed-pos">{r.label}</span>}
                <div><b>{r.name}</b><small>{r.sub}</small></div>
              </button>
            )} />
        </div>
        {title !== undefined && (
          <div className="vp ed-detail" key={`${tab}:${current}`}>
            <div className="ed-head"><h2>{title}</h2>{place?.region && <Tag tone="region">{place.region}</Tag>}
              {trail.length > 0 && <Sk size="sm" onClick={back}>{t("hints.back")}</Sk>}</div>
            {placeDetail()}{playerDetail()}{personDetail()}{itemDetail()}{shopDetail()}
          </div>
        )}
      </div>
    </>
  );
}
