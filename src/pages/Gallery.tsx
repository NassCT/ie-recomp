import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Empty, Sk } from "../components/ui";
import { Art } from "../lib/art";
import { ago } from "../lib/format";
import { openFolder } from "../data/source";
import type { Shot } from "../data/types";

/** Les captures faites en jeu (F12), la plus récente d'abord. Elles ne sont liées à aucune sauvegarde. */
export function Gallery({ shots }: { shots: Shot[] }) {
  const { t, i18n } = useTranslation();
  const [sel, setSel] = useState(shots[0]?.id);
  const time = (iso: string) => `${ago(t, iso, i18n.language)} · ${new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }).format(new Date(iso))}`;
  const label = (s: Shot) => <span>{time(s.taken)}</span>;
  return (
    <>
      <div className="ttl"><h1>{t("gallery.title")}</h1><span>{t("gallery.count", { count: shots.length })}</span></div>
      <div className="tools"><Sk size="sm" icon="folder" onClick={() => openFolder("shots")}>{t("gallery.folder")}</Sk></div>
      {shots.length === 0 ? (
        <div className="page"><Empty icon="image" title={t("empty.shotsTitle")} text={t("empty.shots")} /></div>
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
