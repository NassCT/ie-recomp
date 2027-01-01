// The players: every one of them with the filters, and the one chosen in 3D with what is known of them.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementChips, ElementIcon, Face, FaceTile, Find, Meter, MoveRow, positions, statIcons, statKeys } from "../../components/game";
import { Select } from "../../components/ui";
import { Icon, type FilledName } from "../../icons/Icon";
import { Figures } from "../../components/Figures";
import { worldKits } from "../../data/source";
import { gameInFull } from "../../lib/cartridges";
import { findElsewhere, type Found } from "../../lib/elsewhere";
import { errorText } from "../../lib/errors";
import { kitNames, motionNames, playerKit, readKits } from "../../lib/figure";
import { visibleWikiRecord } from "../../lib/wikiNav";
import type { WorldPlayer, WorldTeam } from "../../data/types";
import { foldQuery } from "../../lib/virtualList";
import { recruitmentPlan } from "../../lib/recruitNotebook";
import { listedPlayers, moveBadge, placesOf, previewStats, playerLabel, regionsOf, relatedPlayers, type PlayerEdition, type PlayerFilter, type PlayerOrder, type RecruitPlanFilter } from "../../lib/wiki";
import { EditLink, Group, Line, MAP_SIZE, PlaceMap, Tile, Tiles } from "./parts";
import { PlayerComparison } from "./PlayerComparison";
import { useKept, useWiki } from "./context";

const orders: PlayerOrder[] = ["game", "name", "level", "cost", "strength"];
const everyone: PlayerFilter = { query: "", position: "", element: "", region: "", recruit: false, order: "game", edition: "", favoriteOnly: false, plan: "all" };

export function PlayersTab() {
  const { t, i18n } = useTranslation();
  const { world, index, at, pick, favorites, marked } = useWiki();
  const [filter, setFilter] = useKept<PlayerFilter>("players", everyone);
  const set = (change: Partial<PlayerFilter>) => setFilter({ ...filter, ...change });
  const regions = useMemo(() => regionsOf(world).map((r) => r.name).filter(Boolean), [world]);
  const list = useMemo(() => listedPlayers(world, index, { ...filter, query: foldQuery(filter.query) }, foldQuery, favorites, marked), [world, index, filter, favorites, marked]);
  const plan = useMemo(() => recruitmentPlan(index, favorites, marked), [index, favorites, marked]);
  const hasEditions = world.game === "ie2" && index.roster.some((p) => p.edition);
  // Two players compared: the one shown stays, the list picks the other.
  const [versus, setVersus] = useKept<{ owner: number; chosen?: number } | null>("players.compare", null);
  // A link may lead to someone who is in no list (no position); a second record of a player leads to the first. In the
  // notebook, a mark put or taken off does not change who is shown.
  const linked = at.id === undefined ? undefined : index.players.get(Number(at.id));
  const comparing = !!versus && versus.owner === linked?.uid;
  const player = linked && (comparing || !linked.position || filter.favoriteOnly) ? linked : visibleWikiRecord(list, linked?.uid);
  const rival = comparing && versus.chosen !== undefined ? index.players.get(versus.chosen) : undefined;
  const choose = (uid: number) => { if (!comparing) pick({ tab: "players", id: uid }); else if (uid !== versus.owner) setVersus({ owner: versus.owner, chosen: uid }); };
  // What the list is sorted by.
  const worth = (p: WorldPlayer): ReactNode => (filter.order === "cost" ? p.search && p.search[1] > 0 && <><strong>{p.search[1].toLocaleString(i18n.language)}</strong><small>{t("editor.recruitCost")}</small></> : p.search && <small>{t("wiki.lv", { level: p.search[0] })}</small>);
  const filtered = list.length !== index.roster.filter((p) => p.position).length;
  // Nobody of that name in this game, whatever the other filters leave out.
  const unknown = useMemo(() => !list.length && !listedPlayers(world, index, { ...everyone, query: foldQuery(filter.query) }, foldQuery, favorites, marked).length, [list, world, index, filter.query, favorites, marked]);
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
      <Tiles items={list} on={player} narrowest={210} empty={unknown ? <Elsewhere query={foldQuery(filter.query)} /> : undefined} keyOf={(p) => p.uid} resetKey={`${filter.query}|${filter.position}|${filter.element}|${filter.region}|${filter.recruit}|${filter.edition}|${filter.favoriteOnly}|${filter.plan}|${filter.order}`}>
        {(p, on) => {
          const team = index.teams.get(p.uid)?.[0]?.name, note = marked.has(p.uid) ? t("wiki.markedRecruit") : favorites.has(p.uid) ? t("wiki.inNotebook") : "";
          return <Tile key={p.uid} on={on || p === rival} title={playerLabel(p.name, team)} picture={<Face uid={p.uid} element={p.element} />} name={p.name} worth={worth(p)} onClick={() => choose(p.uid)}><ElementIcon element={p.element} />{t(`wiki.pos.${p.position}`)}{p.edition && <em title={t(`games.${p.edition}`)}>{t(`saves.versionShort.${p.edition}`)}</em>}{note && <span title={note} className={marked.has(p.uid) ? "marked" : undefined}><Icon name={marked.has(p.uid) ? "check" : "star"} /><span className="sr-only">{note}</span></span>}{team && <i>{team}</i>}</Tile>;
        }}
      </Tiles>
      {player && <PlayerPage key={player.uid} player={player} comparing={comparing} rival={rival} compare={(on) => { pick({ tab: "players", id: player.uid }); setVersus(on ? { owner: player.uid } : null); }} />}
    </div>
  );
}

