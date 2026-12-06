import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Act, Sk } from "./ui";

/** Fenêtre Nouveautés : la version prête, ses ajouts et corrections. */
export function News({ version, onClose }: { version: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="vp modal" role="dialog" aria-modal="true">
      <div className="hd"><h2>{t("nouveautes.titre")}</h2><span>{t("nouveautes.prete", { version })}</span>
        <button className="sk icb" title={t("app.fermer")} onClick={onClose}><LineIcon name="x" /></button></div>
      <div className="bd">
        <h3>{t("nouveautes.ajouts")}</h3>
        <ul><li>{t("nouveautes.a1")}</li><li>{t("nouveautes.a2")}</li><li>{t("nouveautes.a3")}</li></ul>
        <h3>{t("nouveautes.corrections")}</h3>
        <ul><li>{t("nouveautes.c1")}</li><li>{t("nouveautes.c2")}</li></ul>
      </div>
      <div className="ft">
        <Act compact icon="refresh" label={t("nouveautes.maj")} />
        <Sk size="lg" onClick={onClose}>{t("nouveautes.plusTard")}</Sk>
        <Sk size="lg" className="push"><Icon name="news" /> {t("nouveautes.toutes")}</Sk>
      </div>
    </div>
  );
}
