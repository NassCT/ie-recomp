// Fenêtre de confirmation et petit message en bas de l'écran (feuille de route 2.3.e-5).
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import { Icon } from "../icons/Icon";
import type { Backup } from "../data/source";
import { ago, size } from "../lib/format";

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

/** Les copies de sécurité d'une sauvegarde : en remettre une (la sauvegarde actuelle est copiée avant). */
export function Backups({ title, list, onRestore, onClose }: { title: string; list: Backup[] | null; onRestore: (b: Backup) => void; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const when = (b: Backup) => {
    const d = new Date(b.taken);
    return `${ago(t, d.toISOString(), i18n.language)} · ${new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit" }).format(d)}`;
  };
  return (
    <div className="vp modal confirm backups" role="dialog" aria-modal="true">
      <div className="hd"><h2>{title}</h2></div>
      <div className="bd">
        {list === null ? null : list.length === 0 ? <p>{t("copies.aucune")}</p> : (
          <div className="blist">
            {list.map((b, i) => (
              <div key={b.id} className="brow">
                <Icon name="clock" />
                <div className="tx"><b>{when(b)}</b><small>{i === 0 ? `${t("copies.derniere")} · ` : ""}{size(t, b.size, i18n.language)}</small></div>
                <Sk size="sm" icon="refresh" onClick={() => onRestore(b)}>{t("copies.remettre")}</Sk>
              </div>
            ))}
          </div>
        )}
        <p className="hint">{t("copies.explication")}</p>
      </div>
      <div className="ft"><Sk size="lg" onClick={onClose}>{t("app.fermer")}</Sk></div>
    </div>
  );
}

export interface Note { text: string; error?: boolean }

/** Le résultat d'une action (« Sauvegarde importée »), qui disparaît tout seul. */
export function Toast({ note, onDone }: { note: Note; onDone: () => void }) {
  useEffect(() => { const id = setTimeout(onDone, note.error ? 7000 : 3500); return () => clearTimeout(id); }, [note, onDone]);
  return <div className={`toast${note.error ? " error" : ""}`} role="status"><Icon name={note.error ? "info" : "check"} /> {note.text}</div>;
}
