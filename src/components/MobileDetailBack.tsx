import { useTranslation } from "react-i18next";
import { LineIcon } from "../icons/Icon";
import { revealMobile } from "../lib/mobile";

/** A stacked list/detail view needs a way back to its list without swiping
 *  through the entire detail or leaving the page. Not shown in desktop layout. */
export function MobileDetailBack({ target }: { target: string }) {
  const { t } = useTranslation();
  return <button className="mobile-detail-back" type="button" onClick={() => revealMobile(target, true)}>
    <LineIcon name="chev" />{t("mobileFiles.backToList")}
  </button>;
}
