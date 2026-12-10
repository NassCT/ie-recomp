import { useTranslation } from "react-i18next";
import { Act, Chapters, Region, Sk } from "../components/ui";
import { LineIcon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago, playTime, saveName } from "../lib/format";
import type { Game, Save } from "../data/types";
import { gameName } from "../data/source";
import { errorText } from "../lib/errors";
import { usePageKeys } from "../lib/nav";

/** Home: the large illustration, Continue, and only the chosen save. */
export function Home({ game, save, count, running, error, menuOpen, onChange, onPlay, onNew, onImport }: {
  /** The version played: its name and region above the logo. */
  game: Game; save: Save; count: number; running: boolean; error: unknown; menuOpen: boolean; onChange: () => void; onPlay: () => void;
  /** A new game in a new save file (the others are kept). */
  onNew: () => void; onImport: () => void;
}) {
  const { t, i18n } = useTranslation();
  const when = ago(t, save.lastPlayed, i18n.language);
  usePageKeys({ a: onPlay });
  return (
    <>
      <div className="hero">
        <div className="gname">{gameName(t, game)} <Region code={game.region} title={t(`regions.${game.region}`, { defaultValue: game.region })} /></div>
        <div className="label">{t("home.lastPlayed", { when: when })}</div>
        <div className="logo">IE <span>RECOMP</span></div>
        <p>{t("home.summary", { player: save.player, team: save.team, chapter: save.chapter })}</p>
        <Act label={t(running ? "home.playing" : "home.continue")} busy={running} onClick={onPlay} />
        {error != null && <div className="play-error">{t("home.error", { reason: errorText(error, t) })}</div>}
      </div>
      <div className="strip">
        <div className="hsave">
          <Art id={save.art} className="hthumb" />
          <div className="in">
            <div className="lab">{t("home.selected")}</div>
            <b>{saveName(t, save)}</b>
            <small>{t("home.cardInfo", { team: save.team, members: save.members, time: playTime(t, save.playMinutes), when: when })}</small>
            <Chapters done={save.chapter} />
          </div>
          <div className="lv">{t("home.level")}<em>{save.level}</em></div>
        </div>
        <div className="side2">
          {count > 1 && <Sk icon="save" on={menuOpen} onClick={onChange}>{t("home.change", { count })} <LineIcon name="down" /></Sk>}
          <Sk icon="import" onClick={onImport}>{t("home.import")}</Sk>
          <Sk icon="ball" disabled={running} onClick={onNew}>{t("home.newFile")}</Sk>
        </div>
      </div>
    </>
  );
}
