// A team: its eleven on the pitch, its bench, its formation and its kit.
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent, type MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, Face, FaceTile, PitchLines, useSize } from "../../components/game";
import { Sk, Tag } from "../../components/ui";
import { SHIRTS, lineOf, putPlayer, shirtsFor, swapPlaces, wearShirt, type EditedTeam } from "../../lib/editorBook";
import { movePoints, spotsOfPlaces, STEP } from "../../lib/editorRules";
import { showEditorPane } from "../../lib/editorTouch";
import { isMobileLayout } from "../../lib/mobile";
import { usePageKeys } from "../../lib/nav";
import { separate } from "../../lib/wiki";
import { useEditing } from "./context";
import { Choice, EditorBack, EntryColumn, faceOf, Field, PlayerColumn, Reset, unnamed, useChoosing } from "./parts";

const CARD: [number, number] = [132, 46], SMALL: [number, number] = [112, 38], TOUCH: [number, number] = [112, 44], TOUCH_WIDE: [number, number] = [132, 44];
/** Under this width (a phone held upright) four cards side by side fill the pitch: they show the name, not the face. */
const NARROW = 480;
/** The part of the field a side stands on, from its goal, lying on its side: x and y of the pitch from a point of the formation. */
const LONG = 2150, WIDE = 4096;
/** A move of a place that keeps it on that part; one the game already puts further may stay there. */
const within = (at: number, by: number, low: number, high: number) => Math.max(Math.min(at, low), Math.min(Math.max(at, high), at + by)) - at;
const toScreen = ([w, h]: [number, number], x: number, y: number): [number, number] => [w * (0.07 + ((4096 - y) / LONG) * 0.86), h * (0.06 + (x / WIDE) * 0.88)];

