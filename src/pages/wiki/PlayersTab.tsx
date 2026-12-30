// The players: the grid of every face with its filters, and a player's page.
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementChips, ElementIcon, Face, FaceTile, Find, Meter, MoveRow, positions, statIcons, statKeys, useSize } from "../../components/game";
import { Icon, type FilledName } from "../../icons/Icon";
import { Figures } from "../../components/Figures";
import { worldKits } from "../../data/source";
import { errorText } from "../../lib/errors";
import { kitNames, playerKit, readKits } from "../../lib/figure";
import { VirtualList } from "../../components/VirtualList";
import type { WorldPlayer, WorldTeam } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { recruitmentPlan } from "../../lib/recruitNotebook";
import { listedPlayers, moveBadge, placesOf, previewStats, playerLabel, regionsOf, relatedPlayers, type PlayerEdition, type PlayerFilter, type PlayerOrder, type RecruitPlanFilter } from "../../lib/wiki";
import { EditLink, Group, Line, PlaceMap } from "./parts";
import { useKept, useWiki } from "./context";

const TILE = [96, 108], GAP = 8;
const orders: PlayerOrder[] = ["game", "name", "level", "cost", "strength"];
const everyone: PlayerFilter = { query: "", position: "", element: "", region: "", recruit: false, order: "game", edition: "", favoriteOnly: false, plan: "all" };

export function PlayersTab() {
  const { index, at } = useWiki();
  const player = at.id === undefined ? undefined : index.players.get(Number(at.id));
  return player ? <PlayerPage key={player.uid} player={player} /> : <PlayerGrid />;
}

