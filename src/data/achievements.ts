// The achievements, computed from a save's summary: IE2's 23 and IE1's 22.
// Same rules as the engine's config/ie2fr/achievements/achievements.json and
// config/ie1/achievements/achievements.json (roadmap 2.1.e; the kit ships them as achievements/
// and achievements-ie1/ next to the game): if those files change, change these lists too.
// IE1 has the same rules as IE2 except "story finished": its save has no such mark.
import type { Achievement, Save } from "./types";

type Field = "saved" | "chapter" | "finished" | "level" | "members" | "play_hours";
interface Rule { id: string; icon: Achievement["icon"]; field: Field; value?: number }

const ie2: Rule[] = [
  { id: "first_save", icon: "save", field: "saved" },
  ...[2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => ({ id: `chapter_${String(n).padStart(2, "0")}`, icon: "flag" as const, field: "chapter" as const, value: n })),
  { id: "story_finished", icon: "trophy", field: "finished" },
  ...[10, 25, 50, 75, 99].map((n) => ({ id: `level_${n}`, icon: "bolt" as const, field: "level" as const, value: n })),
  ...[16, 30, 50, 100].map((n) => ({ id: `members_${n}`, icon: "jersey" as const, field: "members" as const, value: n })),
  ...[10, 50, 100].map((n) => ({ id: `play_${n}h`, icon: "clock" as const, field: "play_hours" as const, value: n })),
];

const ie1: Rule[] = ie2.filter((r) => r.id !== "story_finished");

/** The rules of a game ("ie2", "ie1"; none: IE2). */
export const rulesFor = (game?: string): Rule[] => (game === "ie1" ? ie1 : ie2);

function current(save: Save, field: Field): number {
  switch (field) {
    case "saved": return 1;
    case "finished": return save.finished ? 1 : 0;
    case "chapter": return save.chapter;
    case "level": return save.level;
    case "members": return save.members;
    case "play_hours": return save.playMinutes / 60;
  }
}

/** Progress of each achievement: 1 unlocked, between 0 and 1 in progress, 0 locked. */
export function achievementsFor(save: Save, game?: string): Achievement[] {
  return rulesFor(game).map((r) => {
    const v = current(save, r.field);
    const target = r.value ?? 1;
    // A chapter is reached or not: no "in progress" bar for the chapters and the ending.
    const partial = r.field === "level" || r.field === "members" || r.field === "play_hours";
    const progress = v >= target ? 1 : partial ? Math.max(0, v / target) : 0;
    return { id: r.id, icon: r.icon, progress };
  });
}

export const unlockedCount = (save: Save, game?: string) => achievementsFor(save, game).filter((a) => a.progress >= 1).length;
