// The game menu of the title bar: a line per game, its cartridge's icon and name, and the languages of its cartridges.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Game } from "../data/types";
import { Icon, LineIcon } from "../icons/Icon";
import { GameThumb } from "../lib/art";
import { cartridgeLanguages } from "../lib/format";
import { cartridgeLabel, editionName, editionsOf, families, family, isPreview, showsComingSoon, versionInUse, versionOfEdition, type AddFor } from "../lib/cartridges";
import { Tag } from "./ui";
import { useUnder } from "./Menus";

/** One edition: its icon, its name and its cartridges by their languages. The line plays the cartridge it was last played
 *  with, a language plays that one. */
function EditionLine({ versions, main, current, series, onPick }: { versions: Game[]; main: Game; current: string;
  /** The game's name over the edition's (a line of its own, not under its game). */
  series?: string; onPick: (id: string) => void }) {
  const { t } = useTranslation();
  const played = versions.find((g) => g.id === current);
  const shown = played ?? main;
  const name = editionName(t, shown);
  const state = played ? t(`games.cartridgeOf.${played.region}`, { defaultValue: t(`regions.${played.region}`, { defaultValue: played.region }) }) : "";
  return (
    <div className={`gm-line${played ? " on" : ""}`}>
      <button className="gm-main" aria-pressed={!!played} onClick={() => onPick(shown.id)}>
        <GameThumb game={shown} className="gm-icon" />
        <span className="gm-name">{series && series !== name && <small>{series}</small>}<b>{name}</b>{state && <small>{state}</small>}</span>
      </button>
      {isPreview(shown) && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
      {versions.every(showsComingSoon) && <Tag tone="soon" title={t("games.comingSoonHint")}>{t("games.comingSoon")}</Tag>}
      <span className="gm-langs">
        {versions.map((g) => {
          const tip = [t(`regions.${g.region}`, { defaultValue: g.region }), cartridgeLanguages(g.languages), isPreview(g) ? t("games.preview") : ""].filter(Boolean).join(" · ");
          return <button key={g.id} className={`gm-lang${g.id === current ? " on" : ""}`} aria-pressed={g.id === current} title={tip} aria-label={`${name} · ${tip}`}
            onClick={() => onPick(g.id)}>{cartridgeLabel(g, versions)}</button>;
        })}
      </span>
    </div>
  );
}

/** The games. One with a single edition is a line; one with several opens them under its name. */
export function GameMenu({ games, current, onPick, onAdd }: { games: Game[]; current: string; onPick: (id: string) => void; onAdd: (asked: AddFor) => void }) {
  const { t, i18n } = useTranslation();
  const at = useUnder(".gsel", "left", 540);
  const list = families(games).map((f) => ({ f, version: versionInUse(games, f), editions: editionsOf(games, f) })).sort((a, b) => Number(!a.version) - Number(!b.version));
  const played = games.find((g) => g.id === current);
  // The game whose editions are listed: the one played, until another is opened (null: none).
  const [asked, setAsked] = useState<string | null>();
  const open = asked === undefined ? (played ? family(played) : null) : asked;
  // The game played is in sight, however long the list is.
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => { menu.current?.querySelector(".gm-line.on")?.scrollIntoView({ block: "nearest" }); }, []);
  const language = i18n.language.slice(0, 2);
  return (
    <div className="menu gmenu" role="region" aria-label={t("games.choose")} style={at} ref={menu}>
      <div className="vt">{t("games.choose")}</div>
      {list.map(({ f, version, editions }) => {
        const series = t(`games.family.${f}`, { defaultValue: f });
        if (!version) return (
          <div key={f} className="gm-line dim"><button className="gm-main" onClick={() => onAdd({ family: f })}>
            <i className="gm-icon none"><Icon name="cart" /></i><span className="gm-name"><b>{series}</b><small>{t("games.toAdd")}</small></span><Icon name="import" />
          </button></div>
        );
        const line = (versions: Game[], own: boolean) => <EditionLine key={versions[0].id} versions={versions} current={current} series={own ? series : undefined}
          main={versionOfEdition(versions, version, played, language)} onPick={onPick} />;
        if (editions.length === 1) return <div key={f}>{line(editions[0], true)}</div>;
        const opened = open === f;
        const others = editions.filter((e) => !e.includes(version));
        return (
          <div key={f} className="gm-group">
            <div className={`gm-line${opened ? " gm-head" : ""}`}><button className="gm-main" aria-expanded={opened} onClick={() => setAsked(opened ? null : f)}>
              {opened ? <span className="gm-name"><b>{series}</b></span> : <>
                <GameThumb game={version} className="gm-icon" />
                <span className="gm-name"><small>{series}</small><b>{editionName(t, version)}</b></span>
                <span className="gm-others">{others.map((e) => <GameThumb key={e[0].id} game={e[0]} className="gm-icon" />)}</span></>}
              <span className={`gm-more${opened ? " open" : ""}`}><LineIcon name="down" /></span>
            </button></div>
            {opened && <div className="gm-editions">{editions.map((e) => line(e, false))}</div>}
          </div>
        );
      })}
      {/* The one "Add a cartridge" of the menu (a game without its cartridge opens the same dialog, for that game). */}
      <div className="mfoot"><button className="gm-addone" onClick={() => onAdd({})}><Icon name="import" /> {t("cartridges.add")}</button></div>
    </div>
  );
}
