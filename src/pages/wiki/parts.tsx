// Pieces the wiki's tabs share: the list of records, a technique's scene, a place's map, links to a place or a shop, titled groups.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon, type FilledName } from "../../icons/Icon";
import { Theatre } from "../../components/Theatre";
import { VirtualList } from "../../components/VirtualList";
import { Chip, Face, useSize } from "../../components/game";
import { worldMap } from "../../data/source";
import type { Element, MapPoint, WorldMove } from "../../data/types";
import { castOf, separate } from "../../lib/wiki";
import type { EditorTarget } from "../editor/context";
import { useWiki } from "./context";

/** The height of a record in the list, the space between two. */
const TILE = 54, GAP = 6;

/** The records of a tab, as many on a line as there is room for. A link that leads here shows its record; a filter changed since starts again from the top. */
export function Tiles<T>({ items, on, narrowest = 250, resetKey, keyOf, empty, children }: { items: readonly T[]; on?: T; narrowest?: number; resetKey: string; keyOf: (item: T) => string | number; empty?: ReactNode; children: (item: T, on: boolean) => ReactNode }) {
  const { t } = useTranslation();
  const [ref, [width]] = useSize();
  const [first] = useState(resetKey), [filtered, setFiltered] = useState(false);
  if (first !== resetKey && !filtered) setFiltered(true);
  const across = Math.max(1, Math.floor((width - 32 + GAP) / (narrowest + GAP)));
  const rows = useMemo(() => Array.from({ length: Math.ceil(items.length / across) }, (_, i) => items.slice(i * across, (i + 1) * across)), [items, across]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => { const i = on === undefined ? -1 : items.indexOf(on); return i < 0 || !width ? null : { index: Math.floor(i / across) }; }, [across, !width]);
  return (
    <div className="vp wk-list" ref={ref}>
      <VirtualList items={rows} itemHeight={TILE} gap={GAP} overscan={2} className="wk-rows" innerClassName="wk-tiles" resetKey={resetKey} reveal={filtered ? null : reveal} empty={empty ?? <p className="note">{t("editor.none")}</p>} getKey={(r, i) => `${keyOf(r[0])}-${i}`}
        renderItem={(row) => <div className="wk-grid-row" style={{ gridTemplateColumns: `repeat(${across}, minmax(0, 1fr))` }}>{row.map((item) => children(item, item === on))}</div>} />
    </div>
  );
}

/** A record in the list: its picture, its name, a line about it, and what it is worth. */
export function Tile({ on, title, picture, name, worth, children, onClick }: { on: boolean; title: string; picture: ReactNode; name: string; worth?: ReactNode; children?: ReactNode; onClick: () => void }) {
  return <button type="button" className={`mvt${on ? " selected" : ""}`} aria-pressed={on} title={title} onClick={onClick}>{picture}<span className="mvt-name"><b>{name}</b><small>{children}</small></span>{worth && <span className="mvt-worth">{worth}</span>}</button>;
}

/** The scene of a technique, on those who learn it. */
export function MoveScene({ move, learners, without }: { move: WorldMove; learners?: number[]; without?: ReactNode }) {
  const { version, world, index } = useWiki();
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const cast = useMemo(() => castOf(world, move.id, learners ?? [...(index.learners.get(move.id) ?? [])].filter((l) => l.player.position).sort((a, b) => a.level - b.level).map((l) => l.player.uid)), [world, move]);
  return move.kind !== "skill" && cast ? <Theatre version={version} move={move} {...cast} /> : without;
}

export const MAP_SIZE = 256;
const PIN = 40;

export type Pin = { key: string; kind: "exit" | "chest" | "player" | "person"; at: MapPoint; title: string; uid?: number; element?: Element; count?: number; on?: boolean; act?: () => void };
const pinIcons: Record<"exit" | "chest", FilledName> = { exit: "exit", chest: "chest" };

/** A map already read, by place: going back to it shows it at once. */
const pictures = new Map<string, string>();
export const forgetMaps = () => pictures.clear();

/** A place's map with who and what is on it. The pins never cover each other. */
export function PlaceMap({ id, name, pins, children }: { id: string; name: string; pins: Pin[]; children?: ReactNode }) {
  const { version } = useWiki();
  const key = `${version}:${id}`;
  const [src, setSrc] = useState(pictures.get(key) ?? null);
  const [ref, size] = useSize();
  useEffect(() => {
    let alive = true;
    const known = pictures.get(key) ?? null;
    setSrc(known);
    if (!known) worldMap(id, version).then((s) => { if (alive) { pictures.set(key, s); setSrc(s); } }).catch((e) => console.error("Could not read the map", e));
    return () => { alive = false; };
  }, [id, key, version]);
  const placed = useMemo(() => pins.filter((p) => p.at), [pins]);
  const centres = useMemo(() => (size[0] ? separate(placed.map((p) => [(p.at![0] * size[0]) / MAP_SIZE, (p.at![1] * size[1]) / MAP_SIZE]), [PIN, PIN], size) : []), [placed, size]);
  return (
    <div className="wk-map" ref={ref} role="group" aria-label={name}>
      {src && <img src={src} alt="" draggable={false} />}
      {placed.map((p, i) => centres[i] && (
        <button key={p.key} type="button" className={`pin pin-${p.kind}${p.element ? ` el-${p.element}` : ""}${p.on ? " selected" : ""}`} title={p.title} aria-label={p.title} aria-pressed={p.count ? p.on : undefined}
          style={{ left: centres[i][0], top: centres[i][1] }} onClick={p.act}>
          {p.uid !== undefined ? <Face uid={p.uid} element={p.element} /> : <Icon name={pinIcons[p.kind as "exit"]} />}{!!p.count && <em>{p.count}</em>}
        </button>
      ))}
      {children}
    </div>
  );
}

/** The way to the same record in the editor. */
export function EditLink({ to }: { to: EditorTarget }) {
  const { t } = useTranslation();
  const { onEdit } = useWiki();
  return onEdit ? <Chip icon="pen" title={t("wiki.edit")} onClick={() => onEdit(to)} /> : null;
}

/** A titled group of a panel, with how many it holds. */
export function Group({ title, count, side, children }: { title: string; count?: number; side?: ReactNode; children: ReactNode }) {
  return <section className="wk-group"><h3>{title}{count !== undefined && <em>{count}</em>}{side && <span>{side}</span>}</h3>{children}</section>;
}

/** A line that leads to a place, a shop, an item… */
export function Line({ icon, picture, on, note, children, onClick }: { icon?: FilledName; picture?: string; on?: boolean; note?: ReactNode; children: ReactNode; onClick: () => void }) {
  return <button type="button" className={`ln${on ? " selected" : ""}`} onClick={onClick}>{picture ? <img className="wk-item-art" src={picture} alt="" /> : icon && <Icon name={icon} />}<span>{children}</span>{note != null && note !== "" && <small>{note}</small>}</button>;
}
