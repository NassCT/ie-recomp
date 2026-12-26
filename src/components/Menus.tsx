// Drop-down menus: change save, language (the game's: GameMenu.tsx).
import { Fragment, useLayoutEffect, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago, isOtherVersion, saveName, saveOrigin, withTeam } from "../lib/format";
import type { Language, Save } from "../data/types";
import { Tag } from "./ui";

/** Where a menu opens: under the button of the title bar it belongs to, inside the window. */
export function useUnder(button: string, side: "left" | "right", width: number): CSSProperties {
  const [at, setAt] = useState<CSSProperties>({ visibility: "hidden" });
  useLayoutEffect(() => {
    const place = () => {
      const b = document.querySelector(button)?.getBoundingClientRect();
      const from = !b ? 0 : side === "left" ? b.left : window.innerWidth - b.right;
      setAt({ [side]: Math.max(12, Math.min(from, window.innerWidth - width - 12)), width });
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [button, side, width]);
  return at;
}

/** Over Home's "Change save" (home.css), or (`at`) under another button that opens it. */
export function SaveMenu({ saves, current, game, at, onPick, onNew, onManage, onImport }: { saves: Save[]; current: string; game: string; at?: CSSProperties; onPick: (id: string) => void;
  /** Starts a new game in a new save file (not while a game runs). */
  onNew?: () => void; onManage: () => void; onImport: () => void }) {
  const { t, i18n } = useTranslation();
  // The version's own saves first; those of another cartridge after, under « Other versions ».
  const others = saves.filter((s) => isOtherVersion(s, game));
  const list = [...saves.filter((s) => !isOtherVersion(s, game)), ...others];
  return (
    <div className="menu saves" role="region" aria-label={t("home.changeTitle")} style={{ ...at, width: 500 }}>
      <div className="vt">{t("home.changeTitle")}<span>{t("home.count", { count: saves.length })}</span></div>
      {list.map((s) => (
        <Fragment key={s.id}>
        {s === others[0] && <div className="vt vt-sub" title={t("saves.otherVersionsHint")}>{t("saves.otherVersions")}</div>}
        <button className={`mi${s.id === current ? " on mi-save" : ""}`} onClick={() => onPick(s.id)}>
          <Art id={s.art} className="mthumb" />
          <div className="tx"><b>{saveName(t, s)}</b>
            <small className="chips-line">{others.includes(s) && <Tag tone="region" title={t("saves.originTitle", { code: s.code })}>{saveOrigin(t, s.code, game)}</Tag>}
              <span className="tx-cut">{withTeam(t, "home.menuInfo", s.team, { level: s.level, when: ago(t, s.lastPlayed, i18n.language) })}</span></small></div>
          {s.id === current && <Icon name="check" />}
        </button>
        </Fragment>
      ))}
      <div className="mfoot">{onNew && <button onClick={onNew}><Icon name="ball" /> {t("home.newFile")}</button>}<button onClick={onManage}><Icon name="save" /> {t("home.manage")}</button><button onClick={onImport}><Icon name="import" /> {t("home.import")}</button></div>
    </div>
  );
}

/** Only the names; a community language has a small (i) that opens its credits (Settings › About). */
export function LangMenu({ langs, current, onPick, onCredits }: { langs: Language[]; current: string; onPick: (c: string) => void; onCredits?: () => void }) {
  const { t } = useTranslation();
  const at = useUnder(".langsel", "right", 330);
  return (
    <div className="menu langs" role="region" aria-label={t("languages.title")} style={at}>
      <div className="vt">{t("languages.title")}</div>
      {langs.map((l) => (
        <div key={l.code} className="mi-row">
          <button className={`mi${l.code === current ? " on" : ""}`} onClick={() => onPick(l.code)}>
            <div className="tx"><b lang={l.code}>{l.name}</b></div>
            {l.code === current && <Icon name="check" />}
          </button>
          {l.community && onCredits && <button className="info-b" title={t("settings.credits.translations")}
            aria-label={`${l.name} : ${t("settings.credits.translations")}`} onClick={onCredits}><Icon name="info" /></button>}
        </div>
      ))}
      <p className="note">{t("languages.note")}</p>
    </div>
  );
}
