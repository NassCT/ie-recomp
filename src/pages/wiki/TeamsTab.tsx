// The teams: who plays where, the bench, and the matches against them.
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Figures } from "../../components/Figures";
import { Chip, ElementIcon, Face, FaceTile, Find, PitchLines, statIcons, statKeys, useSize } from "../../components/game";
import { Icon } from "../../icons/Icon";
import { worldKits } from "../../data/source";
import type { WorldTeam } from "../../data/types";
import { errorText } from "../../lib/errors";
import { kitNames, readKits } from "../../lib/figure";
import { foldQuery } from "../../lib/virtualList";
import { visibleWikiRecord } from "../../lib/wikiNav";
import { average, playerLabel, separate } from "../../lib/wiki";
import { EditLink, Tile, Tiles } from "./parts";
import { useKept, useWiki } from "./context";

const CARD: [number, number] = [132, 46], SMALL: [number, number] = [112, 38];
const shownStats = [0, 2, 3, 4]; // kick, control, guard, speed

function LineUp({ team }: { team: WorldTeam }) {
  const { t } = useTranslation();
  const { index, go } = useWiki();
  const [ref, size] = useSize();
  const eleven = useMemo(() => team.players.filter((p) => p.at), [team]);
  const card = size[0] < 860 || size[1] < 330 ? SMALL : CARD;
  // The pitch lies on its side: the own goal on the left, the attack towards the right.
  const centres = useMemo(() => (size[0] ? separate(eleven.map((p) => [size[0] * (0.07 + ((4096 - p.at![1]) / 2150) * 0.86), size[1] * (0.06 + (p.at![0] / 4096) * 0.88)]), [card[0] + 4, card[1] + 4], size, "y") : []), [eleven, size, card]);
  return (
    <div className="pitch" ref={ref}><PitchLines />
      {eleven.map((p, i) => centres[i] && (
        <button key={i} type="button" className="pcard" title={playerLabel(index.players.get(p.uid)?.name || p.name, team.name)} style={{ left: centres[i][0], top: centres[i][1], width: card[0], height: card[1] }} disabled={!index.players.has(p.uid)} onClick={() => go({ tab: "players", id: p.uid })}>
          <Face uid={p.uid} element={p.element} />{team.captain === p.uid && <u title={t("editor.captain")}>C</u>}
          <span><b>{p.name}</b><small><ElementIcon element={p.element} />{p.position && t(`wiki.pos.${p.position}`)}<i>{p.shirt || ""}</i></small></span>
        </button>
      ))}
    </div>
  );
}

const none: ReturnType<typeof readKits> = [];

/** The kits of a team in 3D, on two of its players. */
function Kits({ team }: { team: WorldTeam }) {
  const { t } = useTranslation();
  const { version } = useWiki();
  const [shown, setShown] = useState<{ of: WorldTeam; kits: ReturnType<typeof readKits>; error?: string } | null>(null);
  useEffect(() => {
    let alive = true;
    const keeper = team.players.find((p) => p.position === "GK") ?? team.players[0], field = team.players.filter((p) => p.position !== "GK");
    if (!keeper) return;
    const player = field.find((p) => p.uid === team.captain) ?? field[Math.min(9, field.length - 1)] ?? keeper;
    // Going through the list fast reads only the team one stops at.
    const wait = setTimeout(() => {
      worldKits(team.id, player.uid, keeper.uid, version).then(readKits).then((kits) => { if (alive) setShown({ of: team, kits: kits.filter((kit) => kit.figure.meshes.length > 0) }); }, (e) => { if (alive) setShown({ of: team, kits: [], error: errorText(e, t) }); });
    }, 120);
    return () => { alive = false; clearTimeout(wait); };
  }, [team, t, version]);
  const kits = shown?.of === team ? shown.kits : none, figures = useMemo(() => kits.map((k) => k.figure), [kits]);
  return (
    <div className="vp wk-kits">
      {!team.players.length && <p className="note" role="status">{t("wiki.noKit")}</p>}
      {team.players.length > 0 && shown?.of !== team && <p className="note" role="status">{t("editor.loading")}</p>}
      {shown?.of === team && (figures.length ? <Figures key={team.id} figures={figures} labels={kits.map((k) => t(kitNames[k.kit]))} title={t("wiki.kitsOf", { team: team.name })} /> : <p className="note">{shown.error ?? t("wiki.noKit")}</p>)}
    </div>
  );
}

