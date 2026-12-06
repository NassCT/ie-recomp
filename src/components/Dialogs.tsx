// Fenêtre de confirmation et petit message en bas de l'écran (feuille de route 2.3.e-5).
import { useEffect } from "react";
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

export interface Note { text: string; error?: boolean }

/** Le résultat d'une action (« Sauvegarde importée »), qui disparaît tout seul. */
export function Toast({ note, onDone }: { note: Note; onDone: () => void }) {
  useEffect(() => { const id = setTimeout(onDone, note.error ? 7000 : 3500); return () => clearTimeout(id); }, [note, onDone]);
  return <div className={`toast${note.error ? " error" : ""}`} role="status"><Icon name={note.error ? "info" : "check"} /> {note.text}</div>;
}
