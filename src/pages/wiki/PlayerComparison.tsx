// Two players of this cartridge side by side: the one shown, and another picked in the list.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, Face, Meter, MoveRow, statIcons, statKeys } from "../../components/game";
import type { WorldPlayer } from "../../data/types";
import { Icon, type FilledName } from "../../icons/Icon";
import { canCompareIntermediate, comparePlayerStats, comparePlayerTechniques } from "../../lib/wikiCompare";
import { moveBadge } from "../../lib/wiki";
import { Group } from "./parts";
import { useWiki } from "./context";

export function PlayerComparison({ player, other, level, setLevel }: { player: WorldPlayer; other?: WorldPlayer; level: number; setLevel: (n: number) => void }) {
  const { t, i18n } = useTranslation();
  const { world, index, go } = useWiki();
  const pair = useMemo(() => other && { curves: canCompareIntermediate(world, player, other), moves: comparePlayerTechniques(player, other) }, [world, player, other]);
  const at = pair?.curves || level === 1 ? level : 99;
  const stats = other && comparePlayerStats(world, player, other, at);
  const person = (p: WorldPlayer) => <div className="wk-versus-who">
    <div className={`wk-stage el-${p.element || "none"}`}><Face uid={p.uid} /></div>
    <h2>{p.name}</h2>
    <p><ElementIcon element={p.element} />{[p.position && t(`wiki.pos.${p.position}`), index.teams.get(p.uid)?.[0]?.name, p.edition && t(`games.${p.edition}`)].filter(Boolean).join(" · ")}</p>
  </div>;
  const levels = (list: number[]) => list.map((n) => n < 100 ? t("wiki.learnt", { level: n }) : t("wiki.notByLevel")).join(", ");
  const moves = (title: string, rows: NonNullable<typeof pair>["moves"]["common"]) => rows.length > 0 && <Group title={title} count={rows.length}><div className="lns">{rows.map((row) => {
    const move = index.moves.get(row.id);
    return move && <MoveRow key={row.id} move={move} onClick={() => go({ tab: "moves", id: row.id })}>{move.capability && <small className="wk-move-badge" title={t(`wiki.letter.${move.capability}`)}>{moveBadge(move, world.game, i18n.language)}</small>}<small>{[row.left, row.right].filter((l) => l.length).map(levels).join(" / ")}</small></MoveRow>;
  })}</div></Group>;
  const names: [FilledName, string][] = [["heart", t("editor.fp")], ["technique", t("editor.tp")], ...statKeys.map((key, i): [FilledName, string] => [statIcons[i], t(`editor.stats.${key}`)])];
  return <>
    <div className="wk-versus">{person(player)}{other ? person(other) : <div className="wk-versus-who"><div className="wk-stage"><p className="note" role="status">{t("wiki.compareChoose")}</p></div></div>}</div>
    {pair && other && stats && <>
      <Group title={t("wiki.stats")} side={t("wiki.lv", { level: at })}>
        {pair.curves ? <label className="wk-level-preview"><span>{t("wiki.previewLevel")}</span><input type="range" min={1} max={99} step={1} value={at} aria-label={t("wiki.previewLevel")} aria-valuetext={t("wiki.lv", { level: at })} onChange={(e) => setLevel(Number(e.target.value))} /><b>{at}</b></label>
          : <div className="chips"><Chip on={at === 1} onClick={() => setLevel(1)}>{t("editor.level1")}</Chip><Chip on={at === 99} onClick={() => setLevel(99)}>{t("editor.level99")}</Chip></div>}
        <p className="wk-note wk-preview-note">{t("wiki.baseStatsOnly")}</p>
        <div className="sts">{names.map(([icon, name], i) => {
          const { left, right, delta } = stats[i], max = i < 2 ? 255 : 110;
          const side = (value: number | undefined, best: boolean) => <><b className={best ? "best" : undefined} title={value === undefined ? t("wiki.previewUnknown") : undefined}>{value ?? "–"}</b><Meter from={0} to={value ?? 0} max={max} /></>;
          return <div className="vs" key={name}>{side(left, !!delta && delta > 0)}<span><Icon name={icon} />{name}</span>{side(right, !!delta && delta < 0)}</div>;
        })}</div>
      </Group>
      {moves(t("wiki.compareCommon"), pair.moves.common)}
      {moves(t("wiki.compareOnly", { name: player.name }), pair.moves.left)}
      {moves(t("wiki.compareOnly", { name: other.name }), pair.moves.right)}
    </>}
  </>;
}
