import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Toggle } from "../components/ui";
import { Icon } from "../icons/Icon";
import type { Mod } from "../data/types";

export function Mods({ mods, onToggle }: { mods: Mod[]; onToggle: (id: string, on: boolean) => void }) {
  const { t } = useTranslation();
  const [sel, setSel] = useState(mods[0]?.id);
  const m = mods.find((x) => x.id === sel) ?? mods[0];
  const base = m.nameKey.replace(/\.nom$/, "");
  const warn = t(`${base}.avert`);
  return (
    <>
      <div className="ttl"><h1>{t("mods.titre")}</h1><span>{t("mods.compte", { installes: mods.length, actifs: mods.filter((x) => x.enabled).length })}</span></div>
      <div className="tools"><Sk size="sm" icon="folder">{t("mods.dossier")}</Sk><Sk size="sm" icon="import">{t("mods.installer")}</Sk></div>
      <div className="page split">
        <div className="list">
          {mods.map((x) => (
            <button key={x.id} className={`row mod-row${x.id === m.id ? " selected" : ""}`} onClick={() => setSel(x.id)}>
              <i className="mod-ic"><Icon name="mods" /></i>
              <div><b>{t(x.nameKey)}{x.hasUpdate && <i className="badge">{t("mods.maj").toUpperCase()}</i>}</b><small>{t(x.descKey)}</small></div>
              <span className="ver">v{x.version}</span>
              <Toggle on={x.enabled} onChange={(v) => onToggle(x.id, v)} />
            </button>
          ))}
          <button className="drop"><Icon name="import" /> {t("mods.glisser")}</button>
          <div className="tip"><Icon name="lock" /> {t("mods.cartouche")}</div>
        </div>
        <div className="vp mod-detail">
          <div className="by">{m.enabled ? t("mods.etatActif") : t("mods.etatInactif")}</div>
          <h2>{t(m.nameKey)}</h2>
          <p>{t(`${base}.long`)}</p>
          <div className="kv">
            <span>{t("mods.auteur")}</span><b>{m.author}</b>
            <span>{t("mods.version")}</span><b>{t("mods.aJour", { version: m.version })}</b>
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
    </>
  );
}
