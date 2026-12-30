/** A physical double click or repeated Enter can happen before React has
 * rendered a disabled button. Claim the request synchronously so only the
 * first action is sent; unlock even on a rejection. */
export function singleFlight() {
  let busy = false;
  return async (action: () => Promise<void>): Promise<void> => {
    if (busy) return;
    busy = true;
    try { await action(); }
    finally { busy = false; }
  };
}
