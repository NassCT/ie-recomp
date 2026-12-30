import { useTranslation } from "react-i18next";
import { Icon } from "../icons/Icon";
import { GameThumb } from "../lib/art";
import { editionName, families, family, versionInUse } from "../lib/cartridges";
import { cartridgeLanguages, formatDate } from "../lib/format";
import type { Game } from "../data/types";
import { MobileCartridgeAction, type MobileCartridgeLink } from "./MobileCartridge";
import { canReprepare } from "../lib/preparationOrigin";
import { isAndroidLauncher } from "../lib/mobile";

/** One shortcut per installed game family. Actual cartridge editions and languages come
 *  from the same inventory as the desktop game menu, never from preview-only defaults. */
export function MobileLibrary({ games, current, onPick, onAdd, link, disabled = false }: {
  games: Game[]; current: string; onPick: (id: string) => void; onAdd: () => void; link?: MobileCartridgeLink; disabled?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const list = families(games).flatMap((f) => {
    // The title bar's exact cartridge wins over remembered family preferences.
    // Never label a non-ready or unsupported cartridge as the active library card.
    const v = games.find((g) => g.id === current && family(g) === f && g.ready && g.supported !== false)
      ?? versionInUse(games, f);
    return v ? [v] : [];
  });
  if (!list.length) return null;
  return <section className="mobile-library" aria-label={t("games.choose")}>
    <div className="library-head"><h2>{t("games.choose")}</h2><button className="library-add" type="button" disabled={disabled || link?.busy} onClick={onAdd}><Icon name="import" />{t("cartridges.add")}</button></div>
    <div className="library-cards">
      {list.map((g) => {
        const title = editionName(t, g);
        const series = t(`games.family.${family(g)}`, { defaultValue: family(g) });
        const region = [g.region, cartridgeLanguages(g.languages)].filter(Boolean).join(" · ");
        const lastSession = typeof g.lastSession === "number" && g.lastSession > 0 && !Number.isNaN(new Date(g.lastSession).getTime())
          ? formatDate(g.lastSession, i18n.language) : null;
        return <button key={g.id} type="button" className={`library-card${g.id === current ? " active" : ""}`} aria-pressed={g.id === current} disabled={disabled || link?.busy} onClick={() => onPick(g.id)}>
          {g.icon ? <GameThumb game={g} className="library-art" /> : <i className="library-art empty"><Icon name="cart" /></i>}
          <span className="library-name">{series !== title && <small>{series}</small>}<b>{title}</b><small>{region}</small>{lastSession && <small>{t("games.lastSession", { date: lastSession })}</small>}{g.preparationOrigin && <small>{t(`prep.origin.${g.preparationOrigin}`)}</small>}</span>
          {g.id === current && <Icon name="check" />}
        </button>;
      })}
    </div>
    {link && <MobileCartridgeAction {...link} disabled={disabled || link.disabled} />}
  </section>;
}

/** Current edition only; a different/unknown origin is never a mandatory update
 * and never changes Play. A separately confirmed cartridge picker is required. */
export function MobilePreparationState({ game, disabled, onReprepare }: {
  game: Game; disabled: boolean; onReprepare: () => void;
}) {
  const { t } = useTranslation();
  const android = isAndroidLauncher();
  if (!android || !game.built || game.preparationOrigin === undefined) return null;
  return <section className="mobile-preparation-state" aria-label={t("prep.originTitle")}>
    <div><b>{t("prep.originTitle")}</b><p>{t(`prep.originDetail.${game.preparationOrigin}`)}</p></div>
    {canReprepare(game, android) && <button className="library-add reprepare-action" type="button" disabled={disabled} onClick={onReprepare}>
      <Icon name="refresh" />{t("prep.reprepare")}
    </button>}
  </section>;
}
