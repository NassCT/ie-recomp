// Les 23 succès d'IE2, calculés à partir du résumé d'une sauvegarde.
// Mêmes règles que ie2-recomp/config/ie2fr/achievements/achievements.json (feuille de route 2.1.e) :
// si ce fichier change, change aussi cette liste.
import type { Achievement, Save } from "./types";

type Field = "saved" | "chapter" | "finished" | "level" | "members" | "play_hours";
interface Rule { id: string; icon: Achievement["icon"]; field: Field; value?: number }

export const rules: Rule[] = [
  { id: "first_save", icon: "save", field: "saved" },
  ...[2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => ({ id: `chapter_${String(n).padStart(2, "0")}`, icon: "flag" as const, field: "chapter" as const, value: n })),
  { id: "story_finished", icon: "trophy", field: "finished" },
  ...[10, 25, 50, 75, 99].map((n) => ({ id: `level_${n}`, icon: "bolt" as const, field: "level" as const, value: n })),
  ...[16, 30, 50, 100].map((n) => ({ id: `members_${n}`, icon: "jersey" as const, field: "members" as const, value: n })),
  ...[10, 50, 100].map((n) => ({ id: `play_${n}h`, icon: "clock" as const, field: "play_hours" as const, value: n })),
];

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

/** Progression de chaque succès : 1 obtenu, entre 0 et 1 en cours, 0 verrouillé. */
export function achievementsFor(save: Save): Achievement[] {
  return rules.map((r) => {
    const v = current(save, r.field);
    const target = r.value ?? 1;
    // Un chapitre est atteint ou non : pas de barre « en cours » pour les chapitres et la fin.
    const partial = r.field === "level" || r.field === "members" || r.field === "play_hours";
    const progress = v >= target ? 1 : partial ? Math.max(0, v / target) : 0;
    return { id: r.id, icon: r.icon, progress };
  });
}

export const unlockedCount = (save: Save) => achievementsFor(save).filter((a) => a.progress >= 1).length;
