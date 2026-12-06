import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Empty, Sk, Toggle } from "../components/ui";
import { Icon } from "../icons/Icon";
import { openFolder } from "../data/source";
import type { Mod } from "../data/types";

export function Mods({ mods, onToggle }: { mods: Mod[]; onToggle: (id: string, on: boolean) => void }) {
  const { t } = useTranslation();
  const [sel, setSel] = useState(mods[0]?.id);
  const m = mods.find((x) => x.id === sel) ?? mods[0];
  // Un exemple porte des clés de traduction ; un vrai mod, le texte de son mod.ini.
  const txt = (x: Mod, v: string) => (x.example ? t(v) : v);
  const base = m?.example ? m.name.replace(/\.name$/, "") : "";
  const warn = base ? t(`${base}.warning`) : "";
  const long = m && (base ? t(`${base}.long`) : m.description);
  return (
    <>
      <div className="ttl"><h1>{t("mods.title")}</h1><span>{t("mods.installed", { count: mods.length })} · {t("mods.active", { count: mods.filter((x) => x.enabled).length })}</span></div>
      <div className="tools"><Sk size="sm" icon="folder" onClick={() => openFolder("mods")}>{t("mods.folder")}</Sk><Sk size="sm" icon="import">{t("mods.install")}</Sk></div>
      {!m ? (
        <div className="page"><Empty icon="mods" title={t("empty.modsTitle")} text={t("empty.mods")} /></div>
      ) : (
      <div className="page split">
        <div className="list">
          {mods.map((x) => (
            <button key={x.id} className={`row mod-row${x.id === m.id ? " selected" : ""}`} onClick={() => setSel(x.id)}>
              <i className="mod-ic"><Icon name="mods" /></i>
              <div><b>{txt(x, x.name)}{x.hasUpdate && <i className="badge">{t("mods.update").toUpperCase()}</i>}</b><small>{txt(x, x.description)}</small></div>
              <span className="ver">{x.version && `v${x.version}`}</span>
              <Toggle on={x.enabled} onChange={(v) => onToggle(x.id, v)} />
            </button>
          ))}
          <button className="drop"><Icon name="import" /> {t("mods.drop")}</button>
          <div className="tip"><Icon name="lock" /> {t("mods.cartridge")}</div>
        </div>
        <div className="vp mod-detail">
          <div className="by">{m.enabled ? t("mods.stateOn") : t("mods.stateOff")}</div>
          <h2>{txt(m, m.name)}</h2>
          {long && <p>{long}</p>}
          <div className="kv">
            {m.author && <><span>{t("mods.author")}</span><b>{m.author}</b></>}
            {m.version && <><span>{t("mods.version")}</span><b>{m.hasUpdate === false || m.example ? t("mods.upToDate", { version: m.version }) : m.version}</b></>}
            <span>{t("mods.compatible")}</span><b>{t("games.fire")} · FR</b>
          </div>
          {warn && <div className="warn"><Icon name="bolt" /> {warn}</div>}
          <div className="actions">
            <Sk size="lg" on={m.enabled} onClick={() => onToggle(m.id, !m.enabled)}><Toggle mini on={m.enabled} /> {m.enabled ? t("mods.enabled") : t("mods.disabled")}</Sk>
            <Sk size="lg" icon="sliders">{t("mods.options")}</Sk>
            <Sk size="lg" red icon="trash">{t("mods.uninstall")}</Sk>
          </div>
        </div>
      </div>
      )}
    </>
  );
}
