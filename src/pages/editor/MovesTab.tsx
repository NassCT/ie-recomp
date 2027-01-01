// A special technique: its power, what it costs, its element, and who learns it.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, elementList, FaceTile, moveIcons } from "../../components/game";
import { Icon, type FilledName } from "../../icons/Icon";
import type { Element, Technique } from "../../data/types";
import { Group } from "../wiki/parts";
import { useEditing } from "./context";
import { EditorBack, Field, MoveColumn, Num, Range, Reset, useLetters } from "./parts";

export function MovesTab({ gameCode }: { gameCode: string }) {
  const { t } = useTranslation();
  const { book, list, get, before, edit, at, pick, go } = useEditing();
  const letterOf = useLetters(gameCode);
  const all = list("techniques"), players = list("players");
  const strongest = useMemo(() => all.filter((m) => m.kind === "shoot").reduce<Technique | undefined>((a, m) => (a && a.power >= m.power ? a : m), undefined), [book]); // eslint-disable-line react-hooks/exhaustive-deps
  const m = (at.id !== undefined && get("techniques", at.id)) || (strongest && get("techniques", strongest.id)) || all[0];
  const learners = useMemo(() => (m ? players.flatMap((p) => { const x = p.position ? p.techniques.find(([id]) => id === m.id) : undefined; return x ? [{ p, level: x[1] }] : []; }).sort((a, b) => a.level - b.level) : []), [players, m]);
  if (!m) return <p className="note">{t("editor.none")}</p>;
  const was = before("techniques", m.id) ?? m, locked = !book.can.techniques, talent = m.kind === "skill";
  const set = (field: string, change: (x: Technique) => void) => edit("techniques", m.id, change, field);
  const kin = all.filter((x) => x.kind === m.kind && x.power > 0), rank = (power: number) => kin.filter((x) => x.id !== m.id && x.power > power).length + 1;
  const partner = m.partner_technique !== undefined ? t("editor.partnerTechnique", { name: get("techniques", m.partner_technique)?.name ?? `#${m.partner_technique}` }) : null;
  const value = (key: "power" | "tp", icon: FilledName, name: string, most: number, scale: number) => (
    <div className="ed-val"><Icon name={icon} /><span>{name}</span><Range values={[m[key]]} before={[was[key]]} max={Math.max(scale, m[key])} labels={[name]} disabled={locked} onChange={(_, n) => set(key, (x) => { x[key] = n; })} />
      <Num value={m[key]} max={most} label={name} changed={m[key] !== was[key]} disabled={locked} onChange={(n) => set(key, (x) => { x[key] = n; })} />
      <small>{m[key] !== was[key] ? t("editor.was", { value: was[key] }) : ""}</small></div>
  );
  return (
    <div className="wk-body ed-body ed-wide">
      <MoveColumn gameCode={gameCode} on={m.id} onPick={(x) => pick(x.id)} />
      <div className="ed-stack ed-record" tabIndex={-1} key={m.id}>
        <EditorBack />
        <div className={`vp wk-move ed-title el-${m.element || "none"}`}><span><Icon name={moveIcons[m.kind] ?? "technique"} /></span>
          <div>{book.can.techniqueNames ? <Field label={t("editor.name")} changed={m.name !== was.name}><input value={m.name} maxLength={31} onChange={(e) => set("name", (x) => { x.name = e.target.value; })} /></Field> : <h2>{m.name}</h2>}{letterOf(m.id, true)}
            <div className="ed-traits">
              {book.can.techniqueNames ? <div className="chips">{Object.entries(moveIcons).map(([k, icon]) => <Chip key={k} icon={icon} on={m.kind === k} title={t(`editor.kinds.${k}`)} onClick={() => set("", (x) => { x.kind = k; })} />)}</div> : <span>{t(`editor.kinds.${m.kind}`)}</span>}
              <div className="chips">{elementList.map((e) => <Chip key={e} on={m.element === e} title={t(`editor.elements.${e}`)} onClick={() => !locked && set("", (x) => { x.element = e as Element; })}><ElementIcon element={e} /></Chip>)}</div>
              {(m.players ?? 1) > 1 && <span>{t("editor.members", { count: m.players })}</span>}{partner && <span>{t("editor.partner")}{t("editor.colon")}{partner}</span>}{m.partner_element && <span className="ed-with">{t("editor.partner")}<ElementIcon element={m.partner_element} /></span>}
              <Reset kind="techniques" id={m.id} />
            </div></div></div>
        <div className="vp ed-panel">
          {!talent && value("power", "power", t("editor.power"), 255, 150)}
          {value("tp", "technique", t("editor.tp"), book.most.tp, 100)}
          {!talent && m.power > 0 && kin.length > 1 && <p className="ed-note">{t("editor.rank", { rank: rank(m.power), count: kin.length, kind: t(`editor.kinds.${m.kind}`) })}{m.power !== was.power && ` · ${t("editor.was", { value: rank(was.power) })}`}</p>}
        </div>
        <div className="vp ed-panel ed-fill"><Group title={t("wiki.learners")} count={learners.length}>
          {learners.length ? <div className="tiles">{learners.map(({ p, level }) => <FaceTile key={p.id} player={{ uid: p.uid, name: p.short || p.name, element: p.element }} corner={level < 100 ? t("wiki.lv", { level }) : null} onClick={() => go({ tab: "players", id: p.id })} />)}</div> : <p className="ed-note">{t("wiki.noLearner")}</p>}
        </Group></div>
      </div>
    </div>
  );
}
