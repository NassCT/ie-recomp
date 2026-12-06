import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Art } from "../lib/art";
import { win } from "../lib/backend";
import type { Game } from "../data/types";

type Props = {
  game: Game; langName: string; menu: string | null; hasUpdate: boolean; music: boolean;
  onMenu: (m: "game" | "lang") => void; onUpdate: () => void; onMusic: () => void;
};

/** Barre du haut : nom, jeu, recherche, mise à jour, musique, langue, fenêtre. */
export function TitleBar({ game, langName, menu, hasUpdate, music, onMenu, onUpdate, onMusic }: Props) {
  const { t } = useTranslation();
  return (
    <div className="tbar" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>IE2 <span>RECOMP</span></div>
      <button className={`sk gsel${menu === "game" ? " on" : ""}`} onClick={() => onMenu("game")}>
        <Art id={game.art} className="thumb" /><small>{t("app.jeu").toUpperCase()}</small>
        {t(game.nameKey)} · {game.region} <LineIcon name="down" />
      </button>
      <button className="sk search"><LineIcon name="search" /> {t("app.rechercher")}<i className="key">Ctrl K</i></button>
      <button className={`sk icb${hasUpdate ? " has-update" : ""}`} title={t("app.miseAJour")} onClick={onUpdate}><Icon name="refresh" /></button>
      <button className={`sk icb${music ? "" : " muted"}`} title={t("app.musique")} aria-pressed={music} onClick={onMusic}><Icon name="music" /></button>
      <button className={`sk gsel${menu === "lang" ? " on" : ""}`} style={{ padding: "0 12px" }} onClick={() => onMenu("lang")}>
        <Icon name="globe" /><small>{t("app.langue").toUpperCase()}</small>{langName} <LineIcon name="down" />
      </button>
      <div className="wc">
        <button title={t("app.reduire")} onClick={win.minimize}><LineIcon name="min" /></button>
        <button title={t("app.agrandir")} onClick={win.toggleMaximize}><LineIcon name="max" /></button>
        <button className="close" title={t("app.fermer")} onClick={win.close}><LineIcon name="x" /></button>
      </div>
    </div>
  );
}
