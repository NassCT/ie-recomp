// Pieces the editor's pages share: numbers, sliders, fields, and the column on the left where a record
// is chosen (to edit it, or to put it in a team, a match, a shop).
import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { LineIcon } from "../../icons/Icon";
import { MOBILE_LAYOUT, isMobileLayout } from "../../lib/mobile";
import { editorNumber, editorRowHeight, pickerPane, showEditorPane } from "../../lib/editorTouch";
import { useTranslation } from "react-i18next";
import { Chip, ElementChips, Face, FaceTile, Find, moveIcons, MoveRow, positions, useSize } from "../../components/game";
import { Sk } from "../../components/ui";
import { VirtualList } from "../../components/VirtualList";
import type { FilledName } from "../../icons/Icon";
import type { Element, Technique } from "../../data/types";
import type { EditedPlayer, EditedTeam, Kind } from "../../lib/editorBook";
import type { World } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { moveBadge } from "../../lib/wiki";
import { loadWorld } from "../../lib/world";
import { useEditing, useKept } from "./context";

/** A number: typed freely, kept between its two ends. */
export function Num({ value, min = 0, max, label, changed, disabled, onChange }: { value: number; min?: number; max: number; label: string; changed?: boolean; disabled?: boolean; onChange: (v: number) => void }) {
  // What is typed shows as long as the value is the one it gave: an undo shows the value again.
  const [typed, setTyped] = useState<ReturnType<typeof editorNumber> | null>(null);
  const draft = typed?.gave === value ? typed : null;
  return <input className={`nb${changed ? " changed" : ""}`} inputMode="numeric" pattern="[0-9]*" enterKeyHint="done" value={draft?.text ?? value} aria-label={label} aria-invalid={draft?.invalid || undefined} title={label} readOnly={disabled}
    onFocus={(e) => e.target.select()} onBlur={() => setTyped(null)}
    onKeyDown={(e) => {
      if (e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
      if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); e.currentTarget.blur(); return; }
      const by = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0;
      if (!by || disabled) return;
      e.preventDefault(); e.stopPropagation(); setTyped(null);
      onChange(Math.max(min, Math.min(max, value + by * (e.shiftKey ? 10 : 1))));
    }}
    onChange={(e) => {
      if (disabled) return;
      const next = editorNumber(e.target.value, value, min, max);
      setTyped(next);
      if (next.gave !== value) onChange(next.gave);
    }} />;
}

/** One or two values on a line; the marks show the game's own when they differ. */
export function Range({ values, before, min = 0, max, labels, disabled, onChange }: { values: number[]; before?: number[]; min?: number; max: number; labels: string[]; disabled?: boolean; onChange: (i: number, v: number) => void }) {
  const at = (v: number) => (Math.max(min, Math.min(max, v)) - min) / Math.max(1, max - min);
  const place = (v: number) => `calc(var(--s-1) + (100% - var(--s-3)) * ${at(v)})`;
  const [low, high] = values.length > 1 ? [Math.min(...values), Math.max(...values)] : [min, values[0]];
  const style: CSSProperties = { left: place(low), right: `calc(100% - (${place(high).slice(5, -1)}))` };
  return (
    <div className="ed-rg"><i className="ed-rg-fill" style={style} />
      {before?.map((v, i) => v !== values[i] && <i key={i} className="ed-rg-was" style={{ left: place(v) }} />)}
      {values.map((v, i) => <input key={i} type="range" className={values.length > 1 && i === 0 ? "from" : undefined} min={min} max={max} value={Math.min(max, v)} disabled={disabled} aria-label={labels[i]}
        onChange={(e) => onChange(i, Number(e.target.value))} />)}
    </div>
  );
}

export function Field({ label, changed, wide, children }: { label: ReactNode; changed?: boolean; wide?: boolean; children: ReactNode }) {
  return <label className={`fd${changed ? " changed" : ""}${wide ? " wide" : ""}`}><span>{label}</span>{children}</label>;
}

export function Choice({ value, options, label, disabled, onChange }: { value: string | number; options: (readonly [string | number, string])[]; label?: string; disabled?: boolean; onChange: (v: string) => void }) {
  return <select data-list value={value} aria-label={label} disabled={disabled} onChange={(e) => onChange(e.target.value)}>{options.map(([v, text]) => <option key={v} value={v}>{text}</option>)}</select>;
}