/** Nobody of that name here: the other games where there is someone. */
function Elsewhere({ query }: { query: string }) {
  const { t, i18n } = useTranslation();
  const { others, visit } = useWiki();
  const asks = query.trim().length >= 3 && others.length > 0 && !!visit;
  const [found, setFound] = useState<{ query: string; players: Found[] }>();
  useEffect(() => {
    if (!asks) return;
    let alive = true;
    const wait = setTimeout(() => void findElsewhere(others, i18n.language, query, foldQuery).then((players) => { if (alive) setFound({ query, players }); }), 400);
    return () => { alive = false; clearTimeout(wait); };
  }, [asks, others, i18n.language, query]);
  const gameOf = (id: string) => { const g = others.find((o) => o.id === id); return g ? gameInFull(t, g) : id; };
  const players = found?.query === query ? found.players : undefined;
  if (!asks || players?.length === 0) return <p className="note">{t("editor.none")}</p>;
  if (!players) return <p className="note" role="status">{t("wiki.elsewhereLoading")}</p>;
  return <><p className="note">{t("wiki.elsewhere")}</p><div className="lns">{players.map((p) => <Line key={`${p.game}:${p.uid}`} icon="player" note={gameOf(p.game)} onClick={() => visit!(p.game, { tab: "players", id: p.uid })}>{p.name}</Line>)}</div></>;
}

/** The height of the piece of map shown around a player, for a width of 1: as wide as the figure above. */
const NEAR = 0.56;
/** The number of Mark Evans in the three games. */
const HERO = 1;

/** The selected player, not the team's captain, in the chosen cartridge kit; the face where there is no kit to wear. */
export function PlayerFigure({ player, teams }: { player: WorldPlayer; teams: WorldTeam[] }) {
  const { t } = useTranslation();
  const { world, index, version } = useWiki();
  // Without a team in this game: the kit of the hero's, as for anyone one recruits, and said to be a preview.
  const options = teams.length ? teams : [index.teams.get(HERO)?.[0] ?? world.teams.find((team) => team.players.length > 0)].filter((team) => !!team);
  const [chosen, setChosen] = useState<number>();
  const team = options.find((option) => option.id === chosen) ?? options[0];
  const [shown, setShown] = useState<{ team: number; kits: ReturnType<typeof readKits>; error?: string }>();
  const [variants, setVariants] = useState(() => new Map<number, number>());
  const [motion, setMotion] = useState<number>();
  const teamId = team?.id;
  useEffect(() => {
    if (teamId === undefined) return;
    let alive = true;
    const timer = setTimeout(() => {
      worldKits(teamId, player.uid, player.uid, version).then(readKits).then((kits) => {
        if (alive) setShown({ team: teamId, kits: kits.filter((kit) => kit.figure.meshes.length > 0) });
      }).catch((e) => { if (alive) setShown({ team: teamId, kits: [], error: errorText(e, t) }); });
    }, 120);
    return () => { alive = false; clearTimeout(timer); };
  }, [player.uid, teamId, t, version]);
  const result = shown?.team === teamId ? shown : undefined;
  const kit = playerKit(result?.kits ?? [], player.position === "GK", teamId === undefined ? undefined : variants.get(teamId));
  const figures = useMemo(() => kit ? [kit.figure] : [], [kit]);
  if (!team) return <div className={`wk-stage el-${player.element || "none"}`}><Face uid={player.uid} /></div>;
  const chooseKit = (value: number) => {
    if (!result?.kits.some((entry) => entry.kit === value)) return;
    setVariants((previous) => new Map(previous).set(team.id, value));
  };
  return (
    <div className="wk-player-model">
      <div className={`wk-stage el-${player.element || "none"}`}>{result ? kit ? <Figures key={`${team.id}:${kit.kit}`} figures={figures} labels={[]} title={t("wiki.player3d")} motion={motion} zoomable /> : <><Face uid={player.uid} /><p className="note" role="status">{result.error ?? t("wiki.noPlayer3d")}</p></> : <p className="note" role="status">{t("editor.loading")}</p>}</div>
      <div className="wk-wear">
        {!teams.length && <p className="wk-note">{t("wiki.noTeamPreview", { team: team.name })}</p>}
        {teams.length > 0 && <label><Icon name="pitch" /><Select data-list aria-label={t("saveEdit.tabs.team")} value={team.id} onChange={(e) => setChosen(Number(e.target.value))}>
          {options.map((option) => <option key={option.id} value={option.id}>{option.name}</option>)}
        </Select></label>}
        {kit && result && <label><Icon name="player" /><Select data-list aria-label={t("wiki.previewKit")} value={kit.kit} onChange={(e) => chooseKit(Number(e.target.value))}>
          {result.kits.map((entry) => <option key={entry.kit} value={entry.kit}>{t(kitNames[entry.kit])}</option>)}
        </Select></label>}
        {kit && <label><Icon name="speed" /><Select data-list aria-label={t("wiki.motion")} value={kit.figure.motions.find((m) => m.kind === motion)?.kind ?? 0} onChange={(e) => setMotion(Number(e.target.value))}>
          {kit.figure.motions.map((m) => <option key={m.kind} value={m.kind}>{t(motionNames[m.kind])}</option>)}
        </Select></label>}
      </div>
    </div>
  );
}

