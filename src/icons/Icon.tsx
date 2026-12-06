import { filled, line, play } from "./paths";

export type FilledName = keyof typeof filled;
export type LineName = keyof typeof line;

/** Icône pleine à deux tons, inclinée comme la police (voir la règle du design). */
export function Icon({ name, className = "" }: { name: FilledName; className?: string }) {
  return (
    <svg className={`ic ${className}`} viewBox="0 0 24 24" aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: filled[name] }} />
  );
}

/** Icône fine, pour les petits contrôles (fenêtre, flèches, recherche). */
export function LineIcon({ name, className = "" }: { name: LineName; className?: string }) {
  return (
    <svg className={`ic ic-line ${className}`} viewBox="0 0 24 24" aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: line[name] }} />
  );
}

/** Le triangle « lecture » classique, incliné. */
export function PlayIcon() {
  return <svg className="ic" viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: play }} />;
}