/** Back to the game's own values, when the record differs from them. */
export function Reset({ kind, id }: { kind: Kind; id: number }) {
  const { t } = useTranslation();
  const { changed, reset } = useEditing();
  return <Sk size="sm" icon="refresh" className="ed-reset" disabled={!changed[kind].has(id)} onClick={() => reset(kind, id)}>{t("editor.reset")}</Sk>;
}

/** The left column's title when it chooses something for the record shown. */
function Choosing({ title, onClose }: { title: string; onClose: () => void }) {
  const { t } = useTranslation();
  return <div className="ed-choosing"><b>{title}</b><button type="button" className="wk-clear" title={t("app.close")} aria-label={t("app.close")} onClick={onClose}>×</button></div>;
}
/** In a stacked editor the two desktop panes are not simultaneously visible. */
export function EditorBack() {
  const { t } = useTranslation();
  return <button className="mobile-detail-back editor-back" type="button" onClick={() => showEditorPane("list")}><LineIcon name="chev" />{t("mobileFiles.backToList")}</button>;
}

export function useEditorRowHeight(desktop: number) {
  const [touch, setTouch] = useState(isMobileLayout);
  useEffect(() => {
    if (typeof matchMedia === "undefined") return;
    const query = matchMedia(MOBILE_LAYOUT);
    const read = () => setTouch(query.matches);
    read(); query.addEventListener?.("change", read);
    return () => query.removeEventListener?.("change", read);
  }, []);
  return editorRowHeight(desktop, touch);
}

type Column = { choosing?: { title: string; onClose: () => void; more?: ReactNode }; on?: number };

const TILE = 88, GAP = 7;
interface Who { query: string; position: string; element: Element; mine: boolean }

/** The players, three across: the one to edit, or the one to put somewhere. */
export function PlayerColumn({ choosing, on, onPick }: Column & { onPick: (p: EditedPlayer) => void }) {
  const { t } = useTranslation();
  const { list, changed, jump } = useEditing();
  const [filter, setFilter] = useKept<Who>(choosing ? "choose.players" : "players", { query: "", position: "", element: "", mine: false });
  const [touched, setTouched] = useState(-1);
  const set = (change: Partial<Who>) => { setTouched(jump); setFilter({ ...filter, ...change }); };
  const [ref, [width]] = useSize();
  const all = list("players");
  const shown = useMemo(() => {
    const q = foldQuery(filter.query.trim());
    // Without a position, it is a character of the story: found by name only.
    return all.filter((p) => (q ? foldQuery(`${p.name} ${p.short} ${p.nickname ?? ""}`).includes(q) : p.position || filter.mine)
      && (!filter.position || p.position === filter.position) && (!filter.element || p.element === filter.element) && (!filter.mine || changed.players.has(p.id)));
  }, [all, filter, changed]);
  const across = width > 340 ? 4 : 3;
  const rows = useMemo(() => Array.from({ length: Math.ceil(shown.length / across) }, (_, i) => shown.slice(i * across, (i + 1) * across)), [shown, across]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => { const i = shown.findIndex((p) => p.id === on); return i < 0 || !width ? null : { index: Math.floor(i / across) }; }, [jump, across, width]);
  return (
    <div className="vp wk-list" tabIndex={-1}>
      {choosing && <Choosing {...choosing} />}{choosing?.more}
      <Find value={filter.query} label={t("wiki.findPlayer")} onChange={(query) => set({ query })} />
      <div className="chips ed-filters">{positions.map((p) => <Chip key={p} on={filter.position === p} title={t(`editor.positions.${p}`)} onClick={() => set({ position: filter.position === p ? "" : p })}>{t(`wiki.pos.${p}`)}</Chip>)}
        <ElementChips value={filter.element} onChange={(element) => set({ element })} />
        {!choosing && <Mine on={filter.mine} kind="players" onClick={() => set({ mine: !filter.mine })} />}</div>
      <div className="ed-tiles" ref={ref}>
        <VirtualList items={rows} itemHeight={TILE} gap={GAP} overscan={2} className="wk-rows" innerClassName="ed-tile-rows" reveal={touched === jump ? null : reveal} fallbackHeight={600}
          resetKey={`${filter.query}|${filter.position}|${filter.element}|${filter.mine}`} getKey={(r) => r[0].id} empty={<p className="note">{t("editor.none")}</p>}
          renderItem={(row) => <div className="ed-tile-row" style={{ gridTemplateColumns: `repeat(${across}, minmax(0, 1fr))` }}>
            {row.map((p) => <span key={p.id} className={changed.players.has(p.id) ? "ed-mine" : undefined}><FaceTile player={{ uid: p.uid, name: p.short || p.name, element: p.element }} corner={p.position && t(`wiki.pos.${p.position}`)} on={p.id === on} onClick={() => { onPick(p); if (!choosing) showEditorPane("detail"); }} /></span>)}</div>} />
      </div>
    </div>
  );
}

