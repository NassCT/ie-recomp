/** Strict self-declared birth year. parseInt would accept 12ab or 2.5 and
 * commit the wrong value to an account whose year can only be declared once. */
export function birthYearInput(value: string, currentYear = new Date().getFullYear()): number | null {
  const normalized = value.normalize("NFKC").trim();
  if (!/^\d{4}$/.test(normalized)) return null;
  const year = Number(normalized);
  return year > 0 && year <= currentYear ? year : null;
}

/** Authenticator codes are six digits; allow grouped/full-width pasted digits
 * without silently dropping unrelated characters or truncating a code. */
export function totpCodeInput(value: string): string | null {
  const normalized = value.normalize("NFKC").replace(/\s/g, "");
  return /^\d{6}$/.test(normalized) ? normalized : null;
}

/** Synchronous, per-request-controller gate. React's disabled state is not
 * committed immediately, so two taps may otherwise submit the same action. */
export function requestGate() {
  let busy = false;
  return {
    enter() { if (busy) return false; busy = true; return true; },
    leave() { busy = false; },
  };
}
