// Fenêtre de confirmation et petit message en bas de l'écran (feuille de route 2.3.e-5).
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import { Icon } from "../icons/Icon";

/** Demande confirmation avant une action qu'on ne peut pas annuler d'un clic (supprimer…). */
export function Confirm({ title, text, ok, danger, onOk, onCancel }: {
  title: string; text: string; ok: string; danger?: boolean; onOk: () => void; onCancel: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="vp modal confirm" role="alertdialog" aria-modal="true">
      <div className="hd"><h2>{title}</h2></div>
      <div className="bd"><p>{text}</p></div>
      <div className="ft">
        <Sk size="lg" red={danger} icon={danger ? "trash" : undefined} onClick={onOk}>{ok}</Sk>
        <Sk size="lg" onClick={onCancel}>{t("app.annuler")}</Sk>
      </div>
    </div>
  );
}

/** Demande un texte (renommer…) ; Entrée valide, Échap annule. */
export function Prompt({ title, text, value, placeholder, onOk, onCancel }: {
  title: string; text: string; value: string; placeholder: string; onOk: (v: string) => void; onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [v, setV] = useState(value);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => { input.current?.select(); }, []);
  return (
    <form className="vp modal confirm" role="dialog" aria-modal="true" onSubmit={(e) => { e.preventDefault(); onOk(v); }}>
      <div className="hd"><h2>{title}</h2></div>
      <div className="bd">
        <input ref={input} className="field" value={v} maxLength={40} placeholder={placeholder} onChange={(e) => setV(e.target.value)} />
        <p>{text}</p>
      </div>
      <div className="ft">
        <Sk size="lg" on type="submit">{t("app.valider")}</Sk>
        <Sk size="lg" onClick={onCancel}>{t("app.annuler")}</Sk>
      </div>
    </form>
  );
}

export interface Note { text: string; error?: boolean }

/** Le résultat d'une action (« Sauvegarde importée »), qui disparaît tout seul. */
export function Toast({ note, onDone }: { note: Note; onDone: () => void }) {
  useEffect(() => { const id = setTimeout(onDone, note.error ? 7000 : 3500); return () => clearTimeout(id); }, [note, onDone]);
  return <div className={`toast${note.error ? " error" : ""}`} role="status"><Icon name={note.error ? "info" : "check"} /> {note.text}</div>;
}
