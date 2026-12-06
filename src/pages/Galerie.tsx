import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../components/ui";
import { Art } from "../lib/art";
import { ago } from "../lib/format";
import type { Shot } from "../data/types";

export function Galerie({ shots, saveName }: { shots: Shot[]; saveName: string }) {
  const { t, i18n } = useTranslation();
  const [sel, setSel] = useState(shots[0]?.id);
  const time = (iso: string) => `${ago(t, iso, i18n.language)} · ${new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }).format(new Date(iso))}`;
  return (
    <>
      <div className="ttl"><h1>{t("galerie.titre")}</h1><span>{t("galerie.compte", { count: shots.length })}</span></div>
      <div className="tools"><Sk size="sm" on>{t("galerie.toutes")}</Sk><Sk size="sm">{saveName}</Sk><Sk size="sm" icon="folder">{t("galerie.dossier")}</Sk></div>
      <div className="page gallery">
        {shots.map((s) => (
          <Art key={s.id} id={s.art} className={`shot${s.id === sel ? " on" : ""}`} role="button" tabIndex={0} onClick={() => setSel(s.id)}><span>{time(s.taken)}</span></Art>
        ))}
      </div>
    </>
  );
}
