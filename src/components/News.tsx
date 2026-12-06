// Mises à jour (feuille de route 2.3.c) : la fenêtre Nouveautés (versions prêtes, leurs notes,
// Mettre à jour), le jeton GitHub et la barre d'une mise à jour en cours.
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Icon, LineIcon } from "../icons/Icon";
import { Act, Bar, Sk } from "./ui";
import { newer, type UpdateStatus, type Versions } from "../data/source";
import { notesOf, type Running } from "../lib/updates";

/** Le jeton GitHub en lecture seule, collé une fois (rangé dans le coffre du système). */
export function TokenForm({ onSave }: { onSave: (t: string) => Promise<unknown> }) {
  const { t } = useTranslation();
  const [v, setV] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const save = () => {
    setBusy(true);
    setError(null);
    onSave(v.trim()).catch((e) => setError(String(e).replace(/^Error: /, ""))).finally(() => setBusy(false));
  };
  return (
    <form className="token" onSubmit={(e) => { e.preventDefault(); if (v.trim() && !busy) save(); }}>
      <div className="token-row">
        <input className="field" type="password" autoComplete="off" spellCheck={false} value={v} placeholder="github_pat_…" onChange={(e) => setV(e.target.value)} />
        <Sk size="lg" on type="submit">{busy ? t("maj.verification") : t("app.valider")}</Sk>
      </div>
      {error && <p className="token-err">{error.charAt(0).toUpperCase() + error.slice(1)}</p>}
      <p className="token-help">{t("maj.jetonAide")}</p>
    </form>
  );
}

/** Une mise à jour en cours : son étape et sa barre. */
export function UpdateProgress({ running }: { running: Running }) {
  const { t } = useTranslation();
  const s = running.step;
  const value = !s ? 0 : s.step === "telecharger" ? Math.max(0, s.progress) : s.step === "installer" ? 1 : 0;
  return (
    <div className="upd-run">
      <div className="prep-total"><Bar value={value} /><em>{Math.round(value * 100)} %</em></div>
      <small>{t(`maj.cible.${running.target}`)} · {t(`maj.etape.${s?.step ?? "chercher"}`)}</small>
    </div>
  );
}

function Notes({ title, v }: { title: string; v: Versions }) {
  const { t } = useTranslation();
  const sections = notesOf(v.notes);
  return (
    <section className="upd-part">
      <h3>{title} <em>{v.current ?? "—"} <LineIcon name="chev" /> {v.latest}</em></h3>
      {sections.length ? sections.map((s, i) => (
        <div key={i}>{s.title && <h4>{s.title}</h4>}<ul>{s.items.map((it, j) => <li key={j}>{it}</li>)}</ul></div>
      )) : <p>{t("maj.sansNotes")}</p>}
    </section>
  );
}

type Props = {
  status: UpdateStatus | null; checking: boolean; running: Running | null; error: string | null;
  onUpdate: () => void; onCheck: () => void; onToken: (t: string) => Promise<unknown>; onClose: () => void;
};

/** La fenêtre Nouveautés : ce qui est prêt et Mettre à jour ; sans jeton, le jeton d'abord. */
export function News({ status, checking, running, error, onUpdate, onCheck, onToken, onClose }: Props) {
  const { t } = useTranslation();
  const kit = status && newer(status.kit), launcher = status && newer(status.launcher);
  const version = launcher ? status!.launcher.latest : kit ? status!.kit.latest : null;
  return (
    <div className="vp modal news-modal" role="dialog" aria-modal="true">
      <div className="hd"><h2>{t("nouveautes.titre")}</h2>{version && <span>{t("nouveautes.prete", { version })}</span>}
        <button className="sk icb" title={t("app.fermer")} onClick={onClose}><LineIcon name="x" /></button></div>
      <div className="bd">
        {!status ? <p>{t("maj.verificationEnCours")}</p>
          : !status.token ? <><p>{t("maj.jetonTexte")}</p><TokenForm onSave={onToken} /></>
          : <>
            {status.error && <p className="token-err">{status.error.charAt(0).toUpperCase() + status.error.slice(1)}</p>}
            {kit && <Notes title={t("maj.cible.kit")} v={status.kit} />}
            {launcher && <Notes title={t("maj.cible.launcher")} v={status.launcher} />}
            {!kit && !launcher && !status.error && (
              <div className="upd-ok"><Icon name="check" /><div><b>{t("maj.aJour")}</b>
                <p>{t("maj.versions", { launcher: status.launcher.current ?? "—", kit: status.kit.current ?? "—" })}</p></div></div>
            )}
            {running && <UpdateProgress running={running} />}
            {error && <p className="token-err">{error.charAt(0).toUpperCase() + error.slice(1)}</p>}
          </>}
      </div>
      <div className="ft">
        {status?.token && (kit || launcher)
          ? <Act compact icon="refresh" busy={!!running} label={t(running ? "maj.enCours" : "nouveautes.maj")} onClick={onUpdate} />
          : status?.token && <Sk size="lg" icon="refresh" onClick={onCheck}>{t(checking ? "maj.verification" : "maj.verifier")}</Sk>}
        <Sk size="lg" onClick={onClose}>{t(kit || launcher ? "nouveautes.plusTard" : "app.fermer")}</Sk>
      </div>
    </div>
  );
}
