// What a record of the editor has that the game's has not, in the words of the page "My changes".
import type { TFunction } from "i18next";
import { sameValue } from "./editor3ds";
import type { Kind, Tables } from "./editorBook";
import { clock, GROWTH, OBJECTIVES } from "./editorRules";

export interface Difference { label: string; before: string; after: string }
/** The names of the records the fields point to. */
export interface Names { player: (uid: number) => string; technique: (id: number) => string; item: (id: number) => string; opponent: (number: number) => string; formation: (id: number) => string; kit: (kit: number) => string;
  /** The title of a music, empty when it has none. */
  music: (id: number) => string;
  /** Inazuma Eleven 3: a rule's length is that of both halves, and the second boots are the keeper's. Not checked in the others. */
  ie3?: boolean }

const statNames = ["kick", "body", "control", "guard", "speed", "stamina", "guts"];

export function differences<K extends Kind>(kind: K, before: Tables[K], after: Tables[K], t: TFunction, names: Names): Difference[] {
  const out: Difference[] = [];
  const say = (label: string, a: unknown, b: unknown, text: (v: never) => string = String) => { if (!sameValue(a, b)) out.push({ label, before: text(a as never), after: text(b as never) }); };
  const yes = (v: boolean) => t(v ? "editor.yes" : "editor.no");
  const some = <T extends Kind>(want: T, f: (a: Tables[T], b: Tables[T]) => void) => { if ((kind as Kind) === want) f(before as unknown as Tables[T], after as unknown as Tables[T]); };
  const peak = (c: number) => `${GROWTH.find(([g]) => g === c)?.[1] ?? "–"}`;
  /** Two lists: what left it and what came in. */
  const moved = (label: string, a: number[], b: number[], name: (id: number) => string) => {
    const gone = a.filter((x) => !b.includes(x)), come = b.filter((x) => !a.includes(x)), few = (l: number[]) => l.slice(0, 4).map(name).join(", ") + (l.length > 4 ? "…" : "") || "–";
    if (gone.length || come.length) out.push({ label, before: few(gone), after: few(come) });
    else if (!sameValue(a, b)) out.push({ label, before: "", after: t("editor.reordered") });
  };

  some("players", (a, b) => {
    say(t("editor.name"), a.name, b.name); say(t("editor.short"), a.short, b.short); say(t("editor.nickname"), a.nickname ?? "", b.nickname ?? "");
    say(t("editor.position"), a.position, b.position, (v: string) => (v ? t(`editor.positions.${v}`) : "–"));
    say(t("editor.element"), a.element, b.element, (v: string) => (v ? t(`editor.elements.${v}`) : "–"));
    say(t("editor.female"), a.female, b.female, yes);
    const stat = (label: string, x: [number, number, number], y: [number, number, number]) => {
      say(label, x.slice(0, 2), y.slice(0, 2), (v: number[]) => v.join(" → "));
      say(`${label}, ${t("editor.peak")}`, x[2], y[2], peak);
    };
    stat(t("editor.fp"), a.fp, b.fp); stat(t("editor.tp"), a.tp, b.tp);
    b.stats.forEach((s, i) => a.stats[i] && stat(t(`editor.stats.${statNames[i]}`), a.stats[i], s));
    const move = ([id, level]: [number, number]) => (id ? `${names.technique(id)}${level < 100 ? ` (${t("wiki.lv", { level })})` : ""}` : "–");
    b.techniques.forEach((x, i) => a.techniques[i] && say(t("editor.moveNo", { n: i + 1 }), a.techniques[i], x, move));
    for (const k of ["transfer", "search"] as const) say(t(k === "search" ? "editor.searchPlace" : "editor.transfer"), a[k] ?? null, b[k] ?? null, (v: [number, number] | null) => (v ? `${t("wiki.lv", { level: v[0] })}, ${v[1]}` : "–"));
    say(t("editor.xpTitle"), a.curve ?? 0, b.curve ?? 0);
  });
  some("teams", (a, b) => {
    say(t("editor.teamName"), a.name, b.name); say(t("editor.captain"), a.captain, b.captain, names.player);
    say(t("editor.formation"), a.formation ?? 0, b.formation ?? 0, names.formation); say(t("editor.kit"), a.kit ?? 0, b.kit ?? 0, names.kit);
    [t("editor.boots"), t(names.ie3 ? "editor.keeperBoots" : "editor.boots2"), t("editor.gloves")].forEach((label, i) => say(label, a.equipment?.[i] ?? 0, b.equipment?.[i] ?? 0, names.item));
    const uids = (x: Tables["teams"]) => x.places.map(([uid]) => uid).filter(Boolean);
    moved(t("editor.places"), uids(a), uids(b), names.player);
    if (sameValue(a.places.map(([u]) => u), b.places.map(([u]) => u)) && !sameValue(a.places, b.places)) {
      b.places.forEach(([uid, shirt], i) => { if (uid && a.places[i][1] !== shirt) say(`${t("editor.shirt")}, ${names.player(uid)}`, a.places[i][1], shirt); });
    }
  });
  some("matches", (a, b) => {
    say(t("editor.opponent"), a.opponent, b.opponent, names.opponent); say(t("editor.opponentLevel"), a.level, b.level);
    say(t("editor.vsScreen"), a.vs_screen, b.vs_screen, yes); say(t("editor.secondHalfStart"), a.start_half === 2, b.start_half === 2, yes);
    say(t("editor.keepRecruited"), a.keep_recruited, b.keep_recruited, yes);
    // A music without a title, and the rest, only ever are another match's: their numbers say nothing.
    const other = (label: string) => out.push({ label, before: "", after: t("editor.fromOther") });
    if (names.music(b.music)) say(t("editor.music"), a.music, b.music, names.music);
    else if (a.music !== b.music) other(t("editor.music"));
    for (const k of ["field", "script", "rule"] as const) if (a[k] !== b[k]) other(t(`editor.${k}`));
    if ((a.music_sr ?? 0) !== (b.music_sr ?? 0)) other(t("editor.musicSr"));
  });
  some("rules", (a, b) => {
    [t("editor.sideYou"), t("editor.sideOpponent")].forEach((label, i) => say(label, a.objectives?.[i], b.objectives?.[i], (o?: { kind: number; count: number }) => (o ? `${t(`editor.objectives.${OBJECTIVES[o.kind]?.key ?? "other"}`, { kind: o.kind })}${OBJECTIVES[o.kind]?.count === null ? ` (${o.count})` : ""}` : "–")));
    say(t(names.ie3 ? "editor.eachHalf" : "editor.firstHalf1"), a.first_half ?? 0, b.first_half ?? 0, clock);
  });
  some("techniques", (a, b) => {
    say(t("editor.name"), a.name, b.name); say(t("editor.kind"), a.kind, b.kind, (v: string) => t(`editor.kinds.${v}`));
    say(t("editor.element"), a.element, b.element, (v: string) => (v ? t(`editor.elements.${v}`) : "–"));
    say(t("editor.power"), a.power, b.power); say(t("editor.tp"), a.tp, b.tp);
  });
  some("items", (a, b) => { say(t("editor.price"), a.price, b.price); say(t("editor.gives"), a.value, b.value); });
  some("shops", (a, b) => moved(t("editor.sells"), a.items, b.items, names.item));
  some("formations", (a, b) => {
    const n = b.places.filter((p, i) => !sameValue(p, a.places[i])).length;
    if (n) out.push({ label: t("editor.formation"), before: "", after: t("editor.placesMoved", { count: n }) });
  });
  return out;
}
