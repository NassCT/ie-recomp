// The special techniques: a ranking with its filters, who learns each one and where its manual is.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementChips, ElementIcon, FaceTile, Find, KindIcon } from "../../components/game";
import type { Element, WorldMove } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { visibleWikiRecord } from "../../lib/wikiNav";
import { moveBadge, moveLines, playerLabel, powerOf, shopRegion } from "../../lib/wiki";
import { MoveTile } from "./MoveTile";
import { EditLink, Group, Line, MoveScene, Tiles } from "./parts";
import { useKept, useWiki } from "./context";

const kinds = ["shoot", "dribble", "block", "catch", "skill"];
type Order = "power" | "tp" | "name";
interface Filter { query: string; kind: string; element: Element; order: Order; capability?: WorldMove["capability"] | "" }

export function MovesTab() {
  const { t, i18n } = useTranslation();
  const { world, index, at, go, pick, nameOf, regionOf } = useWiki();
  const [filter, setFilter] = useKept<Filter>("moves", { query: "", kind: "", element: "", order: "power", capability: "" });
  const set = (change: Partial<Filter>) => setFilter({ ...filter, ...change });
  const list = useMemo(() => {
    const q = foldQuery(filter.query), names = new Intl.Collator(i18n.language);
    const by = (a: WorldMove, b: WorldMove) => names.compare(a.name, b.name);
    return moveLines(world.techniques).filter(({ move: m, all }) => (!filter.kind || m.kind === filter.kind) && (!filter.element || all.some((one) => one.element === filter.element)) && (!filter.capability || m.capability === filter.capability) && (!q || foldQuery(m.name).includes(q)))
      .sort(({ move: a }, { move: b }) => (filter.order === "name" ? 0 : filter.order === "tp" ? b.tp - a.tp : powerOf(b) - powerOf(a)) || by(a, b));
  }, [world, filter, i18n.language]);
  const line = visibleWikiRecord(list, list.find((l) => l.all.some((m) => m.id === at.id))?.id), move = line?.move;
  const learners = move ? line!.all.flatMap((m) => index.learners.get(m.id) ?? []).filter((l) => l.player.position).sort((a, b) => a.level - b.level).filter((l, i, every) => every.findIndex((o) => o.player === l.player) === i) : [];
  // Two versions of a player learn it: their teams tell them apart.
  const namesakes = new Set(learners.map((l) => l.player.name).filter((n, i, all) => all.indexOf(n) !== i));
  const manuals = line ? line.all.flatMap((m) => index.manuals.get(m.id) ?? []) : [];
  const capabilityLabel = (m: WorldMove) => m.capability && t(m.capability === "long" ? "wiki.longShot" : m.capability === "chain" ? "wiki.chainShot" : "wiki.shotBlock");
  const chests = manuals.flatMap((m) => index.chests.get(m.id) ?? []), sellers = manuals.flatMap((manual) => (index.sellers.get(manual.id) ?? []).map((shop) => ({ manual, shop })));
  return (
    <div className="wk-body wk-moves">
      <div className="wk-filters">
        <Find value={filter.query} label={t("wiki.findMove")} onChange={(query) => set({ query })} />
        <div className="chips">{kinds.map((k) => <Chip key={k} on={filter.kind === k} onClick={() => set({ kind: filter.kind === k ? "" : k })}><KindIcon kind={k} />{t(`editor.kinds.${k}`)}</Chip>)}</div>
        <ElementChips value={filter.element} onChange={(element) => set({ element })} />
        {world.techniques.some((m) => m.capability) && <select data-list value={filter.capability ?? ""} aria-label={t("wiki.moveCapability")} onChange={(e) => set({ capability: e.target.value as Filter["capability"] })}>
          <option value="">{t("wiki.allCapabilities")}</option><option value="long">{t("wiki.longShot")}</option><option value="chain">{t("wiki.chainShot")}</option><option value="block">{t("wiki.shotBlock")}</option>
        </select>}
        <span className="wk-count">{list.length}</span>
        <select data-list value={filter.order} aria-label={t("wiki.sort")} onChange={(e) => set({ order: e.target.value as Order })}>{(["power", "tp", "name"] as const).map((o) => <option key={o} value={o}>{t(o === "name" ? "wiki.orders.name" : `editor.${o}`)}</option>)}</select>
      </div>
      <Tiles items={list} on={line} keyOf={(l) => l.id} resetKey={`${filter.query}|${filter.kind}|${filter.element}|${filter.capability}|${filter.order}`}>
        {(l, on) => <MoveTile key={l.id} line={l} on={on} badgeTitle={capabilityLabel(l.move) || undefined} onClick={() => pick({ tab: "moves", id: l.id })} />}
      </Tiles>
      {move && <div className="vp wk-side" key={move.id}>
        <MoveScene move={move} learners={learners.map((l) => l.player.uid)} without={move.kind !== "skill" && <p className="note" role="status">{t("wiki.noTechnique3d")}</p>} />
        <div className="wk-move">
          <div><h2>{move.name}</h2><p>{line!.all.map((m) => <ElementIcon key={m.id} element={m.element} />)}{t(`editor.kinds.${move.kind}`)}{powerOf(move) > 0 && <span>{t("editor.power")}<b>{powerOf(move)}</b></span>}<span>{t("editor.tp")}<b>{move.tp}</b></span>{move.players > 1 && <span>{t("wiki.doneBy", { count: move.players })}</span>}{move.capability && <span>{moveBadge(move, world.game, i18n.language)} · {capabilityLabel(move)}</span>}</p></div><EditLink to={{ tab: "moves", id: line!.all.find((m) => m.id === at.id)?.id ?? move.id }} /></div>
        {move.description && <p className="wk-item-description">{move.description}</p>}
        {!!move.evolution?.length && <Group title={t("wiki.moveEvolution")}>
          <div className="wk-evolution">{move.evolution.map((stage) => <div key={stage.label}><b>{stage.label}</b><span>{t("wiki.useCount", { count: stage.uses })}</span><small>{t("wiki.powerBonus", { points: stage.powerBonus })}</small></div>)}</div>
        </Group>}
        <Group title={t("wiki.learners")} count={learners.length}>{learners.length ? <div className="tiles">{learners.map(({ player, level }) => <FaceTile key={player.uid} player={namesakes.has(player.name) ? { ...player, name: playerLabel(player.name, index.teams.get(player.uid)?.[0]?.name) } : player} titleName={player.name} team={index.teams.get(player.uid)?.[0]?.name} corner={level < 100 ? t("wiki.lv", { level }) : null} onClick={() => go({ tab: "players", id: player.uid })} />)}</div> : <p className="wk-note">{t(manuals.length ? "wiki.manualOnly" : "wiki.noLearner")}</p>}</Group>
        <Group title={t("editor.itemKinds.manual")}>{chests.length + sellers.length > 0 ? <div className="lns">
          {chests.map((c, i) => <Line key={`c${i}`} icon="chest" note={regionOf(c.place)} onClick={() => go({ tab: "map", id: c.place })}>{nameOf(c.place)}</Line>)}
          {sellers.map(({ manual, shop: s }, i) => <Line key={`s${i}`} icon="shop" note={shopRegion(index, s) || manual.price} onClick={() => go({ tab: "items", shop: s.id, id: manual.id })}>{s.name || `#${s.id}`}</Line>)}
        </div> : <p className="wk-note">{t(manuals.length ? "wiki.manualNowhere" : "wiki.noManual")}</p>}</Group>
      </div>}
    </div>
  );
}
