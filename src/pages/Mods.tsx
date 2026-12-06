import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Toggle } from "../components/ui";
import { Icon } from "../icons/Icon";
import { openFolder } from "../data/source";
import type { Mod } from "../data/types";

export function Mods({ mods, onToggle }: { mods: Mod[]; onToggle: (id: string, on: boolean) => void }) {
  const { t } = useTranslation();
  const [sel, setSel] = useState(mods[0]?.id);
  const m = mods.find((x) => x.id === sel) ?? mods[0];
  // Un exemple porte des clés de traduction ; un vrai mod, le texte de son mod.ini.
  const txt = (x: Mod, v: string) => (x.example ? t(v) : v);
  const base = m?.example ? m.name.replace(/\.nom$/, "") : "";
  const warn = base ? t(`${base}.avert`) : "";
  const long = m && (base ? t(`${base}.long`) : m.description);
  return (
    <>
      <div className="ttl"><h1>{t("mods.titre")}</h1><span>{t("mods.installes", { count: mods.length })} · {t("mods.actifs", { count: mods.filter((x) => x.enabled).length })}</span></div>
      <div className="tools"><Sk size="sm" icon="folder" onClick={() => openFolder("mods")}>{t("mods.dossier")}</Sk><Sk size="sm" icon="import">{t("mods.installer")}</Sk></div>
      {!m ? (
        <div className="page empty"><div className="vp"><div className="vt">{t("vide.modsTitre")}</div><p>{t("vide.mods")}</p></div></div>
      ) : (
      <div className="page split">
        <div className="list">
          {mods.map((x) => (
            <button key={x.id} className={`row mod-row${x.id === m.id ? " selected" : ""}`} onClick={() => setSel(x.id)}>
              <i className="mod-ic"><Icon name="mods" /></i>
              <div><b>{txt(x, x.name)}{x.hasUpdate && <i className="badge">{t("mods.maj").toUpperCase()}</i>}</b><small>{txt(x, x.description)}</small></div>
              <span className="ver">{x.version && `v${x.version}`}</span>
              <Toggle on={x.enabled} onChange={(v) => onToggle(x.id, v)} />
            </button>
          ))}
          <button className="drop"><Icon name="import" /> {t("mods.glisser")}</button>
          <div className="tip"><Icon name="lock" /> {t("mods.cartouche")}</div>
        </div>
        <div className="vp mod-detail">
          <div className="by">{m.enabled ? t("mods.etatActif") : t("mods.etatInactif")}</div>
          <h2>{txt(m, m.name)}</h2>
          {long && <p>{long}</p>}
          <div className="kv">
            {m.author && <><span>{t("mods.auteur")}</span><b>{m.author}</b></>}
            {m.version && <><span>{t("mods.version")}</span><b>{m.hasUpdate === false || m.example ? t("mods.aJour", { version: m.version }) : m.version}</b></>}
            <span>{t("mods.compatible")}</span><b>{t("jeux.feu")} · FR</b>
          </div>
          {warn && <div className="warn"><Icon name="bolt" /> {warn}</div>}
          <div className="actions">
            <Sk size="lg" on={m.enabled} onClick={() => onToggle(m.id, !m.enabled)}><Toggle mini on={m.enabled} /> {m.enabled ? t("mods.active") : t("mods.desactive")}</Sk>
            <Sk size="lg" icon="sliders">{t("mods.options")}</Sk>
            <Sk size="lg" red icon="trash">{t("mods.desinstaller")}</Sk>
          </div>
        </div>
      </div>
      )}
    </>
  );
}
