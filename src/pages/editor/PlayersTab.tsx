// A player: who they are, their statistics from level 1 to 99, and the techniques they learn.
import { useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, elementList, Face, moveIcons, positions, statIcons, statKeys } from "../../components/game";
import { SaveEditor } from "../../components/SaveEditor";
import { Sk } from "../../components/ui";
import { Icon, type FilledName } from "../../icons/Icon";
import type { Element, Save } from "../../data/types";
import { SAVES_CHANGED } from "../../lib/cloud";
import { readSave, taughtSlots, writeSave } from "../../data/saveEdit";
import { errorText } from "../../lib/errors";
import { sameValue } from "../../lib/editor3ds";
import type { EditedPlayer } from "../../lib/editorBook";
import { GROWTH } from "../../lib/editorRules";
import { Group } from "../wiki/parts";
import { useEditing } from "./context";
import { Choice, EditorBack, Field, MoveColumn, Num, PlayerColumn, Range, Reset, useChoosing } from "./parts";

/** Not learnt by level: a manual or an event. */
const BY_EVENT = 100;

export function PlayersTab({ gameCode, save, running }: { gameCode: string; save?: Save | null; running: boolean }) {
  const { t, i18n } = useTranslation();
  const { book, list, get, before, edit, unsaved, at, pick, go } = useEditing();
  const all = list("players");
  const p = (at.id !== undefined && get("players", at.id)) || all.find((x) => x.position) || all[0];
  const [slot, choose] = useChoosing<number>(p?.id);
  const [known, setKnown] = useState(false);
  const shared = useMemo(() => (p?.price ? all.filter((x) => x.price === p.price).length : 0), [all, p]);
  const moves = useMemo(() => new Map(list("techniques").map((m) => [m.id, m])), [list]);
  if (!p) return <p className="note">{t("editor.none")}</p>;
  const was = before("players", p.id) ?? p, locked = !book.can.players;
  const set = (field: string, change: (x: EditedPlayer) => void) => edit("players", p.id, change, field);
  const lv = [t("editor.level1"), t("editor.level99")];

  const row = (key: string, icon: FilledName, name: string, of: (x: EditedPlayer) => [number, number, number], most: number, scale: number) => {
    const v = of(p), g = of(was);
    return (
      <div className="ed-st" key={key}><Icon name={icon} /><span>{name}</span>
        <Num value={v[0]} max={Math.max(v[0], Math.min(most, v[1]))} label={`${name}, ${lv[0]}`} changed={v[0] !== g[0]} disabled={locked} onChange={(n) => set(`${key}0`, (x) => { of(x)[0] = n; })} />
        <Range values={[v[0], v[1]]} before={[g[0], g[1]]} max={Math.max(scale, v[0], v[1])} labels={lv.map((l) => `${name}, ${l}`)} disabled={locked} onChange={(i, n) => set(`${key}${i}`, (x) => { const r = of(x); r[i] = Math.min(Math.max(most, v[i]), i ? Math.max(n, r[0]) : Math.min(n, r[1])); })} />
        <Num value={v[1]} min={Math.min(v[0], v[1])} max={most} label={`${name}, ${lv[1]}`} changed={v[1] !== g[1]} disabled={locked} onChange={(n) => set(`${key}1`, (x) => { of(x)[1] = n; })} />
        <Choice value={v[2]} label={`${name}, ${t("editor.peak")}`} disabled={locked} options={[...(GROWTH.some(([c]) => c === v[2]) ? [] : [[v[2], "–"] as const]), ...GROWTH.map(([c, level]) => [c, `${level}`] as const)]} onChange={(n) => set(`${key}2`, (x) => { of(x)[2] = Number(n); })} />
      </div>
    );
  };

  return (
    <div className="wk-body ed-body">
      {slot === null ? <PlayerColumn on={p.id} onPick={(x) => pick(x.id)} />
        : <MoveColumn gameCode={gameCode} on={p.techniques[slot][0]} choosing={{ title: t("editor.pickMove"), onClose: () => choose(null) }}
          first={p.techniques[slot][0] > 0 && <Sk size="sm" onClick={() => { set("", (x) => { x.techniques[slot] = [0, 0]; }); choose(null); }}>{t("editor.noMove")}</Sk>}
          onPick={(m) => { set("", (x) => { x.techniques[slot] = [m.id, x.techniques[slot][1] || 1]; }); choose(null); }} />}
      <div className="ed-sheet ed-record" tabIndex={-1} key={p.id}>
        <EditorBack />
        <div className={`vp ed-hero el-${p.element || "none"}`}>
          <Face uid={p.uid} element={p.element} />
          <div className="ed-who">
            <div className="ed-fields">
              <Field label={t("editor.name")} changed={p.name !== was.name}><input value={p.name} maxLength={p.nickname != null ? 23 : book.most.name} readOnly={locked} onChange={(e) => set("name", (x) => { x.name = e.target.value; })} /></Field>
              <Field label={t("editor.short")} changed={p.short !== was.short}><input value={p.short} maxLength={book.most.short} readOnly={locked} onChange={(e) => set("short", (x) => { x.short = e.target.value; })} /></Field>
            </div>
            <div className="ed-traits">
              <div className="chips">{positions.map((o) => <Chip key={o} on={p.position === o} onClick={() => !locked && set("", (x) => { x.position = o; })}>{t(`editor.positions.${o}`)}</Chip>)}</div>
              <div className="chips">{elementList.map((e) => <Chip key={e} on={p.element === e} title={t(`editor.elements.${e}`)} onClick={() => !locked && set("", (x) => { x.element = e as Element; })}><ElementIcon element={e} /></Chip>)}</div>
              <Chip on={p.female} onClick={() => !locked && set("", (x) => { x.female = !x.female; })}>{t("editor.female")}</Chip>
              <Reset kind="players" id={p.id} />
            </div>
          </div>
        </div>
        {p.stats.length > 0 && <div className="vp ed-panel">
          <div className="ed-st ed-st-head"><b>{t("wiki.stats")}</b><small>{lv[0]}</small><i /><small>{lv[1]}</small><small title={t("editor.peakHelp")}>{t("editor.peak")}</small></div>
          {row("fp", "heart", t("editor.fp"), (x) => x.fp, book.most.points, 255)}{row("tp", "technique", t("editor.tp"), (x) => x.tp, book.most.points, 255)}
          {statKeys.map((k, i) => row(k, statIcons[i], t(`editor.stats.${k}`), (x) => x.stats[i], book.most.stat, 110))}
          {book.game !== "ie3" && <p className="ed-note">{t("editor.statNote")}</p>}
        </div>}
        <div className="vp ed-panel ed-learnt">
          {p.techniques.length > 0 && <Group title={t("editor.learns")}>
            <div className="lns">{p.techniques.map(([id, level], i) => {
              const m = moves.get(id), g = was.techniques[i];
              return (
                <div key={i} className={`ed-move${sameValue(g, [id, level]) ? "" : " changed"}${slot === i ? " on" : ""}`}>
                  <button type="button" className="mv" title={t("editor.pickMove")} disabled={locked} onClick={() => choose(slot === i ? null : i)}>
                    <span className={`mv-kind el-${m?.element || "none"}`}>{id > 0 && <Icon name={moveIcons[m?.kind ?? ""] ?? "technique"} />}</span><b>{id ? m?.name ?? `#${id}` : t("editor.noMove")}</b></button>
                  {id > 0 && <><Chip on={level >= BY_EVENT} title={t("wiki.notByLevel")} icon="book" onClick={() => !locked && set("", (x) => { x.techniques[i][1] = level >= BY_EVENT ? (g?.[0] === id && g[1] < BY_EVENT ? g[1] : 1) : BY_EVENT; })} />
                    {level < BY_EVENT ? <Num value={level} min={1} max={99} label={t("editor.learnt")} changed={g?.[1] !== level} disabled={locked} onChange={(n) => set(`learnt${i}`, (x) => { x.techniques[i][1] = n; })} /> : <span className="nb-none" />}</>}
                </div>
              );
            })}</div>
            {p.techniques.some(([id]) => id > 0) && <p className="ed-note">{t("editor.learntNote")}</p>}
            {save && book.game !== "ie3" && <Teach key={p.uid} gameCode={gameCode} save={save} running={running} player={p} was={was} unsaved={unsaved("players", p.id)} onEdit={() => setKnown(true)} />}
          </Group>}
          {(p.transfer || p.search) && <Group title={t("editor.recruit")}>
            {(["transfer", "search"] as const).map((k) => p[k] && (
              <div className="ed-pay" key={k}><span>{t(k === "search" ? "editor.searchPlace" : "editor.transfer")}</span>
                <Field label={t("editor.recruitLevel")}><Num value={p[k]![0]} min={1} max={99} label={t("editor.recruitLevel")} changed={p[k]![0] !== was[k]?.[0]} onChange={(n) => set(`${k}0`, (x) => { x[k]![0] = n; })} /></Field>
                <Field label={t("editor.recruitCost")}><Num value={p[k]![1]} max={65535} label={t("editor.recruitCost")} changed={p[k]![1] !== was[k]?.[1]} onChange={(n) => set(`${k}1`, (x) => { x[k]![1] = n; })} /></Field></div>))}
            {shared > 1 && <p className="ed-note">{t("editor.recruitNote", { count: shared })}</p>}
          </Group>}
          {book.curves.length > 0 && <Group title={t("editor.xpTitle")}>
            <Choice value={p.curve ?? 0} label={t("editor.xpTitle")} disabled={locked} onChange={(v) => set("", (x) => { x.curve = Number(v); })}
              options={[...(book.curves.some((c) => c.id === p.curve) ? [] : [[p.curve ?? 0, "–"] as const]), ...[...book.curves].sort((a, b) => a.xp[a.xp.length - 1] - b.xp[b.xp.length - 1]).map((c) => [c.id, t("editor.xpAt99", { xp: c.xp[c.xp.length - 1].toLocaleString(i18n.language) })] as const)]} />
          </Group>}
          <PlaysIn uid={p.uid} onGo={(id) => go({ tab: "teams", id })} />
        </div>
      </div>
      {known && save && createPortal(<>
        <div className="veil" onClick={() => setKnown(false)} />
        <SaveEditor gameCode={gameCode} save={save} running={running} focusUid={p.uid} onClose={() => setKnown(false)} />
      </>, document.querySelector(".app") ?? document.body)}
    </div>
  );
}

