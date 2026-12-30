// One current player and one chosen player from this cartridge, alongside their actual data.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Chip, ElementIcon, Face, Find, MoveRow, statKeys } from "../../components/game";
import type { WorldPlayer } from "../../data/types";
import { canCompareIntermediate, comparisonCandidates, comparePlayerStats, comparePlayerTechniques } from "../../lib/wikiCompare";
import { moveBadge, playerLabel } from "../../lib/wiki";
import { Group } from "./parts";
import { useKept, useWiki } from "./context";

export function PlayerComparison({ player, level, setLevel, children }: { player: WorldPlayer; level: number; setLevel: (n: number) => void; children: ReactNode }) {
  const { t, i18n } = useTranslation();
  const { world, index, version, favorites, go } = useWiki();
  const [choice, setChoice] = useKept<{ owner: number; open: boolean; chosen?: number }>("players.compare", { owner: player.uid, open: false });
  const open = choice.owner === player.uid && choice.open, chosen = choice.owner === player.uid ? choice.chosen : undefined;
  const [query, setQuery] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const other = open ? index.roster.find((p) => p.uid === chosen && p.uid !== player.uid && !!p.position) : undefined;
  const results = useMemo(() => comparisonCandidates(index, player.uid, query, favorites), [index, player.uid, query, favorites]);
  const canSimulate = !!other && canCompareIntermediate(world, player, other);
  const compareLevel = canSimulate || level === 1 ? level : 99;
  const stats = other ? comparePlayerStats(world, player, other, compareLevel) : undefined;
  const techniques = other ? comparePlayerTechniques(player, other) : undefined;
  const otherUid = other?.uid;
  const edition = (p: WorldPlayer) => p.edition ? t(`games.${p.edition}`) : world.game === "ie2" ? t("wiki.sharedEditions") : "";
  const team = (p: WorldPlayer) => index.teams.get(p.uid)?.[0]?.name;
  const position = (p: WorldPlayer) => p.position ? t(`editor.positions.${p.position}`) : "";
  const levels = (list: number[]) => list.map((n) => n < 100 ? t("wiki.learnt", { level: n }) : t("wiki.notByLevel")).join(" · ");
  const clear = () => { setChoice({ owner: player.uid, open: true }); setQuery(""); };
  // The chosen result goes away when the pair appears; keep a keyboard/controller focus target.
  useEffect(() => {
    if (!open || !document.documentElement.classList.contains("key-nav")) return;
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === document.body) panel.current?.querySelector<HTMLElement>(otherUid !== undefined ? ".wk-compare-change" : ".find input")?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [open, otherUid]);
  const identity = (p: WorldPlayer, side: "A" | "B") => <div className="wk-compare-person">
    <Face uid={p.uid} element={p.element} /><div><b><em>{side}</em> {p.name}</b>
      <small><ElementIcon element={p.element} />{[position(p), team(p), edition(p), other?.name === player.name ? `#${p.uid}` : ""].filter(Boolean).join(" · ")}</small>
    </div>
  </div>;
  const moveList = (rows: NonNullable<typeof techniques>["common"], side?: "left" | "right") => <div className="lns">
    {rows.length ? rows.map((row) => {
      const move = index.moves.get(row.id);
      const info = side ? levels(row[side]) : `A : ${levels(row.left)} · B : ${levels(row.right)}`;
      const badge = move?.capability ? moveBadge(move, world.game, i18n.language) : "";
      return move ? <MoveRow key={row.id} move={move} onClick={() => go({ tab: "moves", id: row.id })}><small className="wk-compare-levels">{badge && `${badge} · `}{info}</small></MoveRow>
        : <div className="wk-note" key={row.id}>#{row.id} · {info}</div>;
    }) : <p className="wk-note">{t("editor.none")}</p>}
  </div>;
  if (!player.position) return <>{children}</>;
  return <>
    <div className="wk-compare-toggle"><Chip icon="player" on={open} onClick={() => setChoice({ owner: player.uid, open: !open, chosen })}>{t("wiki.comparePlayers")}</Chip></div>
    {open && <div className="wk-compare-panel" ref={panel}>
      <p className="wk-note">{t("wiki.compareSource", { version })}</p>
      {!other && <Group title={t("wiki.compareChoose")}>
        <Find value={query} label={t("wiki.findPlayer")} onChange={setQuery} />
        {results.total > 0 && <div className="wk-compare-results"><p className="wk-note">{t("wiki.compareResults", { shown: results.players.length, total: results.total })}</p>
          {results.players.map((p) => <button type="button" className="who wk-compare-result" key={p.uid} title={playerLabel(p.name, team(p))} onClick={() => { setChoice({ owner: player.uid, open: true, chosen: p.uid }); setQuery(""); }}>
            <Face uid={p.uid} element={p.element} /><b>{p.name}</b><small><ElementIcon element={p.element} />{[position(p), team(p), edition(p), results.players.some((q) => q.uid !== p.uid && q.name === p.name) ? `#${p.uid}` : ""].filter(Boolean).join(" · ")}</small>
          </button>)}</div>}
        {!results.total && <p className="wk-note">{query.trim() ? t("editor.none") : t("wiki.compareSearchHint")}</p>}
      </Group>}
      {other && stats && techniques && <>
        <div className="wk-compare-pair">{identity(player, "A")}{identity(other, "B")}</div>
        <button type="button" className="sk sm wk-compare-change" onClick={clear}>{t("wiki.compareChange")}</button>
        <Group title={t("wiki.stats")} side={t("wiki.lv", { level: compareLevel })}>
          {canSimulate ? <label className="wk-level-preview"><span>{t("wiki.previewLevel")}</span><input type="range" min={1} max={99} step={1} value={compareLevel} aria-label={t("wiki.previewLevel")} aria-valuetext={t("wiki.lv", { level: compareLevel })} onChange={(e) => setLevel(Number(e.target.value))} /><b>{compareLevel}</b></label>
            : <><div className="chips"><Chip on={compareLevel === 1} onClick={() => setLevel(1)}>{t("editor.level1")}</Chip><Chip on={compareLevel === 99} onClick={() => setLevel(99)}>{t("editor.level99")}</Chip></div><p className="wk-note">{t("wiki.compareEndpoints")}</p></>}
          <p className="wk-note wk-preview-note">{t("wiki.baseStatsOnly")}</p>
          <table className="wk-compare-stats"><thead><tr><th scope="col">{t("wiki.stats")}</th><th scope="col">A</th><th scope="col">B</th><th scope="col">{t("wiki.compareDifference")}</th></tr></thead><tbody>
            {[t("editor.fp"), t("editor.tp"), ...statKeys.map((key) => t(`editor.stats.${key}`))].map((name, i) => {
              const { left, right, delta } = stats[i];
              return <tr key={i}><th scope="row">{name}</th><td title={left === undefined ? t("wiki.previewUnknown") : undefined}>{left ?? "–"}</td><td title={right === undefined ? t("wiki.previewUnknown") : undefined}>{right ?? "–"}</td><td>{delta === undefined ? "–" : `${delta > 0 ? "+" : ""}${delta}`}</td></tr>;
            })}
          </tbody></table>
        </Group>
        <Group title={t("wiki.compareCommon")} count={techniques.common.length}>{moveList(techniques.common)}</Group>
        <Group title={t("wiki.compareOnly", { name: player.name })} count={techniques.left.length}>{moveList(techniques.left, "left")}</Group>
        <Group title={t("wiki.compareOnly", { name: other.name })} count={techniques.right.length}>{moveList(techniques.right, "right")}</Group>
      </>}
    </div>}
    {!other && children}
  </>;
}
