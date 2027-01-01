// What each shop sells, and the price of every item.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, Find, itemIcons } from "../../components/game";
import { Sk } from "../../components/ui";
import { VirtualList } from "../../components/VirtualList";
import { Icon } from "../../icons/Icon";
import type { Game, Item } from "../../data/types";
import { showEditorPane } from "../../lib/editorTouch";
import { foldQuery } from "../../lib/virtualList";
import { editionOf } from "../../lib/cartridges";
import { leftoverItems } from "../../lib/editorBook";
import { shopPlaces, spotLine, type ShopSpot } from "../../lib/wiki";
import { Line } from "../wiki/parts";
import { useEditing, useKept } from "./context";
import { EditorBack, EntryColumn, Num, Reset, unnamed, useChoosing, useEditorRowHeight, useWorld } from "./parts";

const kindsOf = ["drink", "food", "meal", "manual", "boots", "gloves", "bracelet", "pendant", "formation", "tactic", "shirt", "key", "story", "other"];
/** Kinds whose value is what they give back (FP or TP); a manual's is the technique it teaches. */
const gives = ["drink", "food", "meal"];
/** The team to beat for the shopping street of Tokyo to open (IE2). */
const CYBERTECH = 4;
/** Every item, on the page of the shops: not a shop's number. */
const EVERY = -1;

