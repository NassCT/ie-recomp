// Pieces the wiki's tabs share: a place's map, links to a place or a shop, titled groups.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon, type FilledName } from "../../icons/Icon";
import { Chip, Face, useSize } from "../../components/game";
import { worldMap } from "../../data/source";
import type { Element, MapPoint } from "../../data/types";
import { separate } from "../../lib/wiki";
import type { EditorTarget } from "../editor/context";
import { useWiki } from "./context";

const MAP_SIZE = 256;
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
