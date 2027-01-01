// A wiki link temporarily changes the destination's filters. Back must restore
// the view the player left, including search, ordering, and the opened regions.
import type { WikiTarget } from "../pages/wiki/context";

export interface WikiFrame {
  at: WikiTarget;
  kept: Map<string, unknown>;
}

/** Filter values in kept are immutable snapshots (useKept replaces them). */
export const rememberWikiFrame = (at: WikiTarget, kept: Map<string, unknown>): WikiFrame => ({ at: { ...at }, kept: new Map(kept) });

/** Make the target visible even if a remembered filter excluded it. */
export function revealWikiTarget(kept: Map<string, unknown>, to: WikiTarget) {
  const filter = to.tab === "moves" || to.tab === "players" ? to.tab : `${to.tab}.query`;
  kept.delete(filter);
  kept.delete(`${to.tab}.kind`);
  kept.set(`last.${to.tab}`, to);
}

/** Restore the source view. */
export function restoreWikiFrame(kept: Map<string, unknown>, frame: WikiFrame) {
  kept.clear();
  for (const [k, v] of frame.kept) kept.set(k, v);
  kept.set(`last.${frame.at.tab}`, frame.at);
}

/** A filtered list and its detail pane must always agree, including empty results. */
export function visibleWikiRecord<T extends { id: number } | { uid: number }>(list: readonly T[], id: WikiTarget["id"]): T | undefined {
  return list.find((record) => ("uid" in record ? record.uid : record.id) === id) ?? list[0];
}

/** Restore keyboard/controller focus to the selected record, even when a virtual
 *  list mounts its row a frame later. A user's own focus or touch navigation wins. */
export function focusWikiSelection(
  root: ParentNode,
  doc: Pick<Document, "activeElement" | "body" | "documentElement"> = document,
  request = requestAnimationFrame,
  cancel = cancelAnimationFrame,
): () => void {
  let frame = 0, attempts = 0;
  const focus = () => {
    if (doc.activeElement !== doc.body || !doc.documentElement.classList.contains("key-nav")) return;
    const selected = root.querySelector<HTMLElement>("button.selected:not([disabled])");
    if (selected) { selected.focus({ preventScroll: true }); return; }
    if (++attempts < 3) frame = request(focus);
    else root.querySelector<HTMLElement>("button:not([disabled])")?.focus({ preventScroll: true });
  };
  frame = request(focus);
  return () => cancel(frame);
}