export function ShopsTab({ game }: { game: Game }) {
  const { t } = useTranslation();
  const rowHeight = useEditorRowHeight(42);
  const { book, list, get, before, edit, reset, changed, at, pick } = useEditing();
  const most = book.most.shopItems;
  const shops = list("shops"), items = list("items");
  const byId = useMemo(() => new Map(items.map((i) => [i.id, i])), [items]);
  // Shops of different towns share a name: the wiki knows where each is. Without it the list still works.
  const world = useWorld(game.id);
  const places = useMemo<Map<number, ShopSpot>>(() => (world ? shopPlaces(world) : new Map()), [world]);
  const spot = (id: number) => { const at = places.get(id); return at && spotLine(at, t("editor.shopsDistrict")); };
  const edition = editionOf(game);
  // IE2 keeps the shops of its other version, and one that no script opens: found by name only.
  const closed = (id: number) => { const at = places.get(id); return book.game === "ie2" && places.size > 0 && (!at || (!!at.edition && at.edition !== edition)); };
  const entries = shops.map((s) => ({ id: s.id, name: unnamed(s.name) ? `#${s.id}` : s.name, sub: spot(s.id), words: places.get(s.id)?.place, note: s.items.length, mine: changed.shops.has(s.id), hidden: unnamed(s.name) || closed(s.id) }));
  const spare = useMemo(() => leftoverItems(items), [items]);
  const every = at.id === EVERY;
  const shop = every ? undefined : (at.id !== undefined && get("shops", at.id)) || shops.find((s) => !unnamed(s.name)) || shops[0];
  const where = shop && places.get(shop.id);
  const [slot, choose] = useChoosing<number>(at.id);
  const [filter, setFilter] = useKept("items", { query: "", kind: "", mine: false });
  const q = foldQuery(filter.query.trim());
  const kinds = useMemo(() => kindsOf.filter((k) => items.some((i) => i.kind === k)), [items]);
  const was = shop && before("shops", shop.id);
  const canSell = (id: number) => !book.shopItems || book.shopItems.has(id) || !!was?.items.includes(id);
  const matching = items.filter((i) => !unnamed(i.name) && !spare.has(i.id) && (!q || foldQuery(i.name).includes(q)) && (!filter.kind || i.kind === filter.kind) && (slot !== null ? canSell(i.id) : !filter.mine || changed.items.has(i.id)));
  const note = (i: Item) => { const m = i.kind === "manual" ? get("techniques", i.value) : undefined; return m ? <><ElementIcon element={m.element} />{t(`editor.kinds.${m.kind}`)}</> : t(`editor.itemKinds.${i.kind}`); };
  const card = (i: Item | undefined, id: number, key: string, n?: number) => {
    const g = i && (before("items", i.id) ?? i);
    return (
      <div key={key} className={`it ed-it it-${i?.kind}${n !== undefined && was && !was.items.includes(id) ? " added" : ""}${slot === n && n !== undefined ? " selected" : ""}`}>
        <span><Icon name={itemIcons[i?.kind ?? ""] ?? "info"} /></span>
        <div><b title={i?.name}>{i?.name ?? `#${id}`}</b><small>{i && (spare.has(i.id) ? <span className="ed-spare">{t("editor.spareItem")}</span> : note(i))}</small></div>
        {i && gives.includes(i.kind) && <label><span>{t("editor.gives")}</span><Num value={i.value} max={999} label={t("editor.givesNote")} changed={i.value !== g!.value} onChange={(v) => edit("items", i.id, (x) => { x.value = v; }, "value")} /></label>}
        {i && <label><span>{t("editor.price")}</span><Num value={i.price} max={65535} label={t("editor.price")} changed={i.price !== g!.price} onChange={(v) => edit("items", i.id, (x) => { x.price = v; }, "price")} /></label>}
        {n !== undefined && shop && <span className="ed-it-acts"><button type="button" title={t("editor.replaceItem")} aria-label={t("editor.replaceItem")} onClick={() => choose(slot === n ? null : n)}><Icon name="refresh" /></button>
          {shop.items.length > 1 && <button type="button" title={t("editor.remove")} aria-label={t("editor.remove")} onClick={() => { choose(null); edit("shops", shop.id, (x) => { x.items.splice(n, 1); }); }}><Icon name="trash" /></button>}</span>}
        {every && i && changed.items.has(i.id) && <span className="ed-it-acts"><button type="button" title={t("editor.reset")} aria-label={t("editor.reset")} onClick={() => reset("items", i.id)}><Icon name="refresh" /></button></span>}
      </div>
    );
  };
  const filters = <>
    <Find value={filter.query} label={t("wiki.findItem")} onChange={(query) => setFilter({ ...filter, query })} />
    <div className="chips ed-filters">{kinds.map((k) => <Chip key={k} icon={itemIcons[k]} on={filter.kind === k} title={t(`editor.itemKinds.${k}`)} onClick={() => setFilter({ ...filter, kind: filter.kind === k ? "" : k })} />)}
      {slot === null && (changed.items.size > 0 || filter.mine) && <Chip on={filter.mine} icon="pen" title={t("editor.onlyMine")} onClick={() => setFilter({ ...filter, mine: !filter.mine })}>{changed.items.size}</Chip>}</div>
  </>;
  if (!shop && !every) return <p className="note">{t("editor.none")}</p>;

  return (
    <div className="wk-body ed-body">
      {slot === null || !shop ? <EntryColumn name="shops" kind="shops" label={t("editor.findShop")} entries={entries} on={shop?.id} first={<Line icon="shop" on={every} note={items.length} onClick={() => { pick(EVERY); showEditorPane("detail"); }}>{t("editor.everyItem")}</Line>} onPick={pick} />
        : <div className="vp wk-list" tabIndex={-1}><div className="ed-choosing"><b>{t(slot < shop.items.length ? "editor.replaceItem" : "editor.addItem")}</b><button type="button" className="wk-clear" title={t("app.close")} aria-label={t("app.close")} onClick={() => choose(null)}>×</button></div>{filters}
          <VirtualList items={matching} itemHeight={rowHeight} gap={4} className="wk-rows" innerClassName="wk-lines" resetKey={`${rowHeight}|${q}|${filter.kind}`} empty={<p className="note">{t("editor.none")}</p>} getKey={(i) => i.id}
            renderItem={(i) => <button type="button" className={`who ed-pick it-${i.kind}`} disabled={shop.items.includes(i.id)} onClick={() => { edit("shops", shop.id, (x) => { x.items[Math.min(slot, x.items.length)] = i.id; }); if (slot < shop.items.length || slot + 1 >= most) choose(null); else choose(slot + 1); }}><Icon name={itemIcons[i.kind] ?? "info"} /><b>{i.name}</b><small>{i.price}</small></button>} /></div>}
      <div className="ed-shop ed-record" tabIndex={-1} key={shop?.id ?? EVERY}>
        <EditorBack />
        <div className="vp ed-panel ed-shop-head">{shop ? <><h2>{unnamed(shop.name) ? `#${shop.id}` : shop.name}</h2><small>{where && <>{spot(shop.id)}<br /></>}{where?.after && <>{t(`editor.shopAfter.${where.after}`, { team: get("teams", CYBERTECH)?.name })}<br /></>}{t("editor.stock", { count: shop.items.length, most })}</small>
          <Sk size="sm" on={slot === shop.items.length} icon="shop" disabled={shop.items.length >= most} onClick={() => choose(slot === null ? shop.items.length : null)}>{t("editor.addItem")}</Sk><Reset kind="shops" id={shop.id} /></>
          : <div className="wk-filters">{filters}</div>}</div>
        <div className="vp ed-fill"><div className="its">{shop ? shop.items.map((id, n) => card(byId.get(id), id, `${n}-${id}`, n)) : matching.map((i) => card(i, i.id, `${i.id}`))}</div>
          {!shop && !matching.length && <p className="note">{t("editor.none")}</p>}</div>
        <p className="ed-note">{t("editor.priceNote")}</p>
      </div>
    </div>
  );
}
