import { useTranslation } from "react-i18next";
import { Empty, Sk } from "./ui";
import { MobileCartridgeAction, type MobileCartridgeLink } from "./MobileCartridge";
import type { TableToolState } from "../lib/randomizer";

/** Neither a prepared module nor a linked cartridge asserts table support.
 * If the actual source is missing, use the existing exact-edition picker. */
export function TableToolsNotice({ state, link, onPrepare, randomizer = false }: { state: TableToolState; link?: MobileCartridgeLink; onPrepare?: () => void; randomizer?: boolean }) {
  const { t } = useTranslation();
  if (state === "ready") return null;
  if (state === "checking") return <p className="opt-note" role="status">{t("prep.checkingText")}</p>;
  if (state === "unsupported") return <Empty icon="lock" title={t(randomizer ? "randomizer.title" : "editor.unavailable")} text={t("editor.tableUnsupported")} />;
  if (state === "needsGame") return <Empty icon="cart" title={t(randomizer ? "randomizer.title" : "editor.unavailable")} text={t("errors.editor.noCartridge")} action={onPrepare && <Sk icon="home" size="lg" onClick={onPrepare}>{t("tabs.home")}</Sk>} />;
  return <section className="table-tools-notice" role="region" aria-label={t("mobileCartridge.forToolsTitle")}>
    <Empty icon="cart" title={t("mobileCartridge.forToolsTitle")} text={t(link ? "mobileCartridge.forToolsText" : "errors.editor.noCartridge")} />
    {link ? <MobileCartridgeAction {...link} /> : onPrepare && <Sk icon="home" size="lg" onClick={onPrepare}>{t("tabs.home")}</Sk>}
  </section>;
}
