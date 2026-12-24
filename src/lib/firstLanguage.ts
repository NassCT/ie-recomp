// The launcher's language at a start: the one chosen, else, the very first time only, the PC's if it is one of the
// project's (owner, 2026-12-24). An installation from before that rule never chose: it stays in English.
export function startLanguage(saved: string | null, known: (code: string) => boolean, firstStart: boolean, pc: string | undefined, full: string[]): string {
  if (saved && known(saved)) return saved;
  const base = (pc ?? "").toLowerCase().split(/[-_]/)[0];
  return firstStart && full.includes(base) ? base : "en";
}
