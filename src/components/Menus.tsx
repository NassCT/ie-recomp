// Drop-down menus: change save, language, game.
import { Fragment, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { loadGameCards, type GameCard } from "../data/source";
import { Icon, LineIcon } from "../icons/Icon";
import { Art, folderArt } from "../lib/art";
import { ago, cartridgeLanguages, cartridgeLanguagesCompact, isOtherVersion, playTime, saveName, saveOrigin, withTeam } from "../lib/format";
import type { Game, Language, Save } from "../data/types";
import { Region, Tag } from "./ui";
import {
  cartridgeSubtitle,
  cartridgeTitle,
  family,
  families,
  showsComingSoon,
  isPreview,
  versionInUse,
  versionsOf,
  type AddFor,
} from "../lib/cartridges";

/** Where a menu opens: under the button of the title bar it belongs to, inside the window. */
function useUnder(button: string, side: "left" | "right", width: number): CSSProperties {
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

/** A version's state under its name: ready, to add, waiting for its kit, not supported. */
function status(t: (k: string) => string, g: Game) {
  return g.supported === false ? t("games.notSupported") : !g.ready ? t("games.toAdd")
    : showsComingSoon(g) ? t("games.comingSoonReady") : g.playable === false ? t("games.waitsKit") : t("games.ready");
}

/** One region's versions together (Fire then Ice in French, then in Spanish), in the order the regions come. */
const byRegion = (games: Game[]) => {
  const at = (g: Game) => games.findIndex((x) => x.region === g.region);
  return [...games].sort((a, b) => at(a) - at(b));
};

/** The games, a line each: its picture and how far its last save is. A game with one version is played by a click; with
 *  several, the click opens them under it, a line each with its language, and that line plays it. */
export function GameMenu({ games, current, save, onPick, onAdd }: { games: Game[]; current: string;
  /** The save chosen of the game played. */
  save?: Save; onPick: (id: string) => void; onAdd: (asked: AddFor) => void }) {
  const { t } = useTranslation();
  const at = useUnder(".gsel", "left", 460);
  const list = families(games).map((f) => ({ f, version: versionInUse(games, f), versions: byRegion(versionsOf(games, f)) })).sort((a, b) => Number(!a.version) - Number(!b.version));
  const played = games.find((g) => g.id === current);
  // The game whose versions are listed: the one played, until another is opened (null: none).
  const [asked, setAsked] = useState<string | null>();
  const open = asked === undefined ? (played ? family(played) : null) : asked;
  const [cards, setCards] = useState<GameCard[]>([]);
  const codes = list.flatMap((x) => (x.version ? [x.version.id] : [])).join(",");
  useEffect(() => {
    if (!codes) return;
    let alive = true;
    loadGameCards(codes.split(",")).then((c) => { if (alive) setCards(c); }).catch((e) => console.error("Could not read the games", e));
    return () => { alive = false; };
  }, [codes]);
  // The game played is in sight, however long the list is.
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => { menu.current?.querySelector(".mi.on")?.scrollIntoView({ block: "nearest" }); }, []);
  return (
    <div className="menu gmenu" role="region" aria-label={t("games.choose")} style={at} ref={menu}>
      <div className="vt">{t("games.choose")}</div>
      {list.map(({ f, version, versions }) => {
        const card = cards.find((c) => c.code === version?.id);
        const last = version?.id === current ? save : card?.save ?? undefined;
        const known = !!last && !last.empty && last.chapter > 0;
        const several = versions.length > 1;
        const on = !several && version?.id === current;
        return (
          <div key={f} className="gm-card">
            <button className={`mi${on ? " on" : ""}${version ? "" : " dim"}`} aria-expanded={several ? open === f : undefined}
              onClick={() => { if (!version) onAdd({ family: f }); else if (several) setAsked(open === f ? null : f); else onPick(version.id); }}>
              <i className="gm-pic" style={version && folderArt(card?.art ?? null, version.platform === "3ds" || card?.art ? "a05" : version.art)} />
              <div className="tx"><b>{t(`games.family.${f}`, { defaultValue: f })}</b>
                <small>{!version ? t("games.toAdd") : known ? t("home.tile", { chapter: last.chapter, time: playTime(t, last.playMinutes) }) : showsComingSoon(version) ? t("games.comingSoon") : status(t, version)}</small></div>
              {several ? <span className={`gm-more${open === f ? " open" : ""}`}><LineIcon name="down" /></span> : version ? on && <Icon name="check" /> : <Icon name="import" />}
            </button>
            {several && open === f && <div className="gm-versions">
              {versions.map((g) => (
                <button key={g.id} className={`mi${g.id === current ? " on" : ""}`} aria-pressed={g.id === current} title={[cartridgeTitle(g, "full", t), cartridgeSubtitle(t, g)].filter(Boolean).join(" · ")} onClick={() => onPick(g.id)}>
                  {/* Inazuma Eleven's cartridges only differ by their language. */}
                  <b className="tx">{f === "ie1" ? cartridgeLanguages(g.languages) : cartridgeTitle(g, "short", t)}</b>
                  {isPreview(g) && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
                  <Region code={g.region} title={t(`regions.${g.region}`, { defaultValue: g.region })} lang={f === "ie1" ? undefined : g.languages && g.languages.length > 1 ? cartridgeLanguagesCompact(g.languages) : cartridgeLanguages(g.languages)} />
                  {g.id === current && <Icon name="check" />}
                </button>
              ))}
            </div>}
          </div>
        );
      })}
      {/* The one "Add a cartridge" of the menu (a game without its cartridge opens the same dialog, for that game): every
          way leads to the same preparation, on the home page. */}
      <div className="mfoot"><button className="gm-addone" onClick={() => onAdd({})}><Icon name="import" /> {t("cartridges.add")}</button></div>
    </div>
  );
}
