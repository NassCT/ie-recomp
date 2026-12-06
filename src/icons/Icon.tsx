import { filled, line, play } from "./paths";

export type FilledName = keyof typeof filled;
export type LineName = keyof typeof line;

/** Filled two-tone icon, slanted like the font (see the design rule). */
export function Icon({ name, className = "" }: { name: FilledName; className?: string }) {
  return (
    <svg className={`ic ${className}`} viewBox="0 0 24 24" aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: filled[name] }} />
  );
}

/** Thin icon, for small controls (window, arrows, search). */
export function LineIcon({ name, className = "" }: { name: LineName; className?: string }) {
  return (
    <svg className={`ic ic-line ${className}`} viewBox="0 0 24 24" aria-hidden="true"
      dangerouslySetInnerHTML={{ __html: line[name] }} />
  );
}

/** The classic "play" triangle, slanted. */
export function PlayIcon() {
  return <svg className="ic" viewBox="0 0 24 24" aria-hidden="true" dangerouslySetInnerHTML={{ __html: play }} />;
}
