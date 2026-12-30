import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { GameThumb } from "../lib/art";
import { Tag } from "./ui";
import { cartridgeLabel, editionName, family, isPreview } from "../lib/cartridges";
import { cartridgeLanguages } from "../lib/format";
import type { Game } from "../data/types";

/** The game every page is about, in the title bar, and the way to another one (GameMenu). */
export function GameButton({ game, noGame = false, inventoryUnknown = false, locked = false, open, onClick }: {
  game: Game;
  /** No cartridge given yet: "No game yet" instead of the version picked by default. */
  noGame?: boolean; inventoryUnknown?: boolean; locked?: boolean;
  open: boolean; onClick: () => void;
}) {
  const { t } = useTranslation();
  const regionTitle = [t(`regions.${game.region}`, { defaultValue: game.region }), cartridgeLanguages(game.languages)].filter(Boolean).join(" · ");
  const name = editionName(t, game);
  const series = t(`games.family.${family(game)}`, { defaultValue: "" });
  const sub = series !== name && series;
  const preview = isPreview(game);
  const tip = inventoryUnknown ? t("games.inventoryUnknown") : noGame ? t("games.none") : [sub, name, regionTitle, preview ? t("games.preview") : ""].filter(Boolean).join(" · ");
  return (
    <button className={`sk gsel${open ? " on" : ""}${!noGame && sub ? " has-sub" : ""}`} title={tip} aria-expanded={open} disabled={inventoryUnknown || locked} aria-label={inventoryUnknown ? (noGame ? tip : `${name} · ${tip}`) : undefined} onClick={onClick}>
      {noGame ? <><i className="thumb none"><Icon name="cart" /></i>{t(inventoryUnknown ? "games.inventoryUnknown" : "games.none")} <LineIcon name="down" /></>
        : <><GameThumb game={game} className="thumb" />
          <span className="gsel-tx"><span className="gsel-main">{name}</span>{sub && <span className="gsel-sub">{sub}</span>}</span>
          <span className="gm-lang">{cartridgeLabel(game)}</span>
          {inventoryUnknown && <Tag tone="warn">{t("games.inventoryUnknownShort")}</Tag>}
          {preview && !inventoryUnknown && <Tag tone="preview" title={t("games.previewHint")}>{t("games.preview")}</Tag>}
          <LineIcon name="down" /></>}
    </button>
  );
}