export function TeamsTab() {
  const { t } = useTranslation();
  const { book, list, get, before, edit, reset, changed, at, pick, go } = useEditing();
  const all = list("teams"), players = list("players");
  const team = (at.id !== undefined && get("teams", at.id)) || all[0];
  const [place, choose] = useChoosing<number>(team?.id);
  /** The formation itself is being changed: its places move instead of the players. */
  const [shaping, setShaping] = useChoosing<true>(team?.id, false);
  const byUid = useMemo(() => new Map(players.map((p) => [p.uid, p])), [players]);
  // Each kit once, under the first team that wears it in the game.
  const kits = useMemo(() => { const m = new Map<number, string>(); for (const x of all) { const g = before("teams", x.id) ?? x; if (g.kit !== undefined && !m.has(g.kit) && !unnamed(g.name)) m.set(g.kit, g.name); } return m; }, [book]); // eslint-disable-line react-hooks/exhaustive-deps
  const used = useMemo(() => new Set(book.now.teams.map((x) => before("teams", x.id)?.formation ?? x.formation)), [book]); // eslint-disable-line react-hooks/exhaustive-deps
  const entries = useMemo(() => all.map((x) => ({ id: x.id, name: x.name, uid: faceOf(x), note: book.formations[(x.formation ?? 0) - 1], mine: changed.teams.has(x.id), hidden: unnamed(x.name) })), [all, changed, book]);
  if (!team) return <p className="note">{t("editor.none")}</p>;
  const was = before("teams", team.id) ?? team, locked = !book.can.teams;
  const set = (field: string, change: (x: EditedTeam) => void) => edit("teams", team.id, change, field);
  const form = team.formation ? get("formations", team.formation) : undefined;
  const spots = form ? spotsOfPlaces(form.roles, form.places) : book.spots[(team.formation ?? 0) - 1] ?? [];
  const line = lineOf(team.places), items = list("items");
  // The substitutes and one free place: some teams of the game leave places empty before their last one.
  const free = team.places.findIndex(([uid], i) => i > 10 && i < SHIRTS && !uid);
  const bench = team.places.map((_, i) => i).filter((i) => i > 10 && (team.places[i][0] || i === free));
  const who = (uid: number) => byUid.get(uid);
  const nameOf = (uid: number) => { const p = who(uid); return p ? p.short || p.name : `#${uid}`; };
  const put = (i: number, uid: number) => set("", (x) => {
    const left = x.places[i][0], here = x.places.some(([u]) => u === uid);
    x.places = putPlayer(x.places, i, uid);
    // The captain who leaves the team gives the armband to who takes the place.
    if (left && left === x.captain && !here) x.captain = uid || x.places.find(([u]) => u)?.[0] || 0;
  });
  /** The numbers a player can take, with who wears each. */
  const shirts = (i: number) => {
    const own = team.places[i][1], all = shirtsFor(team.places, i);
    const named = all.map((n) => { const other = team.places.findIndex(([u, s], j) => u && j !== i && s === n); return [n, n === own || other < 0 ? String(n) : `${n}, ${nameOf(team.places[other][0])}`] as const; });
    return all.includes(own) ? named : [[own, String(own)] as const, ...named];
  };
  const formations = book.formations.map((name, i) => [i + 1, name] as const).filter(([id, name]) => id === team.formation || (/^[0-9-]+$/.test(name) && (book.game !== "ie3" || used.has(id))));
  const twice = (name: string) => formations.filter(([, n]) => n === name);
  const gear = (i: number, kind: "boots" | "gloves", label: string) => team.equipment && items.length > 0 && (
    <Field label={label} changed={team.equipment[i] !== was.equipment?.[i]}><Choice value={team.equipment[i]} disabled={locked} onChange={(v) => set("", (x) => { x.equipment![i] = Number(v); })}
      options={[...(items.some((o) => o.id === team.equipment![i] && o.kind === kind) ? [] : [[team.equipment[i], items.find((o) => o.id === team.equipment![i])?.name ?? "–"] as const]), ...items.filter((o) => o.kind === kind).map((o) => [o.id, o.name] as const)]} /></Field>
  );
  const sharing = shaping ? all.filter((x) => x.formation === team.formation && x.id !== team.id && !unnamed(x.name)) : [];
  // IE3 cutscenes name specific opponent players; removing them from the team can crash the match.
  const sceneNeeded = team.number !== undefined ? book.scenePlayers?.get(team.number) : undefined;
  const present = new Set(team.places.map(([u]) => u).filter(Boolean));
  const missingScene = sceneNeeded ? sceneNeeded.filter((u) => !present.has(u)) : [];
  const removedUnknown = sceneNeeded === null ? [...new Set(was.places.map(([u]) => u).filter((u) => u && !present.has(u)))] : [];
  const slotScene = place !== null && !!sceneNeeded?.includes(team.places[place][0]);

  return (
    <div className="wk-body ed-body">
      {place === null ? <EntryColumn name="teams" kind="teams" label={t("wiki.findTeam")} entries={entries} on={team.id} onPick={(id) => pick(id)} />
        : <PlayerColumn on={who(team.places[place][0])?.id} onPick={(p) => { put(place, p.uid); choose(null); }}
          choosing={{ title: team.places[place][0] ? t("editor.replace", { name: nameOf(team.places[place][0]) }) : t("editor.addPlayer"), onClose: () => choose(null), more: team.places[place][0] > 0 && (
            <div className="ed-slot">
              <Field label={t("editor.shirt")}><Choice label={t("editor.shirt")} value={team.places[place][1]} disabled={locked} onChange={(v) => { const { places, at } = wearShirt(team.places, place, Number(v)); set("", (x) => { x.places = places; }); choose(at); }} options={shirts(place)} /></Field>
              <Chip on={team.captain === team.places[place][0]} onClick={() => set("", (x) => { x.captain = x.places[place][0]; })}>{t("editor.captain")}</Chip>
              {who(team.places[place][0]) && <Chip icon="pen" title={t("editor.openPlayer")} onClick={() => go({ tab: "players", id: who(team.places[place][0])!.id })} />}
              {place > 10 && <Chip onClick={() => { put(place, 0); choose(null); }}>{t("editor.remove")}</Chip>}
              {slotScene && <p className="ed-note ed-warn" role="alert"><Tag tone="warn" size="sm">{t("editor.sceneWarning")}</Tag> {t("editor.scenePlayerSlot")}</p>}
            </div>) }} />}
      <div className="ed-club ed-record" tabIndex={-1} key={team.id}>
        <EditorBack />
        <div className="vp ed-panel ed-fields ed-many">
          <Field label={t("editor.teamName")} changed={team.name !== was.name} wide><input value={team.name} maxLength={31} readOnly={locked} onChange={(e) => set("name", (x) => { x.name = e.target.value; })} /></Field>
          {formations.length > 0 && <Field label={t("editor.formation")} changed={team.formation !== was.formation}><Choice value={team.formation ?? 0} disabled={locked} onChange={(v) => { setShaping(null); set("", (x) => { x.formation = Number(v); }); }}
            options={formations.map(([id, name]) => [id, twice(name).length > 1 ? `${name} (${twice(name).findIndex(([n]) => n === id) + 1})` : name] as const)} /></Field>}
          {team.kit !== undefined && <Field label={t("editor.kit")} changed={team.kit !== was.kit}><Choice value={team.kit} disabled={locked} onChange={(v) => set("", (x) => { x.kit = Number(v); })} options={[...(kits.has(team.kit) ? [] : [[team.kit, "–"] as const]), ...kits]} /></Field>}
          {gear(0, "boots", t("editor.boots"))}{gear(1, "boots", t(book.game === "ie3" ? "editor.keeperBoots" : "editor.boots2"))}{gear(2, "gloves", t("editor.gloves"))}
          <Reset kind="teams" id={team.id} />
        </div>
        {spots.length === 11 ? <Line key={`${team.formation}`} team={team} line={line} spots={spots} shaping={!!shaping} on={place} nameOf={nameOf} locked={locked} onPlace={(i) => choose(place === i ? null : i)}
          onSwap={(a, b) => set("", (x) => { x.places = swapPlaces(x.places, a, b); })}
          onMove={(i, dx, dy) => form && edit("formations", form.id, (x) => { const [px, py] = x.places[i][0]; x.places = movePoints(x.places, i, 0, within(px, dx, 0, WIDE), within(py, dy, WIDE - LONG, WIDE), true); }, `place${i}`)} />
          : <div className="vp ed-fill"><div className="tiles">{line.map(tile)}</div></div>}
        {spots.length === 11 && !shaping && <div className="vp ed-touch-roster"><h3 className="vt">{t("editor.players")}</h3><div className="tiles">{line.map(tile)}</div></div>}
        <div className="vp ed-bench">
          <div className="ed-tip">
            {shaping ? <p>{sharing.length ? t("editor.shapeShared", { teams: sharing.slice(0, 4).map((x) => x.name).join(", ") + (sharing.length > 4 ? "…" : ""), count: sharing.length }) : t("editor.shapeHint")}</p> : <p>{t("editor.lineHint")}{book.game === "ie2" && team.id !== 0 && ` ${t("editor.recruitedHint", { option: t("editor.keepRecruited") })}`}</p>}
            {form && spots.length === 11 && <><Sk size="sm" icon="pitch" on={!!shaping} onClick={() => { choose(null); setShaping(shaping ? null : true); if (!shaping) showEditorPane("pitch"); }}>{t(shaping ? "editor.shapeDone" : "editor.shape")}</Sk>
              {changed.formations.has(form.id) && <Sk size="sm" icon="refresh" onClick={() => reset("formations", form.id)}>{t("editor.shapeReset")}</Sk>}</>}
          </div>
          {missingScene.length > 0 && <p className="ed-note ed-warn" role="alert"><Tag tone="warn" size="sm">{t("editor.sceneWarning")}</Tag> {t("editor.scenePlayerMissing", { players: missingScene.map(nameOf).join(", "), count: missingScene.length })}</p>}
          {missingScene.length === 0 && removedUnknown.length > 0 && <p className="ed-note ed-warn" role="alert"><Tag tone="warn" size="sm">{t("editor.sceneWarning")}</Tag> {t("editor.sceneUnknownMissing", { players: removedUnknown.map(nameOf).join(", "), count: removedUnknown.length })}</p>}
          {bench.length > 0 && <div className="wk-strip">{bench.map((i) => (team.places[i][0]
            ? tile(i)
            : <button key={i} type="button" className={`ed-add${place === i ? " selected" : ""}`} title={t("editor.addPlayer")} aria-label={t("editor.addPlayer")} disabled={locked} onClick={() => choose(place === i ? null : i)}>+</button>))}</div>}
        </div>
      </div>
    </div>
  );

  function tile(i: number) {
    const [uid, shirt] = team.places[i];
    return <FaceTile key={i} player={{ uid, name: uid ? nameOf(uid) : t("editor.addPlayer"), element: who(uid)?.element ?? "" }} corner={shirt || null} on={place === i} onClick={() => !locked && choose(place === i ? null : i)} />;
  }
}

