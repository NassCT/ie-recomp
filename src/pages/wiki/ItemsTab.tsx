// The items, by kind or by shop: what each one does, and where to find it.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, Find, itemIcons, MoveRow, statIcons, statKeys } from "../../components/game";
import { Icon, type FilledName } from "../../icons/Icon";
import type { Item } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { visibleWikiRecord } from "../../lib/wikiNav";
import { itemBonuses, itemPicture, listedItems, powerOf, shopRegion } from "../../lib/wiki";
import { Group, Line, MoveScene, Tile, Tiles } from "./parts";
import { useKept, useWiki } from "./context";

const order = ["drink", "food", "meal", "manual", "boots", "gloves", "bracelet", "pendant", "shirt", "formation", "tactic", "key", "story", "other"];
/** The two kinds of points found in chests share a shelf. */
const shelf = (kind: string) => (points(kind) ? "money" : kind);
const points = (kind: string) => kind === "money" || kind === "friendship";

export function ItemsTab() {
  const { t } = useTranslation();
  const { world, index, at, go, pick, nameOf, regionOf, itemName } = useWiki();
  const [query, setQuery] = useKept("items.query", "");
  const [keptKind, setKind] = useKept("items.kind", "");
  const items = useMemo(() => {
    const rank = (i: Item) => order.indexOf(shelf(i.kind)) + 1 || 99;
    return listedItems(world, index).filter((i) => !points(i.kind) || index.chests.has(i.id)).sort((a, b) => rank(a) - rank(b));
  }, [world, index]);
  const byId = useMemo(() => new Map(world.items.map((i) => [i.id, i])), [world]);
  const kinds = useMemo(() => { const n = new Map<string, number>(); for (const i of items) { const k = shelf(i.kind); n.set(k, (n.get(k) ?? 0) + 1); }; return [...n]; }, [items]);
  const shop = at.shop === undefined ? undefined : world.shops.find((s) => s.id === at.shop);
  const kind = shop || !kinds.some(([k]) => k === keptKind) ? "" : keptKind;
  const kindName = (k: string) => t(points(k) ? "saveEdit.tabs.money" : `editor.itemKinds.${k}`);
  const q = foldQuery(query);
  const shown = useMemo(() => (q ? items.filter((i) => foldQuery(itemName(i.id)).includes(q)) : shop ? [...new Set(shop.items)].flatMap((id) => byId.get(id) ?? []) : kind ? items.filter((i) => shelf(i.kind) === kind) : items), [q, shop, kind, items, byId, itemName]);
  const linked = at.id === undefined ? undefined : byId.get(Number(at.id));
  const item = linked && !q && !shop && !items.includes(linked) ? linked : visibleWikiRecord(shown, at.id); // a link may lead to one in no list
  const artOf = (i: Item) => {
    const src = itemPicture(world, i.id);
    return src ? <img className="wk-item-art" src={src} alt="" /> : <Icon name={itemIcons[i.kind] ?? "chest"} />;
  };
  const moveOf = (i: Item) => (i.kind === "manual" ? index.moves.get(i.value) : undefined);
  const note = (i: Item) => { const m = moveOf(i); return m ? <><ElementIcon element={m.element} />{t(`editor.kinds.${m.kind}`)}</> : ["drink", "food", "meal"].includes(i.kind) && i.value ? <>{t("editor.gives")} {i.value === 999 ? t("wiki.all") : i.value}</> : kindName(i.kind); };
  const move = item && moveOf(item);
  const detail = item && world.itemDetails?.[item.id];
  const bonusLabels = [t("editor.fp"), t("editor.tp"), ...statKeys.map((k) => t(`editor.stats.${k}`))];
  const bonusIcons: FilledName[] = ["heart", "technique", ...statIcons];
  const bonuses = itemBonuses(detail).map(({ index, value }) => ({ value, name: bonusLabels[index], icon: bonusIcons[index] }));
  const chests = item ? index.chests.get(item.id) ?? [] : [], sellers = item ? index.sellers.get(item.id) ?? [] : [];
  const art = (i: Item) => <span className={`mvt-still it-${i.kind}`}>{artOf(i)}</span>;
  return (
    <div className="wk-body wk-things">
      <div className="wk-filters">
        <Find value={query} label={t("wiki.findItem")} onChange={setQuery} />
        <select data-list value={q ? "" : kind} aria-label={t("wiki.byKind")} onChange={(e) => { setQuery(""); setKind(e.target.value); pick({ tab: "items" }); }}><option value="">{t("wiki.byKind")}</option>{kinds.map(([k, n]) => <option key={k} value={k}>{kindName(k)} · {n}</option>)}</select>
        <select data-list value={q ? "" : shop?.id ?? ""} aria-label={t("wiki.byShop")} onChange={(e) => { setQuery(""); pick({ tab: "items", shop: e.target.value ? Number(e.target.value) : undefined }); }}><option value="">{t("wiki.byShop")}</option>{world.shops.filter((s) => s.items.length).map((s) => <option key={s.id} value={s.id}>{[s.name || `#${s.id}`, shopRegion(index, s)].filter(Boolean).join(" · ")}</option>)}</select>
        {shop && !q && (shop.place ? <Chip icon="map" title={regionOf(shop.place)} onClick={() => go({ tab: "map", id: shop.place! })}>{nameOf(shop.place)}</Chip> : <small className="wk-note">{t("wiki.shopNowhere")}</small>)}
        <span className="wk-count">{shown.length}</span>
      </div>
      <Tiles items={shown} on={item} narrowest={220} keyOf={(i) => i.id} resetKey={`${query}|${kind}|${shop?.id}`}>
        {(i, on) => <Tile key={i.id} on={on} title={itemName(i.id)} picture={art(i)} name={itemName(i.id)} worth={(shop || index.sellers.has(i.id)) && <strong title={t("editor.price")}>{i.price}</strong>} onClick={() => pick({ tab: "items", id: i.id, shop: q ? undefined : at.shop })}>{note(i)}</Tile>}
      </Tiles>
      {item && <div className="vp wk-side" key={item.id}>
        {move ? <MoveScene move={move} without={<div className={`wk-stage it-${item.kind}`}>{artOf(item)}</div>} /> : <div className={`wk-stage it-${item.kind}`}>{artOf(item)}</div>}
        <div className="wk-move"><div><h2>{itemName(item.id)}</h2><p>{note(item)}{sellers.length > 0 && <span>{t("editor.price")}<b>{item.price}</b></span>}</p></div></div>
        {detail?.description && <p className="wk-item-description">{detail.description}</p>}
        {detail?.bonuses && <Group title={t("wiki.equipmentBonus")}>
          {bonuses.length ? <div className="wk-item-bonuses">{bonuses.map(({ value, name, icon }) => <div key={name}><Icon name={icon} /><span>{name}</span><b>{value > 0 ? "+" : ""}{value}</b></div>)}</div> : <p className="wk-note">{t("wiki.noEquipmentBonus")}</p>}
        </Group>}
        {move && <Group title={t("editor.teaches")}><MoveRow move={move} onClick={() => go({ tab: "moves", id: move.id })}><small>{t("editor.power")}</small><strong>{powerOf(move) || "–"}</strong></MoveRow></Group>}
        {sellers.length > 0 && <Group title={t("wiki.soldAt")}><div className="lns">{sellers.map((s) => <Line key={s.id} icon="shop" note={shopRegion(index, s)} onClick={() => (s.place ? go({ tab: "map", id: s.place }) : (setQuery(""), pick({ tab: "items", shop: s.id, id: item.id })))}>{s.name || `#${s.id}`}</Line>)}</div></Group>}
        {chests.length > 0 && <Group title={t("wiki.inChests")}><div className="lns">{chests.map((c) => <Line key={c.place} icon="chest" note={[regionOf(c.place), c.count > 1 && `× ${c.count}`].filter(Boolean).join(" · ")} onClick={() => go({ tab: "map", id: c.place })}>{nameOf(c.place)}</Line>)}</div></Group>}
        {!sellers.length && !chests.length && <p className="wk-note">{t("wiki.itemNowhere")}</p>}
      </div>}
    </div>
  );
}
