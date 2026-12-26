// The title bar's fit: how much of it is folded so that nothing is cut or covered, measured on the bar itself and
// not guessed from the window's width (its texts depend on the language, the theme, the game and the size chosen).
// The steps are in shell.css, « the title bar's steps »: the icons of the tabs never go.
/** The last step of shell.css. */
export const lastStep = 8;

/** The first step where the bar fits; the last one when none does. `fits` is asked with the step applied. */
export function firstFit(apply: (step: number) => void, fits: () => boolean): number {
  for (let step = 0; ; step++) {
    apply(step);
    if (step === lastStep || fits()) return step;
  }
}
