// Mises à jour (feuille de route 2.3.c) : la fenêtre Nouveautés (versions prêtes, leurs notes,
// Mettre à jour) et la barre d'une mise à jour en cours.
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Act, Bar, Sk } from "./ui";
import { newer, type UpdateStatus, type Versions } from "../data/source";
import { notesOf, type Running } from "../lib/updates";

/** Une mise à jour en cours : son étape et sa barre. */
export function UpdateProgress({ running }: { running: Running }) {
  const { t } = useTranslation();
  const s = running.step;
  const value = !s ? 0 : s.step === "download" ? Math.max(0, s.progress) : s.step === "install" ? 1 : 0;
  return (
    <div className="upd-run">
      <div className="prep-total"><Bar value={value} /><em>{Math.round(value * 100)} %</em></div>
      <small>{t(`update.target.${running.target}`)} · {t(`update.step.${s?.step ?? "check"}`)}</small>
    </div>
  );
}

/** The notes of a version: the coming one (current → latest), or, when up to date, the one installed. */
function Notes({ title, v }: { title: string; v: Versions }) {
  const { t } = useTranslation();
  const sections = notesOf(v.notes);
  const upToDate = v.current && v.current === v.latest;
  return (
    <section className="upd-part">
      <h3>{title} <em>{upToDate ? v.current : <>{v.current ?? "—"} <LineIcon name="chev" /> {v.latest}</>}</em></h3>
      {sections.length ? sections.map((s, i) => (
        <div key={i}>{s.title && <h4>{s.title}</h4>}<ul>{s.items.map((it, j) => <li key={j}>{it}</li>)}</ul></div>
      )) : <p>{t("update.noNotes")}</p>}
    </section>
  );
}

type Props = {
  status: UpdateStatus | null; checking: boolean; running: Running | null; error: string | null;
  onUpdate: () => void; onCheck: () => void; onClose: () => void;
};

/** La fenêtre Nouveautés : ce qui est prêt et Mettre à jour. */
export function News({ status, checking, running, error, onUpdate, onCheck, onClose }: Props) {
  const { t } = useTranslation();
  const kit = status && newer(status.kit), launcher = status && newer(status.launcher);
  const version = launcher ? status!.launcher.latest : kit ? status!.kit.latest : null;
  return (
    <div className="vp modal news-modal" role="dialog" aria-modal="true">
      <div className="hd"><h2>{t("news.title")}</h2>{version && <span>{t("news.ready", { version })}</span>}
        <button className="sk icb" title={t("app.close")} onClick={onClose}><LineIcon name="x" /></button></div>
      <div className="bd">
        {!status ? <p>{t("update.checkingLong")}</p>
          : <>
            {status.error && <p className="msg-err">{status.error.charAt(0).toUpperCase() + status.error.slice(1)}</p>}
            {kit && <Notes title={t("update.target.kit")} v={status.kit} />}
            {launcher && <Notes title={t("update.target.launcher")} v={status.launcher} />}
            {!kit && !launcher && !status.error && (
              <>
                <div className="upd-ok"><Icon name="check" /><div><b>{t("update.upToDate")}</b>
                  <p>{t("update.versions", { launcher: status.launcher.current ?? "—", kit: status.kit.current ?? "—" })}</p></div></div>
                {/* What the installed versions brought: still readable after updating. */}
                {status.launcher.latest && <Notes title={t("update.inThisVersion", { what: t("update.target.launcher") })} v={status.launcher} />}
                {status.kit.latest && <Notes title={t("update.inThisVersion", { what: t("update.target.kit") })} v={status.kit} />}
              </>
            )}
            {running && <UpdateProgress running={running} />}
            {error && <p className="msg-err">{error.charAt(0).toUpperCase() + error.slice(1)}</p>}
          </>}
      </div>
      <div className="ft">
        {kit || launcher
          ? <Act compact icon="refresh" busy={!!running} label={t(running ? "update.running" : "news.update")} onClick={onUpdate} />
          : <Sk size="lg" icon="refresh" onClick={onCheck}>{t(checking ? "update.checking" : "update.check")}</Sk>}
        <Sk size="lg" onClick={onClose}>{t(kit || launcher ? "news.later" : "app.close")}</Sk>
      </div>
    </div>
  );
}
