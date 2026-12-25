// Drop-down menus: change save, language, game.
import { Fragment, useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { loadGameCards, type GameCard } from "../data/source";
import { Icon, LineIcon } from "../icons/Icon";
import { Art, GameThumb, folderArt } from "../lib/art";
import { ago, cartridgeLanguages, cartridgeLanguagesCompact, isOtherVersion, playTime, saveName, saveOrigin, withTeam } from "../lib/format";
import type { Game, Language, Save } from "../data/types";
import { FireIce } from "./FireIce";
import { RegionBadge } from "./Cartridges";
import { Region, Tag } from "./ui";
import {
  cartridgeSubtitle,
  cartridgeTitle,
  family,
  families,
  showsComingSoon,
  isPreview,
  ownedRegions,
  regionInUse,
  regionKey,
  regionOfGame,
  sideOf,
  versionIn,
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

/** The games, a line each: its picture, the version it opens on and how far its last save is. A click plays it; its versions
 *  (when several were given) open under it: Firestorm and Blizzard side by side, the editions of Inazuma Eleven 3, the
 *  regions as tabs that only browse, so that looking never changes the game played. */
export function GameMenu({ games, current, save, onPick, onAdd }: { games: Game[]; current: string;
  /** The save chosen of the game played. */
  save?: Save; onPick: (id: string) => void; onAdd: (asked: AddFor) => void }) {
  const { t } = useTranslation();
  const at = useUnder(".gsel", "left", 580);
  const [browsed, setBrowsed] = useState<Record<string, string>>({});
  const list = families(games).map((f) => ({ f, version: versionInUse(games, f) })).sort((a, b) => Number(!a.version) - Number(!b.version));
  const played = games.find((g) => g.id === current);
  // The game whose versions are listed: the one played at first.
  const [open, setOpen] = useState<string | null>(played ? family(played) : null);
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
  useEffect(() => { menu.current?.querySelector(".gm-card.on")?.scrollIntoView({ block: "nearest" }); }, []);

  const renderEntry = (g: Game, pick: (v: Game) => void) => {
    const title = cartridgeTitle(g, "short", t);
    const sub = cartridgeSubtitle(t, g);
    const regTip = [t(`regions.${g.region}`, { defaultValue: g.region }), cartridgeLanguages(g.languages)].filter(Boolean).join(" · ");
    return (
      <button key={g.id} className={`mi${g.id === current ? " on" : ""}${g.ready ? "" : " dim"}`} onClick={() => pick(g)}>
        <GameThumb game={g} className="mthumb" />
        <div className="tx">
          <div className="tx-title">
            <b>{title}</b>
            {isPreview(g) && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
            {showsComingSoon(g) && <Tag tone="soon" title={t("games.comingSoonHint")}>{t("games.comingSoon")}</Tag>}
          </div>
          {sub && <span className="sub-ed">{sub}</span>}
          <small className="tx-meta">
            <Region code={g.region} title={regTip} lang={cartridgeLanguagesCompact(g.languages)} />
            <span className="st" title={status(t, g)}>{status(t, g)}</span>
          </small>
        </div>
        {g.id === current && <Icon name="check" />}
      </button>
    );
  };

  const versions = (f: string) => {
    const regions = ownedRegions(games, f);
    const activeReg = current ? regionOfGame(games, f, current) : null;
    // Local browsed tab (the region of the version played, else the one in use).
    const preferred = browsed[f] && regions.some((r) => r.key === browsed[f]) ? browsed[f] : null;
    const shown = preferred ?? activeReg ?? regionInUse(games, f) ?? regionKey(games.find((g) => family(g) === f)!);
    const pick = (g: Game) => (g.ready && g.supported !== false ? onPick(g.id) : onAdd({ family: f, side: sideOf(g), from: g.id }));
    const browseRegion = (r: string) => setBrowsed((prev) => ({ ...prev, [f]: r }));
    const fire = versionIn(games, f, shown, "fire"), ice = versionIn(games, f, shown, "ice");
    const editions = f === "ie3" ? games.filter((g) => family(g) === f && regionKey(g) === shown && g.supported !== false) : [];
    const one = versionIn(games, f, shown);
    return (
      <div className="gm-versions">
        {regions.length > 1 && <RegionBadge regions={regions} current={shown} activeRegion={activeReg} browse showCounts onPick={browseRegion} />}
        {f === "ie2" && fire && ice
          ? <FireIce pair={{ fire, ice }} current={current} status={(g) => status(t, g)} onPick={(id) => pick(games.find((g) => g.id === id)!)} />
          : f === "ie3" && editions.length > 0
            ? <div className="gm-editions">{editions.map((ed) => renderEntry(ed, pick))}</div>
            : one && renderEntry(one, pick)}
      </div>
    );
  };

  return (
    <div className="menu gmenu" role="region" aria-label={t("games.choose")} style={at} ref={menu}>
      <div className="vt">{t("games.choose")}</div>
      {list.map(({ f, version }) => {
        const on = !!version && version.id === current;
        const card = cards.find((c) => c.code === version?.id);
        const last = on ? save : card?.save ?? undefined;
        const known = !!last && !last.empty && last.chapter > 0;
        const several = versionsOf(games, f).length > 1;
        const name = t(`games.family.${f}`, { defaultValue: f });
        return (
          <div key={f} className={`gm-card${on ? " on" : ""}`}>
            <div className="gm-line">
              <button className={`mi${on ? " on" : ""}${version ? "" : " dim"}`} aria-pressed={on} onClick={() => (version ? onPick(version.id) : onAdd({ family: f }))}>
                <i className="gm-pic" style={version && folderArt(card?.art ?? null, version.platform === "3ds" || card?.art ? "a05" : version.art)} />
                <div className="tx"><b>{name}</b>
                  <small className="tx-cut">{!version ? t("games.toAdd") : known ? t("home.tile", { chapter: last.chapter, time: playTime(t, last.playMinutes) }) : showsComingSoon(version) ? t("games.comingSoon") : status(t, version)}</small></div>
                {version && !several && <Region code={version.region} title={cartridgeLanguages(version.languages)} />}
                {!version && <Icon name="import" />}
              </button>
              {version && several && <button className={`sk gm-ver${open === f ? " open" : ""}`} aria-expanded={open === f} title={t("games.versions")} aria-label={`${name} : ${t("games.versions")}`}
                onClick={() => setOpen((o) => (o === f ? null : f))}><span>{f === "ie1" ? cartridgeLanguages(version.languages) : cartridgeTitle(version, "short", t)}</span><Region code={version.region} /><LineIcon name="down" /></button>}
            </div>
            {several && open === f && versions(f)}
          </div>
        );
      })}
      {/* The one "Add a cartridge" of the menu (a game without its cartridge opens the same dialog, for that game): every
          way leads to the same preparation, on the home page. */}
      <div className="mfoot"><button className="gm-addone" onClick={() => onAdd({})}><Icon name="import" /> {t("cartridges.add")}</button></div>
    </div>
  );
}
