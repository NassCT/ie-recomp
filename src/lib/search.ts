// Pure filtering helper for Ctrl K search (imported by components/Search.tsx and unit-tested
// directly in Node). Matches every query word case- and accent-insensitively across label, group,
// hint, and hidden keywords (e.g. both original cartridge title and UI-translated edition name).

export interface SearchableItem {
  id: string;
  group: string;
  label: string;
  hint?: string;
  keywords?: string;
  /** One of thousands (the wiki's records): found by its label alone, and only a few are shown. */
  many?: boolean;
}

/** How many of the wiki's records of one group are shown. */
const FEW = 5;

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").replace(/\s+/g, " ").toLowerCase();
/** Japanese has no spaces between words: a name is found by any part of it. */
const spaceless = /[\u3040-\u30ff\u4e00-\u9fff]/;

/** The items that match every word of the query, the ones whose label starts with it first. */
export function filterItems<T extends SearchableItem>(items: T[], query: string, max = 40): T[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return items.filter((i) => i.id.startsWith("action:") || i.id.startsWith("page:")).slice(0, max);
  const scored = items.flatMap((item) => {
    const label = fold(item.label);
    if (item.many) {
      const inside = ` ${label} ${fold(item.keywords ?? "")}`;
      return words.every((w) => inside.includes(spaceless.test(w) ? w : ` ${w}`)) ? [{ item, score: label.startsWith(words[0]) ? 0 : 1 }] : [];
    }
    const all = `${label} ${fold(item.group)} ${fold(item.hint ?? "")} ${fold(item.keywords ?? "")}`;
    if (!words.every((w) => all.includes(w))) return [];
    return [{ item, score: (label.startsWith(words[0]) ? 0 : label.includes(words[0]) ? 1 : 2) }];
  });
  scored.sort((a, b) => a.score - b.score);
  // Group by group, the one with the best answer first; a group's title is then shown once.
  const groups = new Map<string, T[]>();
  for (const { item } of scored) {
    const group = groups.get(item.group);
    if (!group) groups.set(item.group, [item]);
    else if (!item.many || group.length < FEW) group.push(item);
  }
  return [...groups.values()].flat().slice(0, max);
}

/** Keep selection valid when a query returns none or async records arrive. */
export function searchSelection(index: number, length: number, step = 0): number {
  if (!Number.isInteger(length) || length <= 0) return -1;
  const current = Number.isFinite(index) ? Math.min(length - 1, Math.max(0, Math.trunc(index))) : 0;
  return Math.min(length - 1, Math.max(0, current + Math.trunc(step)));
}
