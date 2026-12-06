import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Glyph, type Button } from "../icons/Glyph";
import { usePadStyle } from "../lib/pad";

export type Hint = Button;

/** Ligne d'aide : les touches utiles sur la page, et la version prête à installer. */
export function Footer({ hints, update, onNews }: { hints: [Hint, string][]; update?: string; onNews: () => void }) {
  const { t } = useTranslation();
  const style = usePadStyle();
  return (
    <footer className="foot">
      {hints.map(([k, label]) => <span key={label}><Glyph b={k} style={style} /> {t(label)}</span>)}
      {update && <button className="news" onClick={onNews}><span><Icon name="refresh" /> {t("hints.versionReady", { version: update })} <LineIcon name="chev" /></span></button>}
    </footer>
  );
}