/** Only what was changed. */
export function Mine({ on, kind, onClick }: { on: boolean; kind: Kind; onClick: () => void }) {
  const { t } = useTranslation();
  const { changed } = useEditing();
  return changed[kind].size > 0 || on ? <Chip on={on} icon="pen" title={t("editor.onlyMine")} onClick={onClick}>{changed[kind].size}</Chip> : null;
}

/** The special techniques: the one to edit, or the one a player learns. */
export function MoveColumn({ gameCode, choosing, on, first, onPick }: Column & { gameCode: string; first?: ReactNode; onPick: (m: Technique) => void }) {
  const { t, i18n } = useTranslation();
  const rowHeight = useEditorRowHeight(38);
  const { list, changed, before, jump, book } = useEditing();
  const [filter, setFilter] = useKept<{ query: string; kind: string; element: Element; mine: boolean }>(choosing ? "choose.moves" : "moves", { query: "", kind: "", element: "", mine: false });
  const [touched, setTouched] = useState(-1);
  const set = (change: Partial<typeof filter>) => { setTouched(jump); setFilter({ ...filter, ...change }); };
  const all = list("techniques"), letterOf = useLetters(gameCode);
  // By the game's power: a technique stays where it is while its own is changed.
  const order = useMemo(() => {
    const names = new Intl.Collator(i18n.language), power = (m: Technique) => (m.kind === "skill" ? -1 : before("techniques", m.id)?.power ?? m.power);
    return [...book.now.techniques].sort((a, b) => power(b) - power(a) || names.compare(a.name, b.name)).map((m) => m.id);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [book, i18n.language]);
  const shown = useMemo(() => {
    const byId = new Map(all.map((m) => [m.id, m])), q = foldQuery(filter.query.trim());
    return order.flatMap((id) => byId.get(id) ?? []).filter((m) => (!q || foldQuery(m.name).includes(q)) && (!filter.kind || m.kind === filter.kind) && (!filter.element || m.element === filter.element) && (!filter.mine || changed.techniques.has(m.id)));
  }, [all, order, filter, changed]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => { const i = shown.findIndex((m) => m.id === on); return i < 0 ? null : { index: i }; }, [jump]);
  return (
    <div className="vp wk-list" tabIndex={-1}>
      {choosing && <Choosing {...choosing} />}{first}
      <Find value={filter.query} label={t("wiki.findMove")} onChange={(query) => set({ query })} />
      <div className="chips ed-filters">{Object.entries(moveIcons).map(([k, icon]) => <Chip key={k} icon={icon} on={filter.kind === k} title={t(`editor.kinds.${k}`)} onClick={() => set({ kind: filter.kind === k ? "" : k })} />)}
        <ElementChips value={filter.element} onChange={(element) => set({ element })} />
        {!choosing && <Mine on={filter.mine} kind="techniques" onClick={() => set({ mine: !filter.mine })} />}</div>
      <VirtualList items={shown} itemHeight={rowHeight} gap={4} className="wk-rows" innerClassName="wk-lines" resetKey={`${rowHeight}|${filter.query}|${filter.kind}|${filter.element}|${filter.mine}`} reveal={touched === jump ? null : reveal} empty={<p className="note">{t("editor.none")}</p>} getKey={(m) => m.id}
        renderItem={(m) => <span className={changed.techniques.has(m.id) ? "ed-mine" : undefined}><MoveRow move={m} on={m.id === on} onClick={() => { onPick(m); if (!choosing) showEditorPane("detail"); }}>{letterOf(m.id)}<strong>{(m.kind !== "skill" && m.power) || "–"}</strong><small>{t("editor.tp")} {m.tp}</small></MoveRow></span>} />
    </div>
  );
}

export interface Entry { id: number; name: string; sub?: string; uid?: number; icon?: FilledName; note?: ReactNode; mine?: boolean; words?: string; hidden?: boolean }

/** Teams, matches or shops: one line each. `hidden`: found by name only. */
export function EntryColumn({ name, entries, kind, label, choosing, on, first, onPick }: Column & { name: string; entries: Entry[]; kind: Kind; label: string; first?: ReactNode; onPick: (id: number) => void }) {
  const { t } = useTranslation();
  const rowHeight = useEditorRowHeight(42);
  const { jump } = useEditing();
  const [query, setQuery] = useKept(`${name}.query`, "");
  const [mine, setMine] = useKept(`${name}.mine`, false);
  const [touched, setTouched] = useState(-1);
  const q = foldQuery(query.trim());
  const shown = useMemo(() => entries.filter((x) => (q ? foldQuery(`${x.name} ${x.sub ?? ""} ${x.words ?? ""}`).includes(q) : !x.hidden || x.mine || x.id === on) && (!mine || x.mine)), [entries, q, mine, on]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => { const i = shown.findIndex((x) => x.id === on); return i < 0 ? null : { index: i }; }, [jump]);
  return (
    <div className="vp wk-list" tabIndex={-1}>
      {choosing && <Choosing {...choosing} />}
      <div className="ed-find"><Find value={query} label={label} onChange={(v) => { setTouched(jump); setQuery(v); }} />{!choosing && <Mine on={mine} kind={kind} onClick={() => { setTouched(jump); setMine(!mine); }} />}</div>
      {first}
      <VirtualList items={shown} itemHeight={rowHeight} gap={4} className="wk-rows" innerClassName="wk-lines" resetKey={`${rowHeight}|${q}|${mine}`} reveal={touched === jump ? null : reveal} empty={<p className="note">{t("editor.none")}</p>} getKey={(x) => x.id}
        renderItem={(x) => <span className={x.mine && !choosing ? "ed-mine" : undefined}><button type="button" className={`who${x.id === on ? " selected" : ""}`} title={x.sub ? `${x.name}, ${x.sub}` : x.name} onClick={() => { onPick(x.id); if (!choosing) showEditorPane("detail"); }}>{x.uid !== undefined && <Face uid={x.uid} />}<b>{x.name}{x.sub && <i>{x.sub}</i>}</b><small>{x.note}</small></button></span>} />
    </div>
  );
}

/** Someone of a team to show it by: its captain, else its first player. */
export const faceOf = (team?: EditedTeam) => team && (team.captain || team.places.find(([uid]) => uid)?.[0] || undefined);
/** What the wiki knows of the cartridge (where a shop is, when a match comes). null until it is read, or when it cannot be:
 *  the editor works without it. */
export function useWorld(gameCode: string): World | null {
  const { i18n } = useTranslation();
  const [world, setWorld] = useState<World | null>(null);
  useEffect(() => {
    let alive = true;
    loadWorld(gameCode, i18n.language).then((w) => { if (alive) setWorld(w); }).catch(() => { if (alive) setWorld(null); });
    return () => { alive = false; };
  }, [gameCode, i18n.language]);
  return world;
}
/** The letter the game writes beside a technique (T: shot from afar, B: stops a shot, C: follows another shot), with what it means. */
export function useLetters(gameCode: string): (id: number, whole?: boolean) => ReactNode {
  const { t, i18n } = useTranslation();
  const world = useWorld(gameCode);
  const moves = useMemo(() => new Map(world?.techniques.filter((m) => m.capability).map((m) => [m.id, m])), [world]);
  return (id, whole) => {
    const m = moves.get(id);
    if (!m?.capability || !world) return null;
    const letter = moveBadge(m, world.game, i18n.language), means = t(`wiki.letter.${m.capability}`);
    return <small className="wk-move-badge" title={whole ? undefined : means}>{whole ? <><b>{letter}</b>{means}</> : letter}</small>;
  };
}
/** A name the game keeps for a record without one. */
export const unnamed = (name: string) => /^(なし|[?？\s]*)$/.test(name);

/** Closes what is being chosen when another record is shown. */
export function useChoosing<T>(id: number | undefined, reveal = true): [T | null, (v: T | null) => void] {
  const [value, set] = useState<{ of: number | undefined; what: T } | null>(null);
  useEffect(() => set(null), [id]);
  const current = value && value.of === id ? value.what : null;
  return [current, (v) => {
    set(v === null ? null : { of: id, what: v });
    const pane = reveal ? pickerPane(current !== null, v !== null) : null;
    if (pane) showEditorPane(pane);
  }];
}
