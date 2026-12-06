// Briques de base du style : formes inclinées, action orange, barres, interrupteur.
import type { ReactNode } from "react";
import { Icon, PlayIcon, type FilledName } from "../icons/Icon";

type SkProps = {
  children?: ReactNode; icon?: FilledName; on?: boolean; size?: "sm" | "lg"; red?: boolean;
  className?: string; title?: string; type?: "button" | "submit"; onClick?: () => void;
};
/** Bouton ou onglet incliné. `on` = élément choisi (encoche jaune intérieure). */
export function Sk({ children, icon, on, size, red, className = "", title, type = "button", onClick }: SkProps) {
  const cls = ["sk", on && "on", size, red && "red", className].filter(Boolean).join(" ");
  return (
    <button type={type} className={cls} title={title} aria-pressed={on} onClick={onClick}>
      {icon && <Icon name={icon} />}{children}
    </button>
  );
}

/** L'action principale, en orange : Continuer, Jouer, Mettre à jour. */
export function Act({ label, icon, compact, busy, onClick }: { label: string; icon?: FilledName; compact?: boolean; busy?: boolean; onClick?: () => void }) {
  return (
    <button className={`act${compact ? " compact" : ""}${busy ? " busy" : ""}`} disabled={busy} onClick={onClick}>
      <i className="box">{icon ? <Icon name={icon} /> : <PlayIcon />}</i><b>{label}</b>
    </button>
  );
}

/** Les 10 chapitres de l'histoire, en segments inclinés. */
export function Chapters({ done, total = 10 }: { done: number; total?: number }) {
  return (
    <div className="chapters" role="img" aria-label={`${done} / ${total}`}>
      {Array.from({ length: total }, (_, i) => <i key={i} className={i < done ? "done" : ""} />)}
    </div>
  );
}

export function Bar({ value }: { value: number }) {
  return <div className="bar"><i style={{ width: `${Math.round(value * 100)}%` }} /></div>;
}

export function Toggle({ on, mini, onChange }: { on: boolean; mini?: boolean; onChange?: (v: boolean) => void }) {
  return (
    <span role="switch" aria-checked={on} tabIndex={onChange ? 0 : -1} className={`toggle${on ? " on" : ""}${mini ? " mini" : ""}`}
      onClick={(e) => { e.stopPropagation(); onChange?.(!on); }}><i /></span>
  );
}

/** Rien à montrer (aucune sauvegarde, capture, mod…) : un cadre en pointillés, comme la zone où l'on dépose un fichier. */
export function Empty({ icon, title, text, action }: { icon: FilledName; title: string; text: string; action?: ReactNode }) {
  return (
    <div className="empty-card">
      <Icon name={icon} />
      <div className="tx"><b>{title}</b><p>{text}</p></div>
      {action}
    </div>
  );
}