export function TeamsTab() {
  const { t } = useTranslation();
  const { world, at, pick } = useWiki();
  const [query, setQuery] = useKept("teams.query", "");
  const [kits, setKits] = useKept("teams.kits", false);
  const q = foldQuery(query);
  const list = useMemo(() => (q ? world.teams.filter((x) => foldQuery(x.name).includes(q)) : world.teams), [world, q]);
  const team = visibleWikiRecord(list, at.id);
  const levelOf = (x: WorldTeam) => Math.min(...x.matches.flatMap(([, level]) => (level > 0 ? [level] : [])));
  return (
    <div className="wk-body wk-clubs">
      <div className="wk-filters"><Find value={query} label={t("wiki.findTeam")} onChange={setQuery} /><span className="wk-count">{list.length}</span></div>
      <Tiles items={list} on={team} keyOf={(x) => x.id} resetKey={query}>
        {(x, on) => <Tile key={x.id} on={on} title={x.name} picture={<Face uid={x.captain || x.players[0]?.uid} />} name={x.name} worth={Number.isFinite(levelOf(x)) && <small title={`${t("wiki.against")} ${t("wiki.learnt", { level: levelOf(x) })}`}>{t("wiki.lv", { level: levelOf(x) })}</small>} onClick={() => pick({ tab: "teams", id: x.id })}>{[x.formation, x.edition && t(`games.${x.edition}`)].filter(Boolean).join(" · ")}</Tile>}
      </Tiles>
      {team && <TeamDetail team={team} kits={kits} setKits={setKits} />}
    </div>
  );
}

function TeamDetail({ team, kits, setKits }: { team: WorldTeam; kits: boolean; setKits: (kits: boolean) => void }) {
  const { t } = useTranslation();
  const { index, go } = useWiki();
  const bench = team.players.filter((p) => !p.at);
  // Level 0: a match whose level the story decides.
  const levels = [...new Set(team.matches.map(([, level]) => level))].filter((l) => l > 0).sort((a, b) => a - b);
  return (
    <div className="wk-club">
      {kits ? <Kits team={team} /> : <LineUp key={team.id} team={team} />}
      <div className="vp wk-bar"><h2>{team.name}</h2>{team.edition && <span>{t(`games.${team.edition}`)}</span>}<strong>{team.formation}</strong>
        <div className="wk-avg" title={t("wiki.average")}>{shownStats.map((i) => <span key={i} title={t(`editor.stats.${statKeys[i]}`)}><Icon name={statIcons[i]} /><b>{average(index, team, i + 2)}</b></span>)}</div><Chip icon="player" on={kits} onClick={() => setKits(!kits)}>{t("wiki.kits")}</Chip><EditLink to={{ tab: "teams", id: team.id }} /></div>
      {(bench.length > 0 || levels.length > 0) && <div className="vp wk-bench">
        {bench.length > 0 && <section><h3>{t("wiki.bench")}<em>{bench.length}</em></h3><div className="wk-strip">{bench.map((p, i) => <FaceTile key={i} player={p} team={team.name} titleName={index.players.get(p.uid)?.name} corner={p.shirt || null} onClick={index.players.has(p.uid) ? () => go({ tab: "players", id: p.uid }) : undefined} />)}</div></section>}
        {levels.length > 0 && <section><h3>{t("wiki.against")}</h3><div className="wk-matches">{levels.map((level) => <span key={level}>{t("wiki.learnt", { level })}</span>)}</div></section>}
      </div>}
    </div>
  );
}