function PlayerGrid() {
  const { t, i18n } = useTranslation();
  const { world, index, go, kept, favorites, marked } = useWiki();
  const [filter, setFilter] = useKept<PlayerFilter>("players", everyone);
  const [ref, [width]] = useSize();
  const set = (change: Partial<PlayerFilter>) => { kept.delete("players.last"); setFilter({ ...filter, ...change }); };
  const regions = useMemo(() => regionsOf(world).map((r) => r.name).filter(Boolean), [world]);
  const list = useMemo(() => listedPlayers(world, index, { ...filter, query: foldQuery(filter.query) }, foldQuery, favorites, marked), [world, index, filter, favorites, marked]);
  const plan = useMemo(() => recruitmentPlan(index, favorites, marked), [index, favorites, marked]);
  const hasEditions = world.game === "ie2" && index.roster.some((p) => p.edition);
  const across = Math.max(1, Math.floor((width - 16 + GAP) / (TILE[0] + GAP)));
  const rows = useMemo(() => Array.from({ length: Math.ceil(list.length / across) }, (_, i) => list.slice(i * across, (i + 1) * across)), [list, across]);
  // Back from a player's page: the grid shows them again.
  const last = kept.get("players.last");
  const reveal = useMemo(() => { const i = list.findIndex((p) => p.uid === last); return i < 0 || !width ? null : { index: Math.floor(i / across) }; }, [list, across, last, width]);
  const filtered = list.length !== index.roster.filter((p) => p.position).length;
  return (
    <div className="wk-body wk-people">
      <div className={`wk-filters${filter.favoriteOnly ? " wk-with-plan" : ""}`}>
        <Find value={filter.query} label={t("wiki.findPlayer")} onChange={(query) => set({ query })} />
        <div className="chips">{positions.map((p) => <Chip key={p} on={filter.position === p} title={t(`editor.positions.${p}`)} onClick={() => set({ position: filter.position === p ? "" : p })}>{t(`wiki.pos.${p}`)}</Chip>)}</div>
        <ElementChips value={filter.element} onChange={(element) => set({ element })} />
        <Chip on={filter.recruit} icon="map" onClick={() => set({ recruit: !filter.recruit, region: "" })}>{t("wiki.recruitable")}</Chip>
        <Chip on={filter.favoriteOnly} icon="star" onClick={() => set({ favoriteOnly: !filter.favoriteOnly, plan: "all" })}>{t("wiki.recruitNotebook")} · {favorites.size}</Chip>
        {regions.length > 1 && <select data-list value={filter.region} aria-label={t("wiki.region")} onChange={(e) => set({ region: e.target.value })}><option value="">{t("wiki.allRegions")}</option>{regions.map((r) => <option key={r}>{r}</option>)}</select>}
        {hasEditions && <select data-list value={filter.edition ?? ""} aria-label={t("wiki.edition")} onChange={(e) => set({ edition: e.target.value as PlayerEdition })}>
          <option value="">{t("wiki.allEditions")}</option><option value="fire">{t("games.fire")}</option><option value="ice">{t("games.ice")}</option><option value="shared">{t("wiki.sharedEditions")}</option>
        </select>}
        <span className="wk-count">{t("editor.members", { count: list.length })}{filtered && <button type="button" className="wk-clear" title={t("wiki.showAll")} aria-label={t("wiki.showAll")} onClick={() => set({ ...everyone, order: filter.order })}>×</button>}</span>
        <select data-list value={filter.order} aria-label={t("wiki.sort")} onChange={(e) => set({ order: e.target.value as PlayerOrder })}>{orders.map((o) => <option key={o} value={o}>{t(`wiki.orders.${o}`)}</option>)}</select>
        {filter.favoriteOnly && <div className="wk-recruit-plan">
          <div className="wk-plan-summary" role="status">
            <b>{t("wiki.recruitProgress", { done: plan.completed, total: plan.total })}</b>
            {plan.total > 0 && <progress max={plan.total} value={plan.completed} aria-label={t("wiki.recruitProgress", { done: plan.completed, total: plan.total })} />}
            {plan.total > 0 && <span>{t("wiki.remainingBudget", { count: plan.remaining, currency: t("editor.recruitCost"), points: plan.knownCost.toLocaleString(i18n.language), unknown: plan.unknownCost })}</span>}
          </div>
          <div className="wk-plan-options">
            <div className="chips" role="group" aria-label={t("wiki.recruitNotebook")}>{(["all", "pending", "done"] as RecruitPlanFilter[]).map((value) => <Chip key={value} on={(filter.plan ?? "all") === value} onClick={() => set({ plan: value })}>{t(`wiki.planFilter.${value}`)}</Chip>)}</div>
            {plan.total > 0 && <div className="wk-plan-positions" role="group" aria-label={t("wiki.pendingPositions")}><span>{t("wiki.pendingPositions")}</span>{positions.map((p) => <span key={p}>{t(`wiki.pos.${p}`)} <b>{plan.positions[p]}</b></span>)}</div>}
          </div>
          <p className="wk-plan-note">{t(plan.total ? "wiki.recruitMarksLocal" : "wiki.planEmpty")}</p>
        </div>}
      </div>
      <div className="wk-grid" ref={ref}>
        <VirtualList items={rows} itemHeight={TILE[1]} gap={GAP} overscan={2} className="wk-rows" innerClassName="wk-grid-rows" reveal={reveal} fallbackHeight={700}
          resetKey={`${filter.query}|${filter.position}|${filter.element}|${filter.region}|${filter.recruit}|${filter.edition}|${filter.favoriteOnly}|${filter.plan}|${filter.order}`} getKey={(r) => r[0].uid} empty={<p className="note">{t("editor.none")}</p>}
          renderItem={(row) => (
            <div className="wk-grid-row" style={{ gridTemplateColumns: `repeat(${across}, minmax(0, 1fr))` }}>
              {row.map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} favoriteLabel={favorites.has(p.uid) ? t("wiki.inNotebook") : undefined} markedLabel={marked.has(p.uid) ? t("wiki.markedRecruit") : undefined} corner={p.edition ? t(`saves.versionShort.${p.edition}`) : filter.order === "level" && p.search ? t("wiki.lv", { level: p.search[0] }) : filter.order === "cost" && p.search?.[1] ? p.search[1].toLocaleString(i18n.language) : t(`wiki.pos.${p.position}`)} on={p.uid === last} onClick={() => go({ tab: "players", id: p.uid })} />)}
            </div>
          )} />
      </div>
    </div>
  );
}

