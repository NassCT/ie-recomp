import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { GameThumb } from "../lib/art";
import { Region, Tag } from "./ui";
import { cartridgeSubtitle, cartridgeTitle, isPreview } from "../lib/cartridges";
import { cartridgeLanguages, cartridgeLanguagesCompact } from "../lib/format";
import type { Game } from "../data/types";

/** The cartridge the page is about, and the way to another one; the home page has its games instead (GameTiles). */
export function GameButton({ game, noGame = false, open, onClick }: {
  game: Game;
  /** No cartridge given yet: "No game yet" instead of the version picked by default. */
  noGame?: boolean;
  open: boolean; onClick: () => void;
}) {
  const { t } = useTranslation();
  const regionTitle = [t(`regions.${game.region}`, { defaultValue: game.region }), cartridgeLanguages(game.languages)].filter(Boolean).join(" · ");
  const sub = cartridgeSubtitle(t, game);
  const preview = isPreview(game);
  const tip = noGame ? t("games.none") : [cartridgeTitle(game, "full", t), sub, regionTitle, preview ? t("games.preview") : ""].filter(Boolean).join(" · ");
  return (
    <div className="nav gamebar">
      <button className={`sk gsel${open ? " on" : ""}${!noGame && sub ? " has-sub" : ""}`} title={tip} aria-expanded={open} onClick={onClick}>
        {noGame ? <><i className="thumb none"><Icon name="cart" /></i>{t("games.none")} <LineIcon name="down" /></>
          : <><GameThumb game={game} className="thumb" />
            <span className="gsel-tx"><span className="gsel-main">{cartridgeTitle(game, "short", t)}</span>{sub && <span className="gsel-sub">{sub}</span>}</span>
            <Region code={game.region} title={regionTitle} lang={cartridgeLanguagesCompact(game.languages)} />
            {preview && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
            <LineIcon name="down" /></>}
      </button>
    </div>
  );
}
