import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { folderArt } from "../lib/art";
import { cartridgeLanguages, playTime } from "../lib/format";
import { cartridgeTitle, families, family, showsComingSoon, versionInUse } from "../lib/cartridges";
import { loadGameCards, type GameCard } from "../data/source";
import { VersionMenu } from "./Menus";
import { Chapters, Region } from "./ui";
import type { Game, Save } from "../data/types";

/** The games at the bottom of the home page, one card each: its picture, the version it opens on (a click there lists the
 *  others given: edition, region) and how far its last save is. A click on the card plays that game. */
export function GameTiles({ games, game, save, open, onPick, onMenu, onAdd }: {
  games: Game[]; game: Game; save?: Save;
  /** The list of a game's versions is open. */
  open: boolean;
  onPick: (id: string) => void; onMenu: () => void; onAdd: (family: string) => void;
}) {
  const { t } = useTranslation();
  const [cards, setCards] = useState<GameCard[]>([]);
  const [listed, setListed] = useState(family(game));
  const tiles = families(games).map((f) => ({ f, version: versionInUse(games, f) }));
  const codes = tiles.flatMap((x) => (x.version ? [x.version.id] : [])).join(",");
  // The list closed without a click elsewhere (Esc, a version picked): back on the button it came from.
  const opener = useRef<HTMLButtonElement | null>(null);
  useEffect(() => { if (!open && opener.current && (!document.activeElement || document.activeElement === document.body)) opener.current.focus(); opener.current = open ? opener.current : null; }, [open]);
  // `save`: read again after a game, a save imported, another one chosen.
  useEffect(() => {
    if (!codes) return;
    let alive = true;
    loadGameCards(codes.split(",")).then((c) => { if (alive) setCards(c); }).catch((e) => console.error("Could not read the games", e));
    return () => { alive = false; };
  }, [codes, save]);
  return (
    <section className={`tiles${open ? " raised" : ""}`} aria-label={t("home.games")}>
      <div className="label">{t("home.games")}</div>
      <div className="tiles-row">
        {tiles.map(({ f, version }) => {
          const on = !!version && f === family(game);
          const card = cards.find((c) => c.code === version?.id);
          const last = on ? save : card?.save ?? undefined;
          const known = !!last && !last.empty && last.chapter > 0;
          const menu = open && listed === f;
          return (
            <div key={f} className={`tile${on ? " on" : ""}${version ? "" : " missing"}`}>
              <button className="tile-b" aria-pressed={on} aria-label={t(`games.family.${f}`, { defaultValue: f })} onClick={() => { if (!version) onAdd(f); else if (!on) onPick(version.id); }} />
              <i className="tile-pic" style={version && folderArt(card?.art ?? null, version.platform === "3ds" || card?.art ? "a05" : version.art)} />
              <div className="tile-tx">
                <b>{t(`games.family.${f}`, { defaultValue: f })}</b>
                <small>{!version ? t("games.toAdd") : known ? t("home.tile", { chapter: last.chapter, time: playTime(t, last.playMinutes) }) : t(showsComingSoon(version) ? "games.comingSoon" : "games.ready")}</small>
                {known && <Chapters done={last.chapter} />}
              </div>
              {version
                ? <button className={`tile-ver${menu ? " on" : ""}`} aria-expanded={menu} title={t("games.versions")} onClick={(e) => { opener.current = e.currentTarget; setListed(f); if (!open || listed === f) onMenu(); }}>
                    <span>{f === "ie1" ? cartridgeLanguages(version.languages) : cartridgeTitle(version, "short", t)}</span>
                    <Region code={version.region} title={cartridgeLanguages(version.languages)} /><LineIcon name="down" /></button>
                : <i className="tile-add"><Icon name="import" /></i>}
              {menu && <VersionMenu games={games} of={f} current={game.id} onPick={onPick} onAdd={() => onAdd(f)} />}
            </div>
          );
        })}
      </div>
    </section>
  );
}
