// The special techniques: a ranking with its filters, who learns each one and where its manual is.
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementChips, ElementIcon, FaceTile, Find, Meter, moveIcons, MoveRow } from "../../components/game";
import { Icon } from "../../icons/Icon";
import { VirtualList } from "../../components/VirtualList";
import type { Element, WorldMove } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { visibleWikiRecord } from "../../lib/wikiNav";
import { castOf, moveBadge, playerLabel, powerOf, shopRegion } from "../../lib/wiki";
import { Theatre } from "../../components/Theatre";
import { EditLink, Group, Line } from "./parts";
import { useKept, useWiki } from "./context";

const kinds = ["shoot", "dribble", "block", "catch", "skill"];
type Order = "power" | "tp" | "name";
interface Filter { query: string; kind: string; element: Element; order: Order; capability?: WorldMove["capability"] | "" }

export function MovesTab() {
  const { t, i18n } = useTranslation();
  const { version, world, index, at, go, pick, jump, nameOf, regionOf } = useWiki();
  const [filter, setFilter] = useKept<Filter>("moves", { query: "", kind: "", element: "", order: "power", capability: "" });
  // A filter changed since the last link: the list starts again from the top.
  const [touched, setTouched] = useState(-1);
  const set = (change: Partial<Filter>) => { setTouched(jump); setFilter({ ...filter, ...change }); };
  const list = useMemo(() => {
    const q = foldQuery(filter.query), names = new Intl.Collator(i18n.language);
    const by = (a: WorldMove, b: WorldMove) => names.compare(a.name, b.name);
    return world.techniques.filter((m) => (!filter.kind || m.kind === filter.kind) && (!filter.element || m.element === filter.element) && (!filter.capability || m.capability === filter.capability) && (!q || foldQuery(m.name).includes(q)))
      .sort((a, b) => (filter.order === "name" ? 0 : filter.order === "tp" ? b.tp - a.tp : powerOf(b) - powerOf(a)) || by(a, b));
  }, [world, filter, i18n.language]);
  const move = visibleWikiRecord(list, at.id);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const reveal = useMemo(() => { const i = list.findIndex((m) => m === move); return i < 0 ? null : { index: i }; }, [jump]);
  const learners = move ? [...(index.learners.get(move.id) ?? [])].filter((l) => l.player.position).sort((a, b) => a.level - b.level) : [];
  // Two versions of a player learn it: their teams tell them apart.
  const namesakes = new Set(learners.map((l) => l.player.name).filter((n, i, all) => all.indexOf(n) !== i));
  const cast = useMemo(() => (move ? castOf(world, move.id, learners.map((l) => l.player.uid)) : null), [world, move]); // eslint-disable-line react-hooks/exhaustive-deps
  const manuals = move ? index.manuals.get(move.id) ?? [] : [];
  const capabilityLabel = (m: WorldMove) => m.capability && t(m.capability === "long" ? "wiki.longShot" : m.capability === "chain" ? "wiki.chainShot" : "wiki.shotBlock");
  const chests = manuals.flatMap((m) => index.chests.get(m.id) ?? []), sellers = manuals.flatMap((m) => index.sellers.get(m.id) ?? []);
  return (
    <div className="wk-body wk-moves">
      <div className="wk-filters">
        <Find value={filter.query} label={t("wiki.findMove")} onChange={(query) => set({ query })} />
        <div className="chips">{kinds.map((k) => <Chip key={k} on={filter.kind === k} icon={moveIcons[k]} onClick={() => set({ kind: filter.kind === k ? "" : k })}>{t(`editor.kinds.${k}`)}</Chip>)}</div>
        <ElementChips value={filter.element} onChange={(element) => set({ element })} />
        {world.techniques.some((m) => m.capability) && <select data-list value={filter.capability ?? ""} aria-label={t("wiki.moveCapability")} onChange={(e) => set({ capability: e.target.value as Filter["capability"] })}>
          <option value="">{t("wiki.allCapabilities")}</option><option value="long">{t("wiki.longShot")}</option><option value="chain">{t("wiki.chainShot")}</option><option value="block">{t("wiki.shotBlock")}</option>
        </select>}
        <span className="wk-count">{list.length}</span>
        <select data-list value={filter.order} aria-label={t("wiki.sort")} onChange={(e) => set({ order: e.target.value as Order })}>{(["power", "tp", "name"] as const).map((o) => <option key={o} value={o}>{t(o === "name" ? "wiki.orders.name" : `editor.${o}`)}</option>)}</select>
      </div>
      <div className="vp wk-list">
        <VirtualList items={list} itemHeight={38} gap={4} className="wk-rows" innerClassName="wk-lines" resetKey={`${filter.query}|${filter.kind}|${filter.element}|${filter.capability}|${filter.order}`} reveal={touched === jump ? null : reveal} empty={<p className="note">{t("editor.none")}</p>} getKey={(m) => m.id}
          renderItem={(m) => <MoveRow move={m} on={m === move} onClick={() => pick({ tab: "moves", id: m.id })}>{m.capability && <small className="wk-move-badge" title={capabilityLabel(m)}>{moveBadge(m, world.game, i18n.language)}</small>}<Meter to={powerOf(m)} max={150} /><strong>{powerOf(m) || "–"}</strong><small>{t("editor.tp")} {m.tp}</small></MoveRow>} />
      </div>
      {move && <div className="vp wk-side" key={move.id}>
        <div className={`wk-move el-${move.element || "none"}`}><span><Icon name={moveIcons[move.kind] ?? "technique"} /></span>
          <div><h2>{move.name}</h2><p><ElementIcon element={move.element} />{t(`editor.kinds.${move.kind}`)}{powerOf(move) > 0 && <span>{t("editor.power")}<b>{powerOf(move)}</b></span>}<span>{t("editor.tp")}<b>{move.tp}</b></span>{move.players > 1 && <span>{t("wiki.doneBy", { count: move.players })}</span>}{move.capability && <span>{moveBadge(move, world.game, i18n.language)} · {capabilityLabel(move)}</span>}</p></div><EditLink to={{ tab: "moves", id: move.id }} /></div>
        {move.kind !== "skill" && (cast ? <Theatre version={version} move={move} {...cast} /> : <p className="note" role="status">{t("wiki.noTechnique3d")}</p>)}
        {move.description && <p className="wk-item-description">{move.description}</p>}
        {!!move.evolution?.length && <Group title={t("wiki.moveEvolution")}>
          <div className="wk-evolution">{move.evolution.map((stage) => <div key={stage.label}><b>{stage.label}</b><span>{t("wiki.useCount", { count: stage.uses })}</span><small>{t("wiki.powerBonus", { points: stage.powerBonus })}</small></div>)}</div>
        </Group>}
        <Group title={t("wiki.learners")} count={learners.length}>{learners.length ? <div className="tiles">{learners.map(({ player, level }) => <FaceTile key={player.uid} player={namesakes.has(player.name) ? { ...player, name: playerLabel(player.name, index.teams.get(player.uid)?.[0]?.name) } : player} titleName={player.name} team={index.teams.get(player.uid)?.[0]?.name} corner={level < 100 ? t("wiki.lv", { level }) : null} onClick={() => go({ tab: "players", id: player.uid })} />)}</div> : <p className="wk-note">{t(manuals.length ? "wiki.manualOnly" : "wiki.noLearner")}</p>}</Group>
        <Group title={t("editor.itemKinds.manual")}>{chests.length + sellers.length > 0 ? <div className="lns">
          {chests.map((c, i) => <Line key={`c${i}`} icon="chest" note={regionOf(c.place)} onClick={() => go({ tab: "map", id: c.place })}>{nameOf(c.place)}</Line>)}
          {sellers.map((s, i) => <Line key={`s${i}`} icon="shop" note={shopRegion(index, s) || manuals[0].price} onClick={() => go({ tab: "items", shop: s.id, id: manuals[0].id })}>{s.name || `#${s.id}`}</Line>)}
        </div> : <p className="wk-note">{t(manuals.length ? "wiki.manualNowhere" : "wiki.noManual")}</p>}</Group>
      </div>}
    </div>
  );
}
