import { useTranslation } from "react-i18next";
import { Act, Chapters, Sk } from "../components/ui";
import { LineIcon } from "../icons/Icon";
import { Art } from "../lib/art";
import { ago, playTime } from "../lib/format";
import type { Save } from "../data/types";

/** Accueil : l'illustration en grand, Continuer, et la seule sauvegarde choisie. */
export function Accueil({ save, count, running, error, menuOpen, onChange, onPlay, onImport }: {
  save: Save; count: number; running: boolean; error: string | null; menuOpen: boolean; onChange: () => void; onPlay: () => void; onImport: () => void;
}) {
  const { t, i18n } = useTranslation();
  const when = ago(t, save.lastPlayed, i18n.language);
  return (
    <>
      <div className="hero">
        <div className="label">{t("accueil.derniere", { quand: when })}</div>
        <div className="logo">IE2 <span>RECOMP</span></div>
        <p>{t("accueil.resume", { joueur: save.player, equipe: save.team, chapitre: save.chapter })}</p>
        <Act label={t(running ? "accueil.enJeu" : "accueil.continuer")} busy={running} onClick={onPlay} />
        {error && <div className="play-error">{t("accueil.erreur", { raison: error })}</div>}
      </div>
      <div className="strip">
        <div className="hsave">
          <Art id={save.art} className="hthumb" />
          <div className="in">
            <div className="lab">{t("accueil.choisie")}</div>
            <b>{t("accueil.carteNom", { joueur: save.player, chapitre: save.chapter })}</b>
            <small>{t("accueil.carteInfo", { equipe: save.team, joueurs: save.members, temps: playTime(t, save.playMinutes), quand: when })}</small>
            <Chapters done={save.chapter} />
          </div>
          <div className="lv">{t("accueil.niveau")}<em>{save.level}</em></div>
        </div>
        <div className="side2">
          {count > 1 && <Sk icon="save" on={menuOpen} onClick={onChange}>{t("accueil.changer", { count })} <LineIcon name="down" /></Sk>}
          <Sk icon="import" onClick={onImport}>{t("accueil.importer")}</Sk>
        </div>
      </div>
    </>
  );
}