/** The eleven on the pitch. A card dropped on another changes places with it; while the formation is shaped, it moves the place itself. */
function Line({ team, line, spots, shaping, on, locked, nameOf, onPlace, onSwap, onMove }: {
  team: EditedTeam; line: number[]; spots: [number, number, number][]; shaping: boolean; on: number | null; locked: boolean;
  nameOf: (uid: number) => string; onPlace: (place: number) => void; onSwap: (a: number, b: number) => void; onMove: (spot: number, dx: number, dy: number) => void;
}) {
  const { t } = useTranslation();
  const { list } = useEditing();
  const players = list("players");
  const [ref, size] = useSize();
  const touch = isMobileLayout(), narrow = touch && size[0] < NARROW;
  const card = useMemo<[number, number]>(() => (narrow ? [Math.min(92, Math.floor(size[0] / 4) - 3), 44] : touch ? (size[0] < 700 ? TOUCH : TOUCH_WIDE) : size[0] < 860 || size[1] < 330 ? SMALL : CARD), [touch, narrow, size]);
  const centres = useMemo(() => {
    if (!size[0]) return [];
    const raw = spots.map(([, x, y]) => toScreen(size, x, y));
    return shaping ? raw : separate(raw, [card[0] + 4, card[1] + 4], size, "y");
  }, [spots, size, card, shaping]);
  type Drag = { spot: number; dx: number; dy: number; over: number | null };
  const [drag, setDrag] = useState<Drag | null>(null);
  const dragRef = useRef<Drag | null>(null);
  const updateDrag = (next: Drag | null) => { dragRef.current = next; setDrag(next); };
  const [held, setHeld] = useState<number | null>(null);
  const start = useRef<{ id: number; spot: number; x: number; y: number; moved: boolean; released: boolean } | null>(null);
  const suppressClick = useRef(false);
  useEffect(() => { if (!shaping) setHeld(null); }, [shaping]);
  const across = (dy: number) => Math.round((dy / (size[1] * 0.88)) * WIDE), along = (dx: number) => -Math.round((dx / (size[0] * 0.86)) * LONG);
  const nudge = (dx: number, dy: number) => { if (held !== null) onMove(held, dy * STEP * 2, -dx * STEP * 2); };
  // With a controller: A takes the place, the D-pad moves it, A or B puts it down.
  usePageKeys(shaping && held !== null ? {
    side: (step) => { nudge(step, 0); return true; }, up: () => nudge(0, -1), down: () => nudge(0, 1), scrolls: true, back: () => { setHeld(null); return true; },
  } : on !== null ? { back: () => { onPlace(on); return true; } } : {});

  const down = (e: PointerEvent<HTMLButtonElement>, spot: number) => {
    if (e.button !== 0 || locked) return;
    if (start.current && !start.current.released) {
      // A second finger must not swap the first card or open its picker.
      if (start.current.id !== e.pointerId) { suppressClick.current = true; start.current.released = true; updateDrag(null); }
      return;
    }
    try { e.currentTarget.setPointerCapture(e.pointerId); } catch { /* implicit capture on touch */ }
    start.current = { id: e.pointerId, spot, x: e.clientX, y: e.clientY, moved: false, released: false };
    suppressClick.current = false; updateDrag(null);
    if (!isMobileLayout()) setHeld(null);
  };
  const move = (e: PointerEvent, spot: number) => {
    const s = start.current;
    if (!s || s.id !== e.pointerId || s.spot !== spot || s.released || !size[0] || !size[1]) return;
    const dx = e.clientX - s.x, dy = e.clientY - s.y;
    if (!s.moved && Math.abs(dx) + Math.abs(dy) < 6) return;
    s.moved = true;
    suppressClick.current = true;
    if (shaping) { if (isMobileLayout()) setHeld(spot); onMove(spot, across(dy), along(dx)); s.x = e.clientX; s.y = e.clientY; return; }
    const [x, y] = [centres[spot][0] + dx, centres[spot][1] + dy];
    const over = centres.findIndex((c, i) => i !== spot && Math.abs(c[0] - x) < card[0] / 2 && Math.abs(c[1] - y) < card[1] / 2);
    updateDrag({ spot, dx, dy, over: over < 0 ? null : over });
  };
  const up = (e: PointerEvent<HTMLButtonElement>) => {
    const s = start.current;
    if (!s || s.id !== e.pointerId || s.released) return;
    // Use the last pointer coordinates and synchronous drag target, even when
    // pointerup precedes React rendering the preceding pointermove.
    move(e, s.spot);
    const d = dragRef.current;
    if (d?.over != null) onSwap(line[d.spot], line[d.over]);
    s.released = true;
    updateDrag(null);
  };
  const cancel = (e: PointerEvent<HTMLButtonElement>) => {
    if (start.current?.id !== e.pointerId || start.current.released) return;
    suppressClick.current = true; start.current = null; updateDrag(null);
  };
  const click = (e: MouseEvent<HTMLButtonElement>, spot: number) => {
    if (locked || (e.detail !== 0 && (suppressClick.current || (start.current && !start.current.released)))) return;
    if (shaping) setHeld(held === spot ? null : spot); else onPlace(line[spot]);
  };
  const keys = (e: KeyboardEvent, spot: number) => {
    const by: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    if (!shaping || held !== spot || !by[e.key]) return;
    e.preventDefault(); e.stopPropagation();
    nudge(...by[e.key]);
  };
  return (
    <div className="ed-pitch-group" tabIndex={-1} onBlur={(e) => { if (isMobileLayout() && e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setHeld(null); }}>
      <div className="ed-pitch-wrap"><div className={`pitch${shaping ? " shaping" : ""}${narrow ? " names" : ""}`} ref={ref}><PitchLines />
      {line.map((i, spot) => {
        if (!centres[spot]) return null;
        const uid = team.places[i][0], p = players.find((x) => x.uid === uid), moved = drag?.spot === spot;
        return (
          <button key={spot} type="button" className={`pcard${on === i || held === spot || drag?.over === spot ? " selected" : ""}${moved ? " dragged" : ""}`} title={uid ? nameOf(uid) : t("editor.addPlayer")}
            style={{ left: centres[spot][0] + (moved ? drag.dx : 0), top: centres[spot][1] + (moved ? drag.dy : 0), width: card[0], height: card[1] }}
            onPointerDown={(e) => down(e, spot)} onPointerMove={(e) => move(e, spot)} onPointerUp={up} onPointerCancel={cancel} onLostPointerCapture={cancel} onClick={(e) => click(e, spot)} onKeyDown={(e) => keys(e, spot)} onBlur={() => { if (!isMobileLayout()) setHeld(null); }}>
            {uid ? <Face uid={uid} element={p?.element ?? ""} /> : <span className="face" />}{team.captain === uid && uid > 0 && <u title={t("editor.captain")}>C</u>}
            <span><b>{uid ? nameOf(uid) : "–"}</b><small>{p && <ElementIcon element={p.element} />}{p?.position && t(`wiki.pos.${p.position}`)}<i>{team.places[i][1] || ""}</i></small></span>
          </button>
        );
      })}
      </div></div>
      {shaping && held !== null && <div className="ed-shape-touch" role="group" aria-label={t("editor.shape")}>
        <Sk label={t("editor.nudgeLeft")} onClick={() => nudge(-1, 0)}>←</Sk>
        <Sk label={t("editor.nudgeUp")} onClick={() => nudge(0, -1)}>↑</Sk>
        <Sk label={t("editor.nudgeDown")} onClick={() => nudge(0, 1)}>↓</Sk>
        <Sk label={t("editor.nudgeRight")} onClick={() => nudge(1, 0)}>→</Sk>
        <Sk onClick={() => setHeld(null)}>{t("editor.shapeDone")}</Sk>
      </div>}
    </div>
  );
}
