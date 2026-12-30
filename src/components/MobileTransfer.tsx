import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Bar, Sk } from "./ui";
import { cartridgeTitle } from "../lib/cartridges";
import { errorText } from "../lib/errors";
import { useModalClose } from "../lib/nav";
import { useDialogFocus } from "./Dialogs";
import { gameOfCode } from "../data/source";
import type { useMobileTransfer } from "../app/useMobileTransfer";

type Transfer = ReturnType<typeof useMobileTransfer>;

/** The native camera scanner and document picker do the actual work. The UI never
 *  asks for a network address, a password, or a cartridge outside that workflow. */
export function MobileTransfer({ transfer, disabled }: { transfer: Transfer; disabled: boolean }) {
  const { t } = useTranslation();
  const { active, result } = transfer;
  const focus = useRef<HTMLDivElement>(null);
  useDialogFocus(focus, !!active, { initialFocus: focus, returnFocus: () => {
    // The form is replaced by this overlay during native work. Return to the
    // corresponding newly mounted action rather than a detached old button.
    return document.querySelectorAll<HTMLButtonElement>(".mobile-transfer .transfer-action:not(:disabled)")[active?.scan ? 0 : 1] ?? null;
  } });
  useModalClose(() => { void transfer.cancel(); }, !!active);
  if (!transfer.available) return null;
  const titleOf = (code: string) => {
    const g = gameOfCode(code);
    return g ? cartridgeTitle(g, "short", t) : code;
  };
  if (active) return <>
    <div className="veil transfer-veil" />
    <div className="modal confirm transfer-modal" role="dialog" aria-modal="true" aria-label={t("mobileTransfer.title")} tabIndex={-1} ref={focus}>
      <div className="hd"><h2>{t("mobileTransfer.title")}</h2></div>
      <div className="bd">
        <div className="transfer-progress">
          <div role="status" aria-live="polite">
            <b>{active.progress ? t(`mobileTransfer.${active.progress.phase}`) : t(active.scan ? "mobileTransfer.scanWait" : "mobileTransfer.fileWait")}</b>
            {active.progress?.gameCode && <small>{titleOf(active.progress.gameCode)}</small>}
          </div>
          {active.progress && active.progress.phase !== "connect" && (active.progress.phase !== "install" || !!active.progress.gameCode || active.progress.percent > 0) && <div className="transfer-meter" role="progressbar"
            aria-label={t(`mobileTransfer.${active.progress.phase}`)} aria-valuemin={0} aria-valuemax={100} aria-valuenow={active.progress.percent}>
            <Bar value={active.progress.percent / 100} /><b>{active.progress.percent} %</b>
          </div>}
          {active.cancelError !== null && <p role="alert" className="transfer-error">{active.cancelError ? errorText(active.cancelError, t) : t("mobileTransfer.cancelFailed")}</p>}
          <Sk disabled={active.cancelling} onClick={() => void transfer.cancel()}>{t(active.cancelling ? "prep.cancelling" : "app.cancel")}</Sk>
        </div>
      </div>
    </div>
  </>;
  return <section className="mobile-transfer" aria-label={t("mobileTransfer.title")}>
    <header className="transfer-heading"><span className="transfer-badge"><Icon name="phone" /></span><div><h2>{t("mobileTransfer.title")}</h2><p>{t("mobileTransfer.detail")}</p></div></header>
    <div className="transfer-actions">
      <button type="button" className="transfer-action" disabled={disabled} onClick={() => void transfer.begin(true)}>
        <Icon name="target" /><span><b>{t("mobileTransfer.scan")}</b><small>{t("mobileTransfer.scanDetail")}</small></span><LineIcon name="chev" />
      </button>
      <button type="button" className="transfer-action" disabled={disabled} onClick={() => void transfer.begin(false)}>
        <Icon name="import" /><span><b>{t("mobileTransfer.import")}</b><small>{t("mobileTransfer.importDetail")}</small></span><LineIcon name="chev" />
      </button>
    </div>
    {result && <div className={`transfer-result${result.errors.length ? " failed" : ""}`} role="status" aria-live="polite">
      <div className="transfer-result-title">
        <Icon name={result.errors.length ? "info" : result.installed.length ? "check" : "info"} />
        <b>{t(result.errors.length ? "mobileTransfer.errors" : result.installed.length ? "mobileTransfer.done" : result.cancelled ? "mobileTransfer.cancelled" : "mobileTransfer.noGames")}</b>
        <button type="button" className="transfer-dismiss" aria-label={t("app.close")} onClick={transfer.dismiss}><LineIcon name="x" /></button>
      </div>
      {result.cancelled && (result.errors.length > 0 || result.installed.length > 0) && <p>{t("mobileTransfer.cancelled")}</p>}
      {result.installed.length > 0 && <ul>{result.installed.map((code) => <li key={code}>{titleOf(code)}</li>)}</ul>}
      {result.errors.length > 0 && <ul className="transfer-error">{result.errors.map((error, i) => <li key={i}>{errorText(error, t)}</li>)}</ul>}
    </div>}
  </section>;
}
