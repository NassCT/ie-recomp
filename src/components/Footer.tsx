import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Glyph, type Button } from "../icons/Glyph";
import { openLink } from "../data/source";
import { useUnder } from "./Menus";
import { inTauri } from "../lib/backend";
import { usePadStyle } from "../lib/pad";
import { Tag } from "./ui";

export type Hint = Button;

/** Help line: the useful keys on the page, then the version ready to install, the website, Discord and the bug report. */
export function Footer({ hints, update, onNews, onReport, support, onClose }: { hints: [Hint, string][]; update?: string; onNews: () => void; onReport: () => void; support?: boolean; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const style = usePadStyle();
  const at = useUnder(".support-button", "right", 300);
  const links = (mobile = false) => <>
    {update && <button className="news" onClick={onNews}><Icon name="refresh" /> {t("hints.versionReady", { version: update })} <LineIcon name="chev" /></button>}
    <button title={t("app.site")} onClick={() => { if (mobile) onClose(); openLink("site", i18n.language).catch(() => {}); }}><Icon name="site" /> <span>{t("app.site")}</span></button>
    <button title={t("app.discord")} onClick={() => { if (mobile) onClose(); openLink("discord").catch(() => {}); }}><Icon name="discord" /> <span>Discord</span></button>
    <button title={t("report.title")} onClick={onReport}><Icon name="bug" /> <span>{t("report.short")}</span></button>
  </>;
  return (
    <>
      <footer className="foot">
        {hints.map(([k, label]) => <span key={label}><Glyph b={k} style={style} /> {t(label)}</span>)}
        {!inTauri && <span className="foot-preview"><Tag tone="warn">{t("app.preview")}</Tag></span>}
        <div className="foot-end">{links()}</div>
      </footer>
      {support && <div className="menu mobile-support" style={at} role="region" aria-label={t("saves.more")}>
        <div className="vt">{t("saves.more")}</div>
        <div className="support-actions">{links(true)}</div>
      </div>}
    </>
  );
}
