import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";

export type Hint = "A" | "B" | "X" | "Y" | "LR" | "UD" | "K";
const glyph: Record<Hint, ReactNode> = {
  A: <i className="glyph">A</i>, B: <i className="glyph b">B</i>, X: <i className="glyph x">X</i>, Y: <i className="glyph y">Y</i>,
  LR: <><i className="glyph sh">LB</i><i className="glyph sh">RB</i></>, UD: <><i className="key">↑</i><i className="key">↓</i></>, K: <i className="key">Ctrl K</i>,
};

/** Ligne d'aide : les touches utiles sur la page, et la version prête à installer. */
export function Footer({ hints, update, onNews }: { hints: [Hint, string][]; update?: string; onNews: () => void }) {
  const { t } = useTranslation();
  return (
    <footer className="foot">
      {hints.map(([k, label]) => <span key={label}>{glyph[k]} {t(label)}</span>)}
      {update && <button className="news" onClick={onNews}><span><Icon name="refresh" /> {t("aide.versionPrete", { version: update })} <LineIcon name="chev" /></span></button>}
    </footer>
  );
}