/** The selected player, not the team's captain, in the chosen cartridge kit. */
function PlayerFigure({ player, teams }: { player: WorldPlayer; teams: WorldTeam[] }) {
  const { t } = useTranslation();
  const { world, version } = useWiki();
  // A free recruit can wear a kit as a preview, but is not assigned to that team.
  const options = teams.length ? teams : world.teams.filter((team) => team.players.length > 0);
  const [chosen, setChosen] = useState<number>();
  const team = options.find((option) => option.id === chosen) ?? options[0];
  const [shown, setShown] = useState<{ team: number; kits: ReturnType<typeof readKits>; error?: string }>();
  const [variants, setVariants] = useState(() => new Map<number, number>());
  const teamId = team?.id;
  useEffect(() => {
    if (teamId === undefined) return;
    let alive = true;
    const timer = setTimeout(() => {
      worldKits(teamId, player.uid, player.uid, version).then(readKits).then((kits) => {
        if (alive) setShown({ team: teamId, kits: kits.filter((kit) => kit.figure.length > 0) });
      }).catch((e) => { if (alive) setShown({ team: teamId, kits: [], error: errorText(e, t) }); });
    }, 120);
    return () => { alive = false; clearTimeout(timer); };
  }, [player.uid, teamId, t, version]);
  const result = shown?.team === teamId ? shown : undefined;
  const kit = playerKit(result?.kits ?? [], player.position === "GK", teamId === undefined ? undefined : variants.get(teamId));
  const figures = useMemo(() => kit ? [kit.figure] : [], [kit]);
  if (!team) return null;
  const chooseKit = (value: number) => {
    if (!result?.kits.some((entry) => entry.kit === value)) return;
    setVariants((previous) => new Map(previous).set(team.id, value));
  };
  return <Group title={t("wiki.player3d")}>
    <div className="wk-player-model">
      <label>{t("saveEdit.tabs.team")}<select data-list value={team.id} onChange={(e) => setChosen(Number(e.target.value))}>
        {options.map((option) => <option key={option.id} value={option.id}>{option.name}</option>)}
      </select></label>
      {kit && result && <label>{t("wiki.previewKit")}<select data-list value={kit.kit} onChange={(e) => chooseKit(Number(e.target.value))}>
        {result.kits.map((entry) => <option key={entry.kit} value={entry.kit}>{t(kitNames[entry.kit])}</option>)}
      </select></label>}
      {result ? kit ? <Figures key={`${team.id}:${kit.kit}`} figures={figures} labels={[`${player.name} · ${t(kitNames[kit.kit])}`]} title={t("wiki.player3d")} zoomable /> : <p className="note" role="status">{result.error ?? t("wiki.noPlayer3d")}</p> : <p className="note" role="status">{t("editor.loading")}</p>}
    </div>
  </Group>;
}

