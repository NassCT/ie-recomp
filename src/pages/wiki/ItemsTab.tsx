// The items, by kind or by shop: what each one does, and where to find it.
import { useEffect, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ElementIcon, Find, itemIcons, MoveRow, statIcons, statKeys } from "../../components/game";
import { Icon, type FilledName } from "../../icons/Icon";
import type { Item } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { visibleWikiRecord } from "../../lib/wikiNav";
import { itemBonuses, itemPicture, listedItems, powerOf, shopRegion } from "../../lib/wiki";
import { Group, Line } from "./parts";
import { useKept, useWiki } from "./context";

const order = ["drink", "food", "meal", "manual", "boots", "gloves", "bracelet", "pendant", "shirt", "formation", "tactic", "key", "story", "other"];
/** The two kinds of points found in chests share a shelf. */
const shelf = (kind: string) => (points(kind) ? "money" : kind);
const points = (kind: string) => kind === "money" || kind === "friendship";

export function ItemsTab() {
  const { t } = useTranslation();
  const { world, index, at, go, pick, nameOf, regionOf, itemName } = useWiki();
  const [query, setQuery] = useKept("items.query", "");
  const [keptKind, setKind] = useKept("items.kind", "drink");
  const items = useMemo(() => listedItems(world, index).filter((i) => !points(i.kind) || index.chests.has(i.id)), [world, index]);
  const byId = useMemo(() => new Map(world.items.map((i) => [i.id, i])), [world]);
  const kinds = useMemo(() => { const n = new Map<string, number>(); for (const i of items) { const k = shelf(i.kind); n.set(k, (n.get(k) ?? 0) + 1); }; return [...n].sort((a, b) => (order.indexOf(a[0]) + 1 || 99) - (order.indexOf(b[0]) + 1 || 99)); }, [items]);
  const shop = at.shop === undefined ? undefined : world.shops.find((s) => s.id === at.shop);
  const linked = at.id === undefined ? undefined : byId.get(Number(at.id));
  // An item reached by a link opens its own kind.
  const kind = shop ? "" : linked ? shelf(linked.kind) : (kinds.some(([k]) => k === keptKind) ? keptKind : kinds[0]?.[0]);
  const kindName = (k: string) => t(points(k) ? "saveEdit.tabs.money" : `editor.itemKinds.${k}`);
  const q = foldQuery(query);
  const shown = q ? items.filter((i) => foldQuery(itemName(i.id)).includes(q)) : shop ? shop.items.flatMap((id) => byId.get(id) ?? []) : items.filter((i) => shelf(i.kind) === kind);
  const item = visibleWikiRecord(shown, at.id);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.querySelector(".selected")?.scrollIntoView({ block: "nearest" }); }, [item, shop, kind]);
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
  return (
    <div className="wk-body wk-things">
      <div className="vp wk-list">
        <Find value={query} label={t("wiki.findItem")} onChange={setQuery} />
        <div className="wk-rows wk-shelves">
          <Group title={t("wiki.byKind")}>{kinds.map(([k, n]) => <Line key={k} icon={itemIcons[k] ?? "chest"} on={!q && k === kind} note={n} onClick={() => { setQuery(""); setKind(k); pick({ tab: "items" }); }}>{kindName(k)}</Line>)}</Group>
          <Group title={t("wiki.byShop")}>{world.shops.filter((s) => s.items.length).map((s) => <Line key={s.id} icon="shop" on={!q && s === shop} note={shopRegion(index, s) || s.items.length} onClick={() => { setQuery(""); pick({ tab: "items", shop: s.id }); }}>{s.name || `#${s.id}`}</Line>)}</Group>
        </div>
      </div>
      <div className="vp wk-stock">
        {shop && !q && <div className="wk-head"><h2>{shop.name || `#${shop.id}`}</h2>{shop.place ? <Line icon="map" note={regionOf(shop.place)} onClick={() => go({ tab: "map", id: shop.place! })}>{nameOf(shop.place)}</Line> : <small>{t("wiki.shopNowhere")}</small>}</div>}
        <div className="its" ref={box}>{shown.map((i, n) => (
          <button key={`${i.id}-${n}`} type="button" className={`it it-${i.kind}${i === item ? " selected" : ""}`} title={itemName(i.id)} onClick={() => pick({ tab: "items", id: i.id, shop: q ? undefined : at.shop })}>
            <span>{artOf(i)}</span><div><b>{itemName(i.id)}</b><small>{note(i)}{(shop || index.sellers.has(i.id)) && <em>{i.price}</em>}</small></div></button>
        ))}{!shown.length && <p className="note">{t("editor.none")}</p>}</div>
      </div>
      {item && <div className="vp wk-side" key={item.id}>
        <div className={`wk-item it-${item.kind}`}><span>{artOf(item)}</span><div><h2>{itemName(item.id)}</h2><small>{note(item)}</small></div></div>
        {detail?.description && <p className="wk-item-description">{detail.description}</p>}
        {detail?.bonuses && <Group title={t("wiki.equipmentBonus")}>
          {bonuses.length ? <div className="wk-item-bonuses">{bonuses.map(({ value, name, icon }) => <div key={name}><Icon name={icon} /><span>{name}</span><b>{value > 0 ? "+" : ""}{value}</b></div>)}</div> : <p className="wk-note">{t("wiki.noEquipmentBonus")}</p>}
        </Group>}
        {sellers.length > 0 && <div className="wk-figures"><div><b>{item.price}</b>{t("editor.price")}</div></div>}
        {move && <Group title={t("editor.teaches")}><MoveRow move={move} onClick={() => go({ tab: "moves", id: move.id })}><small>{t("editor.power")}</small><strong>{powerOf(move) || "–"}</strong></MoveRow></Group>}
        {sellers.length > 0 && <Group title={t("wiki.soldAt")}><div className="lns">{sellers.map((s) => <Line key={s.id} icon="shop" note={shopRegion(index, s)} onClick={() => (s.place ? go({ tab: "map", id: s.place }) : (setQuery(""), pick({ tab: "items", shop: s.id, id: item.id })))}>{s.name || `#${s.id}`}</Line>)}</div></Group>}
        {chests.length > 0 && <Group title={t("wiki.inChests")}><div className="lns">{chests.map((c) => <Line key={c.place} icon="chest" note={[regionOf(c.place), c.count > 1 && `× ${c.count}`].filter(Boolean).join(" · ")} onClick={() => go({ tab: "map", id: c.place })}>{nameOf(c.place)}</Line>)}</div></Group>}
        {!sellers.length && !chests.length && <p className="wk-note">{t("wiki.itemNowhere")}</p>}
      </div>}
    </div>
  );
}
