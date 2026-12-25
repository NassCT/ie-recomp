// A mod given to the wrong game: its name, the games it is made for, the game open, and what to do.
import { useTranslation } from "react-i18next";
import type { Game } from "../data/types";
import { Icon } from "../icons/Icon";
import { cartridgeSubtitle, cartridgeTitle, codesOf, family, madeFor, modTarget, type AddFor } from "../lib/cartridges";
import { cartridgeLanguages } from "../lib/format";
import { Confirm } from "./Dialogs";
import { Region } from "./ui";

/** The parameters of the error `mods.otherGame` (src-tauri/src/mods.rs), and the file given. */
export interface OtherGame { path: string; name: string; game: string; fits: string; current: string }

export function OtherGameMod({ mod, games, onAdd, onCartridge, onClose }: {
  mod: OtherGame; games: Game[];
  /** Opens that version and adds the mod to it. */
  onAdd: (g: Game) => void;
  onCartridge: (what: AddFor) => void; onClose: () => void;
}) {
  const { t } = useTranslation();
  const codes = codesOf(mod.game), fits = codesOf(mod.fits);
  const { all, versions } = madeFor(games, codes);
  const target = modTarget(games, codes, fits);
  const wanted = target ?? games.find((g) => fits.includes(g.id) && g.supported !== false);
  const open = games.find((g) => g.id === mod.current);
  const line = (g: Game) => {
    const sub = cartridgeSubtitle(t, g);
    return (
      <li key={g.id}><b>{cartridgeTitle(g, "full", t)}{sub && <small> {sub}</small>}</b>
        <Region code={g.region} title={t(`regions.${g.region}`, { defaultValue: g.region })} lang={cartridgeLanguages(g.languages)} /></li>
    );
  };
  return (
    <Confirm title={t("mods.otherGame.title")} onCancel={onClose} cancel={wanted ? undefined : t("app.close")}
      ok={target ? t("mods.otherGame.add") : wanted ? t("cartridges.add") : undefined}
      onOk={() => (target ? onAdd(target) : onCartridge({ family: wanted && family(wanted) }))}>
      <div className="wrong-game">
        <p className="wrong-why"><Icon name="info" /><span>{t("mods.otherGame.text", { name: mod.name })}</span></p>
        <h3>{t("mods.otherGame.madeFor")}</h3>
        <ul>
          {all.map((f) => <li key={f}><b>{t("mods.otherGame.allOf", { game: t(`games.family.${f}`, { defaultValue: f }) })}</b></li>)}
          {versions.map(line)}
          {!all.length && !versions.length && <li><b>{t("mods.otherGame.unknown")}</b></li>}
        </ul>
        {open && <><h3>{t("mods.otherGame.opened")}</h3><ul>{line(open)}</ul></>}
        <p>{target ? t("mods.otherGame.canAdd", { game: `${cartridgeTitle(target, "full", t)} (${target.region})` }) : t(wanted ? "mods.otherGame.needCartridge" : "mods.otherGame.noVersion")}</p>
      </div>
    </Confirm>
  );
}
