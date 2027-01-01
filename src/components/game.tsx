// What the wiki and the editor draw of the game: elements, faces, techniques, items, bars and the pitch.
import { createContext, useCallback, useContext, useState, type CSSProperties, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { elements } from "../icons/paths";
import { Icon, LineIcon, type FilledName } from "../icons/Icon";
import type { Element, WorldMove } from "../data/types";
import { useFace } from "../lib/faces";

export const moveIcons: Record<string, FilledName> = { shoot: "ball", dribble: "speed", block: "shield", catch: "glove", skill: "star" };
export const itemIcons: Record<string, FilledName> = {
  drink: "bottle", food: "heart", meal: "heart", story: "book", key: "lock", formation: "pitch", manual: "book", tactic: "flag",
  shirt: "shirt", boots: "boot", gloves: "glove", bracelet: "power", pendant: "medal", friendship: "heart", money: "star", other: "chest",
};
/** The statistics after FP and TP, in the order of the game's tables. */
export const statKeys = ["kick", "body", "control", "guard", "speed", "stamina", "guts"] as const;
export const statIcons: FilledName[] = ["boot", "power", "target", "shield", "speed", "battery", "fist"];
export const positions = ["GK", "DF", "MF", "FW"] as const;
export const elementList = ["wind", "wood", "fire", "earth"] as const;

const elementClass = (e: Element) => `el-${e || "none"}`;

/** An element is always its icon, never a word or a coloured dot; its name is for screen readers and the tooltip. */
export function ElementIcon({ element }: { element: Element }) {
  const { t } = useTranslation();
  if (!element) return null;
  const name = t(`editor.elements.${element}`);
  return <span className={`eic ${elementClass(element)}`} role="img" aria-label={name} title={name}><svg viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: elements[element] }} /></span>;
}

/** A face in its team's shirt, on the colour of its element; the shape of a person when the game has none. */
export function Face({ uid, element = "" }: { uid: number; element?: Element }) {
  const face = useFace(uid);
  return <span className={`face ${elementClass(element)}`}>{face ? <img src={face} alt="" draggable={false} /> : face === null && <Icon name="person" />}</span>;
}

type Someone = { uid: number; name: string; element: Element };

/** A player in a grid: the face, the element, a short word in the corner and the name. */
export function FaceTile({ player, team, titleName = player.name, corner, on, onClick }: { player: Someone; team?: string; titleName?: string; corner?: ReactNode; on?: boolean; onClick?: () => void }) {
  const label = team ? `${titleName} (${team})` : titleName;
  return (
    <button type="button" className={`tile ${elementClass(player.element)}${on ? " selected" : ""}`} title={label} onClick={onClick}>
      <Face uid={player.uid} element={player.element} /><ElementIcon element={player.element} />{corner != null && corner !== "" && <i>{corner}</i>}<b>{player.name}</b>
    </button>
  );
}

/** The pictures of the manuals, by technique and by kind, where the cartridge's are known. */
export const ManualSigns = createContext<Record<string, string>>({});

/** The sign of a technique or of a kind of them: the game's manual, or ours where it has none. */
export function KindIcon({ kind = "", id }: { kind?: string; id?: number }) {
  const signs = useContext(ManualSigns), sign = (id !== undefined && signs[id]) || signs[kind];
  return sign ? <img className="ic sign" src={sign} alt="" draggable={false} /> : <Icon name={moveIcons[kind] ?? "technique"} />;
}

/** A technique in a line: its manual and its element, or its kind on the colour of its element; its name, and what follows. */
export function MoveRow({ move, on, children, onClick }: { move: Pick<WorldMove, "id" | "name" | "kind" | "element">; on?: boolean; children?: ReactNode; onClick?: () => void }) {
  const { t } = useTranslation();
  const signs = useContext(ManualSigns), manual = !!(signs[move.id] ?? signs[move.kind]);
  return (
    <button type="button" className={`mv${on ? " selected" : ""}`} title={move.name} onClick={onClick}>
      <span className={manual ? "mv-sign" : `mv-kind ${elementClass(move.element)}`} title={t(`editor.kinds.${move.kind}`)}><KindIcon kind={move.kind} id={move.id} /></span>
      {manual && <ElementIcon element={move.element} />}<b>{move.name}</b>{children}
    </button>
  );
}

/** A value from level 1 (yellow) to level 99. */
export function Meter({ from, to, max }: { from?: number; to: number; max: number }) {
  const width = (v: number): CSSProperties => ({ width: `${Math.min(100, (100 * v) / max)}%` });
  return <div className="meter"><i style={width(to)} />{from !== undefined && <i className="from" style={width(from)} />}</div>;
}

/** The box to type a few letters of a name, above a list. */
export function Find({ value, label, onChange }: { value: string; label: string; onChange: (v: string) => void }) {
  return <label className="find"><LineIcon name="search" /><input value={value} placeholder={label} aria-label={label} onChange={(e) => onChange(e.target.value)} /></label>;
}

/** A choice of a filter: pressed again, it is taken off. */
export function Chip({ on, icon, title, children, onClick }: { on?: boolean; icon?: FilledName; title?: string; children?: ReactNode; onClick: () => void }) {
  return <button type="button" className={`chip${on ? " on" : ""}`} aria-pressed={!!on} title={title} aria-label={title} onClick={onClick}>{icon && <Icon name={icon} />}{children}</button>;
}

/** The four elements as a filter. */
export function ElementChips({ value, onChange }: { value: Element; onChange: (e: Element) => void }) {
  const { t } = useTranslation();
  return <div className="chips">{elementList.map((e) => <Chip key={e} on={value === e} title={t(`editor.elements.${e}`)} onClick={() => onChange(value === e ? "" : e)}><ElementIcon element={e} /></Chip>)}</div>;
}

/** The size of an element on the screen, followed as the window changes. */
export function useSize(): [(el: HTMLElement | null) => void, [number, number]] {
  const [size, setSize] = useState<[number, number]>([0, 0]);
  const [watch] = useState<{ stop?: () => void }>({});
  const ref = useCallback((el: HTMLElement | null) => {
    watch.stop?.();
    watch.stop = undefined;
    if (!el) return;
    const read = () => setSize((s) => (s[0] === el.clientWidth && s[1] === el.clientHeight ? s : [el.clientWidth, el.clientHeight]));
    read();
    const seen = new ResizeObserver(read);
    seen.observe(el);
    watch.stop = () => seen.disconnect();
  }, [watch]);
  return [ref, size];
}

/** The lines of a pitch, goals on the left and the right. */
export function PitchLines() {
  return (
    <svg className="pitch-lines" viewBox="0 0 1000 560" preserveAspectRatio="none" aria-hidden="true">
      <rect x="14" y="14" width="972" height="532" /><path d="M500 14V546M14 150H140V410H14M986 150H860V410H986M14 215H62V345H14M986 215H938V345H986" /><ellipse cx="500" cy="280" rx="76" ry="76" />
    </svg>
  );
}
