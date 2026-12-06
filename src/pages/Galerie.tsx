import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../components/ui";
import { Art } from "../lib/art";
import { ago } from "../lib/format";
import { openFolder } from "../data/source";
import type { Shot } from "../data/types";

/** Les captures faites en jeu (F12), la plus récente d'abord. Elles ne sont liées à aucune sauvegarde. */
export function Galerie({ shots }: { shots: Shot[] }) {
  const { t, i18n } = useTranslation();
  const [sel, setSel] = useState(shots[0]?.id);
  const time = (iso: string) => `${ago(t, iso, i18n.language)} · ${new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }).format(new Date(iso))}`;
  const label = (s: Shot) => <span>{time(s.taken)}</span>;
  return (
    <>
      <div className="ttl"><h1>{t("galerie.titre")}</h1><span>{t("galerie.compte", { count: shots.length })}</span></div>
      <div className="tools"><Sk size="sm" icon="folder" onClick={() => openFolder("screenshots")}>{t("galerie.dossier")}</Sk></div>
      {shots.length === 0 ? (
        <div className="page empty"><div className="vp"><div className="vt">{t("vide.capturesTitre")}</div><p>{t("vide.captures")}</p></div></div>
      ) : (
        <div className="page gallery">
          {shots.map((s) => {
            const cls = `shot${s.id === sel ? " on" : ""}`;
            return s.src
              ? <i key={s.id} className={`${cls} real`} role="button" tabIndex={0} onClick={() => setSel(s.id)} style={{ backgroundImage: `url("${s.src}")` }}>{label(s)}</i>
              : <Art key={s.id} id={s.art ?? ""} className={cls} role="button" tabIndex={0} onClick={() => setSel(s.id)}>{label(s)}</Art>;
          })}
        </div>
      )}
    </>
  );
}
