// A technique in the list: a picture of its own scene, its name, its element and its kind, what it is worth.
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ElementIcon, moveIcons } from "../../components/game";
import { Icon } from "../../icons/Icon";
import type { WorldMove } from "../../data/types";
import { askStill, stillOf } from "../../lib/stills";
import { castOf, moveBadge, powerOf, type MoveLine } from "../../lib/wiki";
import { useWiki } from "./context";

/** The picture of a technique; the sign of its kind until it is drawn, and for what has no scene. */
function MoveStill({ move }: { move: WorldMove }) {
  const { version, world, index } = useWiki();
  const [still, setStill] = useState(() => stillOf(version, move.id));
  useEffect(() => {
    const known = stillOf(version, move.id);
    setStill(known);
    if (known !== undefined || move.kind === "skill") return;
    let forget = () => {};
    // Going through the list fast draws only what one stops at.
    const wait = setTimeout(() => {
      const learners = [...(index.learners.get(move.id) ?? [])].filter((l) => l.player.position).sort((a, b) => a.level - b.level);
      const cast = castOf(world, move.id, learners.map((l) => l.player.uid));
      if (cast) forget = askStill(version, move.id, cast, setStill);
    }, 150);
    return () => { clearTimeout(wait); forget(); };
  }, [version, world, index, move]);
  return <span className="mvt-still">{still ? <img src={still.url} alt="" draggable={false} /> : <Icon name={moveIcons[move.kind] ?? "technique"} />}</span>;
}

export function MoveTile({ line: { move, all }, on, badgeTitle, onClick }: { line: MoveLine; on: boolean; badgeTitle?: string; onClick: () => void }) {
  const { t, i18n } = useTranslation();
  const { world } = useWiki();
  return (
    <button type="button" className={`mvt${on ? " selected" : ""}`} title={move.name} onClick={onClick}>
      <MoveStill move={move} />
      <span className="mvt-name"><b>{move.name}</b><small>{all.map((m) => <ElementIcon key={m.id} element={m.element} />)}{t(`editor.kinds.${move.kind}`)}{move.capability && <em title={badgeTitle}>{moveBadge(move, world.game, i18n.language)}</em>}</small></span>
      <span className="mvt-worth">{powerOf(move) > 0 && <strong title={t("editor.power")}>{powerOf(move)}</strong>}<small>{t("editor.tp")} {move.tp}</small></span>
    </button>
  );
}
