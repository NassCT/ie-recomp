import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Act, Chapters, Region, Sk, Tag } from "../components/ui";
import { Icon, LineIcon } from "../icons/Icon";
import { ago, cartridgeLanguages, isOtherVersion, playTime, saveName, saveOrigin } from "../lib/format";
import type { Game, Save } from "../data/types";
import { errorText } from "../lib/errors";
import { useModalClose, usePageKeys } from "../lib/nav";
import { DamagedSaves, QuickSavesOnly } from "../components/SaveFiles";
import {
  cartridgeSubtitle,
  cartridgeTitle,
  ie2PairNames,
  isPreview,
} from "../lib/cartridges";

/** What the game played is, in a few lines: Inazuma Eleven 1, 2 or 3, and for 2 what differs
 *  between Firestorm and Blizzard (the names of the region played). The story's differences
 *  stay hidden until the player asks for them. */
export function GameInfo({ game, onClose }: { game: Game; onClose: () => void }) {
  const { t } = useTranslation();
  useModalClose(onClose);
  const [spoilers, setSpoilers] = useState(false);
  const f = game.game ?? "ie2";
  const ie2 = f === "ie2";
  const ie3 = f === "ie3";
  const names = ie2PairNames(game.region);
  return (
    <>
      <div className="veil clear" onClick={onClose} />
      <div className="game-info" role="dialog" aria-label={t("games.about.title")}>
        <div className="vt">{t(`games.family.${f}`, { defaultValue: f })}</div>
        <p>{t(ie3 ? "games.about.ie3" : ie2 ? "games.about.ie2" : "games.about.ie1")}</p>
        <p className="other">{t(ie3 ? "games.about.ie3Short" : ie2 ? "games.about.ie2Short" : "games.about.ie1Short")}</p>
        {ie3 && <>
          <b>{t("games.about.ie3Versions")}</b>
          <ul>
            <li>{t("games.about.ie3Ogre")}</li>
            <li>{t("games.about.ie3BombSpark")}</li>
            <li>{t("games.about.ie3Lang")}</li>
          </ul>
        </>}
        {ie2 && <>
          <b>{t("games.about.versions", names)}</b>
          <ul>
            <li>{t("games.about.players", names)}</li>
            <li>{t("games.about.moves", names)}</li>
            <li>{t("games.about.rivals", names)}</li>
            <li>{t("games.about.trade")}</li>
          </ul>
          <div className="spoil-h">
            <b>{t("games.about.spoilers")}</b>
            <button className="spoil-b" aria-expanded={spoilers} aria-controls="game-info-spoilers" onClick={() => setSpoilers((v) => !v)}>
              {t(spoilers ? "games.about.spoilHide" : "games.about.spoilShow")}
            </button>
          </div>
          {spoilers && <ul id="game-info-spoilers">
            <li>{t("games.about.spoilStory", names)}</li>
            <li>{t("games.about.spoilJoin", names)}</li>
            <li>{t("games.about.spoilGuest", names)}</li>
          </ul>}
        </>}
      </div>
    </>
  );
}

/** The series a cartridge belongs to, as written on its box ("Inazuma Eleven 2"), when its full
 *  title has more than the edition's name; empty for "Inazuma Eleven" and the Japanese title. */
function seriesOf(full: string, short: string): string {
  if (full === short || !full.endsWith(short)) return "";
  return full.slice(0, full.length - short.length).replace(/[\s:\-–—]+$/, "").trim();
}

/** Shared cartridge heading of the home page: the original cartridge title in large (the series
 *  above it, small), the small grey translated edition name under it when different,
 *  the exact Region · Language badge always visible, and the Preview pill. */