/** A save keeps the techniques learned: the ones of the mod are put there only when asked. */
function Teach({ gameCode, save, running, player, was, unsaved, onEdit }: { gameCode: string; save: Save; running: boolean; player: EditedPlayer; was: EditedPlayer; unsaved: boolean; onEdit: () => void }) {
  const { t, i18n } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [said, say] = useState<{ text: string; error?: boolean } | null>(null);
  const teach = async () => {
    setBusy(true); say(null);
    try {
      const known = (await readSave(save.id, i18n.language, gameCode)).players.find((x) => x.uid === player.uid);
      const slots = known?.techniques && taughtSlots(known.techniques, was.techniques, player.techniques);
      if (slots) {
        await writeSave(save.id, { items: [], levels: [], techniques: [[player.uid, slots]] }, i18n.language, gameCode);
        window.dispatchEvent(new Event(SAVES_CHANGED));
      }
      say({ text: t(!known ? "editor.teachAbsent" : slots ? "editor.teachDone" : "editor.teachNone") });
    } catch (e) { say({ text: errorText(e, t), error: true }); } finally { setBusy(false); }
  };
  return <>
    <div className="ed-teach">{!sameValue(player.techniques.map(([id]) => id), was.techniques.map(([id]) => id)) && <Sk size="sm" icon="save" disabled={running || busy || unsaved} title={t(unsaved ? "editor.teachSave" : "editor.teachHint")} onClick={() => void teach()}>{t("editor.teach")}</Sk>}
      <Sk size="sm" icon="pen" disabled={running || busy} onClick={onEdit}>{t("editor.knownEdit")}</Sk></div>
    {said && <p className={`ed-note${said.error ? " ed-warn" : ""}`} role={said.error ? "alert" : "status"}>{said.text}</p>}
  </>;
}

/** The teams the player is in. */
function PlaysIn({ uid, onGo }: { uid: number; onGo: (team: number) => void }) {
  const { t } = useTranslation();
  const { list } = useEditing();
  const teams = list("teams").filter((x) => x.places.some(([u]) => u === uid)).slice(0, 8);
  return teams.length > 0 ? <Group title={t("editor.teams")}><div className="chips">{teams.map((x) => <Chip key={x.id} icon="pitch" onClick={() => onGo(x.id)}>{x.name}</Chip>)}</div></Group> : null;
}
