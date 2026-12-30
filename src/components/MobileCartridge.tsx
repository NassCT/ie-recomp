import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { is3ds, cartridgeTitle } from "../lib/cartridges";
import { useModalClose } from "../lib/nav";
import { useDialogFocus } from "./Dialogs";
import type { Game } from "../data/types";

export type MobileCartridgeLink = { game: Game; busy: boolean; disabled: boolean; onLink: () => void };

/** A game module may already be installed without the actual cartridge. Let the
 *  user explicitly associate the selected edition for its local art and data. */
export function MobileCartridgeAction({ game, busy, disabled, onLink }: MobileCartridgeLink) {
  const { t } = useTranslation();
  return <button type="button" className="mobile-cartridge-link" aria-busy={busy} disabled={disabled || busy} onClick={onLink}>
    <Icon name="cart" />
    <span><b>{t(game.cartridgeLinked === true ? "mobileCartridge.relink" : "mobileCartridge.link")}</b>
      <small>{t(is3ds(game) ? "mobileCartridge.detailLarge" : "mobileCartridge.detail", { game: cartridgeTitle(game, "short", t) })}</small>
    </span>
    <LineIcon name="chev" />
  </button>;
}

/** Document picking/copying is a native operation without a progress counter.
 *  Do not invent a percentage or an unsupported cancel command. */
export function MobileCartridgeBusy() {
  const { t } = useTranslation();
  const focus = useRef<HTMLDivElement>(null);
  useDialogFocus(focus, true, { initialFocus: focus });
  useModalClose(() => {}); // The document picker's own Back action can cancel it.
  return <>
    <div className="veil transfer-veil" />
    <div className="modal confirm transfer-modal" role="dialog" aria-modal="true" aria-label={t("mobileCartridge.busy")} tabIndex={-1} ref={focus}>
      <div className="hd"><h2>{t("mobileCartridge.busy")}</h2></div>
      <div className="bd"><div className="cartridge-link-status" role="status" aria-live="polite">
        <Icon name="cart" />{t("mobileCartridge.wait")}
      </div></div>
    </div>
  </>;
}