function PlayerPage({ player }: { player: WorldPlayer }) {
  const { t, i18n } = useTranslation();
  const { world, index, go, kept, nameOf, regionOf, favorites, toggleFavorite, marked, toggleMarked } = useWiki();
  useEffect(() => { kept.set("players.last", player.uid); }, [kept, player.uid]);
  const places = placesOf(player), shown = places.find((id) => index.places.get(id)?.map);
  const same = places.length ? (index.waiting.get(shown ?? places[0]) ?? []).filter((p) => p.uid !== player.uid && p.position) : [];
  const [allNearby, setAllNearby] = useState(false);
  const [level, setLevel] = useKept("players.previewLevel", 99);
  const preview = previewStats(world, player, level);
  const [compareUid, setCompareUid] = useState<number>();
  const comparisons = preview ? index.roster.filter((p) => p.uid !== player.uid && favorites.has(p.uid) && previewStats(world, p, level)) : [];
  const comparison = comparisons.find((p) => p.uid === compareUid);
  const compared = comparison ? previewStats(world, comparison, level) : undefined;
  const teams = index.teams.get(player.uid) ?? [];
  const related = relatedPlayers(index, player);
  const conditions = player.relationConditions ?? [];
  // Relation recruits have their own method, even when their price is now known.
  const hint = places.length === 0 ? "wiki.playerNowhere" : player.recruitment === "relations" || (world.game === "ie3" && player.search?.[1] === 0) ? "wiki.playerRelations" : player.spots.length > 1 ? "wiki.playerOneOf" : "wiki.playerHere";
  const stat = (icon: FilledName, name: string, i: number, max: number) => {
    const pair = player.stats[i];
    if (!pair) return null;
    const value = preview ? preview[i] : pair[1];
    const other = compared?.[i];
    const delta = value !== undefined && other !== undefined ? value - other : undefined;
    return <div className={compared ? "st st-compare" : "st"} key={name}><Icon name={icon} /><span>{name}</span><small>{pair[0]}</small>{value !== undefined ? <Meter from={pair[0]} to={value} max={max} /> : <span title={t("wiki.previewUnknown")}>–</span>}<b>{value ?? "–"}</b>{compared && <small className="wk-stat-delta" title={comparison?.name}>{delta === undefined ? "–" : `${delta > 0 ? "+" : ""}${delta}`}</small>}</div>;
  };
  return (
    <div className="wk-body wk-card">
      <div className={`wk-hero el-${player.element || "none"}`}>
        <Face uid={player.uid} element={player.element} />
        <div className="wk-who"><h2>{player.name}</h2>
          <p><ElementIcon element={player.element} />{player.position && t(`editor.positions.${player.position}`)}{player.edition && <small>{t(`games.${player.edition}`)}</small>}{player.nickname && player.nickname !== "???" && player.nickname !== player.name && <small>« {player.nickname} »</small>}</p></div>
        {player.position && <Chip icon="star" title={t(favorites.has(player.uid) ? "wiki.removeNotebook" : "wiki.addNotebook")} on={favorites.has(player.uid)} onClick={() => toggleFavorite(player.uid)} />}
        <EditLink to={{ tab: "players", uid: player.uid }} />
      </div>
      <div className="vp wk-side">
        {player.profile && <Group title={t("wiki.playerProfile")}><p className="wk-item-description">{player.profile}</p></Group>}
        {player.stats.length > 0 && <Group title={t("wiki.stats")} side={<><i className="lv1" />{t("editor.level1")}<i className="lv99" />{preview ? t("wiki.lv", { level }) : t("editor.level99")}</>}>
          {preview && <><label className="wk-level-preview"><span>{t("wiki.previewLevel")}</span><input type="range" min={1} max={99} step={1} value={level} aria-label={t("wiki.previewLevel")} aria-valuetext={t("wiki.lv", { level })} onChange={(e) => setLevel(Number(e.target.value))} /><b>{level}</b></label><p className="wk-note wk-preview-note">{t("wiki.baseStatsOnly")}</p></>}
          {!!comparisons.length && <label className="wk-level-compare"><span>{t("wiki.compareFavorite")}</span><select data-list value={comparison?.uid ?? ""} onChange={(e) => setCompareUid(e.target.value ? Number(e.target.value) : undefined)}><option value="">{t("wiki.noComparison")}</option>{comparisons.map((p) => <option key={p.uid} value={p.uid}>{playerLabel(p.name, index.teams.get(p.uid)?.[0]?.name)}</option>)}</select></label>}
          {comparison && <p className="wk-note wk-preview-note">{t("wiki.compareDelta", { name: comparison.name })}</p>}
          <div className="sts">{stat("heart", t("editor.fp"), 0, 255)}{stat("technique", t("editor.tp"), 1, 255)}{statKeys.map((k, i) => stat(statIcons[i], t(`editor.stats.${k}`), i + 2, 110))}</div></Group>}
        {player.techniques.length > 0 && <Group title={t("editor.moves")}>
          <div className="lns">{player.techniques.map(([id, level], i) => { const m = index.moves.get(id); return m && <MoveRow key={i} move={m} onClick={() => go({ tab: "moves", id })}>{m.capability && <small className="wk-move-badge" title={t(m.capability === "long" ? "wiki.longShot" : m.capability === "chain" ? "wiki.chainShot" : "wiki.shotBlock")}>{moveBadge(m, world.game, i18n.language)}</small>}<small>{level < 100 ? t("wiki.learnt", { level }) : t("wiki.notByLevel")}</small></MoveRow>; })}</div></Group>}
        {teams.length > 0 && <Group title={t("editor.teams")} count={teams.length}><div className="lns">{teams.map((team) => <Line key={team.id} icon="pitch" note={[team.formation, team.edition && t(`games.${team.edition}`)].filter(Boolean).join(" · ")} onClick={() => go({ tab: "teams", id: team.id })}>{team.name}</Line>)}</div></Group>}
      </div>
      <div className="vp wk-side">
        {player.position && <PlayerFigure player={player} teams={teams} />}
        <Group title={t("wiki.where")}>
          <div className={shown ? "wk-where" : undefined}>
            {shown && <PlaceMap id={shown} name={nameOf(shown)} pins={player.spots.filter((s) => s.place === shown).map((s, i) => ({ key: `${i}`, kind: "player", at: s.at, title: playerLabel(player.name, teams[0]?.name), uid: player.uid, element: player.element, on: true, act: () => go({ tab: "map", id: shown, who: player.uid }) }))} />}
            <div>
              {places.length > 0 && <div className="lns">{places.map((id) => <Line key={id} icon="map" note={regionOf(id)} onClick={() => go({ tab: "map", id, who: player.uid })}>{nameOf(id)}</Line>)}</div>}
              <p className="wk-note">{t(hint)}</p>
              {player.search && <div className="wk-figures"><div><b>{player.search[0]}</b>{t("editor.recruitLevel")}</div>{player.search[1] > 0 && <div><b>{player.search[1]}</b>{t("editor.recruitCost")}</div>}</div>}
              {player.spots.length > 0 && (favorites.has(player.uid) || marked.has(player.uid)) && <label className="wk-mark-recruit" title={t("wiki.recruitMarksLocal")}><input type="checkbox" checked={marked.has(player.uid)} onChange={() => toggleMarked(player.uid)} /><span>{t("wiki.markRecruit")}</span></label>}
            </div>
          </div>
        </Group>
        {(related.length > 0 || conditions.length > 0) && <Group title={t("wiki.relationLinks")}>
          {related.length > 0 && <div className="tiles">{related.map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} onClick={() => go({ tab: "players", id: p.uid })} />)}</div>}
          {conditions.length > 0 && <div className="lns" aria-label={t("wiki.relationConditions")}>{conditions.map((condition) => <p key={condition} className="wk-note">{condition}</p>)}</div>}
        </Group>}
        {same.length > 0 && <Group title={t("wiki.samePlace")} count={same.length} side={same.length > 24 && !allNearby && <Chip onClick={() => setAllNearby(true)}>{t("wiki.showAll")}</Chip>}><div className="tiles">{(allNearby ? same : same.slice(0, 24)).map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} onClick={() => go({ tab: "players", id: p.uid })} />)}</div></Group>}
        {!same.length && teams[0] && <Group title={teams[0].name} count={teams[0].players.length}><div className="tiles">{teams[0].players.filter((p) => p.uid !== player.uid).map((p) => <FaceTile key={p.uid} player={p} team={teams[0].name} titleName={index.players.get(p.uid)?.name} corner={p.position && t(`wiki.pos.${p.position}`)} onClick={() => go({ tab: "players", id: p.uid })} />)}</div></Group>}
      </div>
    </div>
  );
}