function GameHeading({ game, info, onToggleInfo }: {
  game: Game; info: boolean; onToggleInfo: () => void;
}) {
  const { t } = useTranslation();
  const title = cartridgeTitle(game, "short", t);
  const series = seriesOf(cartridgeTitle(game, "full", t), title);
  const sub = cartridgeSubtitle(t, game);
  const fullLangs = cartridgeLanguages(game.languages);
  const regionTip = [t(`regions.${game.region}`, { defaultValue: game.region }), fullLangs].filter(Boolean).join(" · ");
  return (
    <div className="gname">
      {series && <span className="gname-series">{series}</span>}
      <h2 className="logo gname-title">{title}</h2>
      {sub && <span className="gname-sub">{sub}</span>}
      <div className="gname-row">
        <Region code={game.region} title={regionTip} lang={fullLangs} />
        {isPreview(game) && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
        <button className="info-b" title={t("games.about.title")} aria-label={t("games.about.title")} aria-expanded={info} onClick={onToggleInfo}><Icon name="info" /></button>
      </div>
    </div>
  );
}

type HomeProps = {
  game: Game;
  running: boolean; error: unknown;
};

/** What every home page says first: when it was last played, the cartridge, the save in one line, and the actions. */
function Hero({ game, running, error, label, save, text, play, onPlay, raised = false, children }: HomeProps & {
  /** When it was last played; nothing for a save of another cartridge (its tag names it). */
  label?: string; save?: Save;
  /** In place of the save's line, when there is nothing to say of it. */
  text?: string;
  play: string; onPlay: () => void;
  /** A menu of the page is open: over the veil. */
  raised?: boolean;
  /** What stands beside the main action. */
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const [info, setInfo] = useState(false);
  usePageKeys({ a: onPlay, back: () => { if (!info) return false; setInfo(false); return true; } });
  return (
    <div className={`hero${info || raised ? " raised" : ""}`}>
      {label && <div className="label">{label}</div>}
      <GameHeading game={game} info={info} onToggleInfo={() => setInfo((v) => !v)} />
      {info && <GameInfo game={game} onClose={() => setInfo(false)} />}
      <p>{save
        ? <><b>{saveName(t, save)}</b> {t("home.saveLine", { level: save.level, time: playTime(t, save.playMinutes), members: save.members })}
          {isOtherVersion(save, game.id) && <Tag tone="region" title={t("saves.originTitle", { code: save.code })}>{saveOrigin(t, save.code, game.id)}</Tag>}</>
        : text}</p>
      {save && <Chapters done={save.chapter} />}
      <div className="hero-acts">
        <Act label={t(running ? "home.playing" : play)} busy={running} onClick={onPlay} />
        {children}
      </div>
      {error != null && <div className="play-error">{t("home.error", { reason: errorText(error, t) })}</div>}
    </div>
  );
}

/** A damaged save that a copy can bring back, said on the home page. */
function Damaged({ damaged, running, onRepair, quick = 0, onQuick = () => {} }: { damaged: number; running: boolean; onRepair: () => void; quick?: number; onQuick?: () => void }) {
  return damaged > 0 || quick > 0 ? (
    <div className="hero-damaged">
      <DamagedSaves count={damaged} running={running} onRepair={onRepair} />
      <QuickSavesOnly count={quick} onOpen={onQuick} />
    </div>
  ) : null;
}

/** Home: the large illustration, Continue, and the way to another save. */
export function Home({ save, menu, onChange, onPlay, damaged, onRepair, ...rest }: HomeProps & {
  save: Save; onPlay: () => void;
  damaged: number; onRepair: () => void;
  /** The list of the saves, when it is open; what opens it. */
  menu: ReactNode; onChange: () => void;
}) {
  const { t, i18n } = useTranslation();
  // The launcher cannot read every Inazuma Eleven 3 save: its name alone, then.
  const known = !save.empty && save.chapter > 0;
  return (
    <>
      <Hero {...rest} label={isOtherVersion(save, rest.game.id) ? undefined : t("home.lastPlayed", { when: ago(t, save.lastPlayed, i18n.language) })}
        save={known ? save : undefined} text={saveName(t, save)} play="home.continue" onPlay={onPlay} raised={!!menu}>
        <div className="hero-change">
          <Sk icon="save" on={!!menu} onClick={onChange}>{t("home.change")} <LineIcon name="down" /></Sk>
          {menu}
        </div>
      </Hero>
      <Damaged damaged={damaged} running={rest.running} onRepair={onRepair} />
    </>
  );
}

/** Home of a game without a save: start it, import one, or put back a deleted one. */
export function HomeNew({ damaged, onRepair, quick, onQuick, deleted, onPlay, onImport, onDeleted, ...rest }: HomeProps & {
  damaged: number; onRepair: () => void; quick: number; onQuick: () => void; deleted: number; onPlay: () => void; onImport: () => void; onDeleted: () => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <Hero {...rest} label={t("games.ready")} text={t("empty.savesTitle")} play="home.newGame" onPlay={onPlay}>
        <Sk icon="import" onClick={onImport}>{t("home.import")}</Sk>
        {deleted > 0 && <Sk icon="refresh" onClick={onDeleted}>{t("saves.deletedButton", { count: deleted })}</Sk>}
      </Hero>
      <Damaged damaged={damaged} running={rest.running} onRepair={onRepair} quick={quick} onQuick={onQuick} />
    </>
  );
}
