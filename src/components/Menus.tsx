// Drop-down menus: change save, language, game.
import { Fragment, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Art, GameThumb } from "../lib/art";
import { ago, saveName } from "../lib/format";
import type { Game, Language, Save } from "../data/types";
import { gameName } from "../data/source";
import { Region } from "./ui";

/** Under Home's "Change", or (`at`) under another button that opens it. */
export function SaveMenu({ saves, current, at, onPick, onManage, onImport }: { saves: Save[]; current: string; at?: CSSProperties; onPick: (id: string) => void; onManage: () => void; onImport: () => void }) {
  const { t, i18n } = useTranslation();
  return (
    <div className="menu" style={{ ...(at ?? { left: 620, bottom: 150 }), width: 400 }}>
      <div className="vt">{t("home.changeTitle")}<span>{t("home.count", { count: saves.length })}</span></div>
      {saves.map((s) => (
        <button key={s.id} className={`mi${s.id === current ? " on" : ""}`} onClick={() => onPick(s.id)}>
          <Art id={s.art} className="mthumb" />
          <div className="tx"><b>{saveName(t, s)}</b>
            <small>{t("home.menuInfo", { team: s.team, level: s.level, when: ago(t, s.lastPlayed, i18n.language) })}</small></div>
          {s.id === current && <Icon name="check" />}
        </button>
      ))}
      <div className="mfoot"><button onClick={onManage}><Icon name="save" /> {t("home.manage")}</button><button onClick={onImport}><Icon name="import" /> {t("home.import")}</button></div>
    </div>
  );
}

export function LangMenu({ langs, current, onPick }: { langs: Language[]; current: string; onPick: (c: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="menu" style={{ right: 96, top: 50, width: 330 }}>
      <div className="vt">{t("languages.title")}</div>
      {langs.map((l) => (
        <button key={l.code} className={`mi${l.code === current ? " on" : ""}`} onClick={() => onPick(l.code)}>
          <div className="tx"><b>{l.name}</b><small>{l.done >= 100 ? t("languages.complete") : t("languages.community", { pct: l.done })}</small></div>
          {l.code === current ? <Icon name="check" /> : l.done < 100 && <i className="pct"><i style={{ width: `${l.done}%` }} /></i>}
        </button>
      ))}
      <p className="note">{t("languages.note")}</p>
    </div>
  );
}

/** The games and their versions (IE2 Fire Storm and Blizzard, IE1), each in its regions (FR, EU,
 *  IT, JP badges): a given cartridge is played at once; another one asks for its cartridge (home
 *  page). With several games, each has its heading. A cartridge kept for a version the kit does
 *  not build yet says so. */
export function GameMenu({ games, current, onPick, onAdd }: { games: Game[]; current: string; onPick: (id: string) => void; onAdd: () => void }) {
  const { t } = useTranslation();
  const family = (g: Game) => g.game ?? "ie2";
  const several = new Set(games.map(family)).size > 1;
  return (
    <div className="menu gmenu" style={{ left: 150, top: 50, width: 380 }}>
      <div className="vt">{t("games.choose")}</div>
      {games.map((g, i) => (<Fragment key={g.id}>
        {several && (i === 0 || family(games[i - 1]) !== family(g)) && <div className="mgame">{t(`games.family.${family(g)}`)}</div>}
        <button key={g.id} className={`mi${g.id === current ? " on" : ""}${g.ready ? "" : " dim"}`} onClick={() => onPick(g.id)}>
          <GameThumb game={g} className="mthumb" />
          <div className="tx"><b>{gameName(t, g)} <Region code={g.region} title={t(`regions.${g.region}`, { defaultValue: g.region })} /></b>
            <small>{!g.ready ? t("games.toAdd") : g.playable === false ? t("games.waitsKit") : t("games.ready")}</small></div>
          {g.id === current ? <Icon name="check" /> : !g.ready && <span className="sk sm"><Icon name="import" /> {t("games.add")}</span>}
        </button>
      </Fragment>))}
      <div className="mfoot"><button onClick={onAdd}><Icon name="folder" /> {t("games.addCartridge")}</button></div>
      <p className="note">{t("games.later")}</p>
    </div>
  );
}