function PlayerPage({ player, comparing, rival, compare }: { player: WorldPlayer; comparing: boolean; rival?: WorldPlayer; compare: (on: boolean) => void }) {
  const { t, i18n } = useTranslation();
  const { world, index, go, pick, nameOf, regionOf, favorites, toggleFavorite, marked, toggleMarked } = useWiki();
  const places = placesOf(player), shown = places.find((id) => index.places.get(id)?.map);
  const same = places.length ? (index.waiting.get(shown ?? places[0]) ?? []).filter((p) => p.uid !== player.uid && p.position) : [];
  const [allNearby, setAllNearby] = useState(false);
  const [level, setLevel] = useKept("players.previewLevel", 99);
  const preview = previewStats(world, player, level);
  const teams = index.teams.get(player.uid) ?? [];
  const related = relatedPlayers(index, player);
  const conditions = player.relationConditions ?? [];
  // Relation recruits have their own method, even when their price is now known.
  const hint = places.length === 0 ? "wiki.playerNowhere" : player.recruitment === "relations" || (world.game === "ie3" && player.search?.[1] === 0) ? "wiki.playerRelations" : player.spots.length > 1 ? "wiki.playerOneOf" : "wiki.playerHere";
  const stat = (icon: FilledName, name: string, i: number, max: number) => {
    const pair = player.stats[i];
    if (!pair) return null;
    const value = preview ? preview[i] : pair[1];
    return <div className="st" key={name}><Icon name={icon} /><span>{name}</span><small>{pair[0]}</small>{value !== undefined ? <Meter from={pair[0]} to={value} max={max} /> : <span title={t("wiki.previewUnknown")}>–</span>}<b>{value ?? "–"}</b></div>;
  };
  const toggle = player.position && <div className="chips" key="compare"><Chip icon="player" on={comparing} onClick={() => compare(!comparing)}>{t("wiki.comparePlayers")}</Chip></div>;
  if (comparing) return <div className="vp wk-side">{toggle}<PlayerComparison player={player} other={rival} level={level} setLevel={setLevel} /></div>;
  return (
    <div className="vp wk-side">
        <PlayerFigure player={player} teams={teams} />
        <div className="wk-move">
          <div><h2>{player.name}</h2><p><ElementIcon element={player.element} />{player.position && t(`editor.positions.${player.position}`)}{player.edition && <span>{t(`games.${player.edition}`)}</span>}{player.search && <span>{t("editor.recruitLevel")}<b>{player.search[0]}</b></span>}{player.search && player.search[1] > 0 && <span>{t("editor.recruitCost")}<b>{player.search[1].toLocaleString(i18n.language)}</b></span>}</p></div>
          <Chip icon="star" title={t(favorites.has(player.uid) ? "wiki.removeNotebook" : "wiki.addNotebook")} on={favorites.has(player.uid)} onClick={() => { pick({ tab: "players", id: player.uid }); toggleFavorite(player.uid); }} />
          <EditLink to={{ tab: "players", uid: player.uid }} />
        </div>
        {player.profile && <p className="wk-item-description">{player.profile}</p>}
        {toggle}
        {player.stats.length > 0 && <Group title={t("wiki.stats")} side={<><i className="lv1" />{t("editor.level1")}<i className="lv99" />{preview ? t("wiki.lv", { level }) : t("editor.level99")}</>}>
          {preview && <><label className="wk-level-preview"><span>{t("wiki.previewLevel")}</span><input type="range" min={1} max={99} step={1} value={level} aria-label={t("wiki.previewLevel")} aria-valuetext={t("wiki.lv", { level })} onChange={(e) => setLevel(Number(e.target.value))} /><b>{level}</b></label><p className="wk-note wk-preview-note">{t("wiki.baseStatsOnly")}</p></>}
          <div className="sts">{stat("heart", t("editor.fp"), 0, 255)}{stat("technique", t("editor.tp"), 1, 255)}{statKeys.map((k, i) => stat(statIcons[i], t(`editor.stats.${k}`), i + 2, 110))}</div></Group>}
        {player.techniques.length > 0 && <Group title={t("editor.moves")}>
          <div className="lns">{player.techniques.map(([id, level], i) => { const m = index.moves.get(id); return m && <MoveRow key={i} move={m} onClick={() => go({ tab: "moves", id })}>{m.capability && <small className="wk-move-badge" title={t(`wiki.letter.${m.capability}`)}>{moveBadge(m, world.game, i18n.language)}</small>}<small>{level < 100 ? t("wiki.learnt", { level }) : t("wiki.notByLevel")}</small></MoveRow>; })}</div></Group>}
        {teams.length > 0 && <Group title={t("editor.teams")} count={teams.length}><div className="lns">{teams.map((team) => <Line key={team.id} icon="pitch" note={[team.formation, team.edition && t(`games.${team.edition}`)].filter(Boolean).join(" · ")} onClick={() => go({ tab: "teams", id: team.id })}>{team.name}</Line>)}</div></Group>}
        <Group title={t("wiki.where")}>
          <div className="wk-where">
            {shown && <div className="wk-near"><div style={{ marginTop: `${-100 * Math.min(Math.max((player.spots.find((s) => s.place === shown && s.at)?.at?.[1] ?? MAP_SIZE / 2) / MAP_SIZE - NEAR / 2, 0), 1 - NEAR)}%` }}>
              <PlaceMap id={shown} name={nameOf(shown)} pins={player.spots.filter((s) => s.place === shown).map((s, i) => ({ key: `${i}`, kind: "player", at: s.at, title: playerLabel(player.name, teams[0]?.name), uid: player.uid, element: player.element, on: true, act: () => go({ tab: "map", id: shown, who: player.uid }) }))} />
            </div></div>}
            {places.length > 0 && <div className="lns">{places.map((id) => <Line key={id} icon="map" note={regionOf(id)} onClick={() => go({ tab: "map", id, who: player.uid })}>{nameOf(id)}</Line>)}</div>}
            <p className="wk-note">{t(hint)}</p>
            {player.spots.length > 0 && (favorites.has(player.uid) || marked.has(player.uid)) && <label className="wk-mark-recruit" title={t("wiki.recruitMarksLocal")}><input type="checkbox" checked={marked.has(player.uid)} onChange={() => { pick({ tab: "players", id: player.uid }); toggleMarked(player.uid); }} /><span>{t("wiki.markRecruit")}</span></label>}
          </div>
        </Group>
        {(related.length > 0 || conditions.length > 0) && <Group title={t("wiki.relationLinks")}>
          {related.length > 0 && <div className="tiles">{related.map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} onClick={() => go({ tab: "players", id: p.uid })} />)}</div>}
          {conditions.length > 0 && <div className="lns" aria-label={t("wiki.relationConditions")}>{conditions.map((condition) => <p key={condition} className="wk-note">{condition}</p>)}</div>}
        </Group>}
        {same.length > 0 && <Group title={t("wiki.samePlace")} count={same.length} side={same.length > 24 && !allNearby && <Chip onClick={() => setAllNearby(true)}>{t("wiki.showAll")}</Chip>}><div className="tiles">{(allNearby ? same : same.slice(0, 24)).map((p) => <FaceTile key={p.uid} player={p} team={index.teams.get(p.uid)?.[0]?.name} onClick={() => go({ tab: "players", id: p.uid })} />)}</div></Group>}
        {!same.length && teams[0] && <Group title={teams[0].name} count={teams[0].players.length}><div className="tiles">{teams[0].players.filter((p) => p.uid !== player.uid).map((p) => <FaceTile key={p.uid} player={p} team={teams[0].name} titleName={index.players.get(p.uid)?.name} corner={p.position && t(`wiki.pos.${p.position}`)} onClick={() => go({ tab: "players", id: p.uid })} />)}</div></Group>}
    </div>
  );
}
