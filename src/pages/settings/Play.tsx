// Settings › In game (Solo only).
import { useTranslation } from "react-i18next";
import { Toggle } from "../../components/ui";
import { trialsOffered, type GameSettings } from "../../data/source";
import type { Game } from "../../data/types";
import { Opt, Pick } from "./rows";

/** Whether the game has any of the In game page's features (the 3DS engine gets them one by one). */
export function hasPlayFeatures(g: GameSettings | null, game?: Game): boolean {
  return !!g && (hasDifficulty(g, game) || (trialsOffered && ["speedrun", "match_stats"].some((f) => g[`has.${f}`] === "true")));
}

/** The rivals' orders need the match addresses of the cartridge (the engine's match_ai_supported): every IE1 and IE2 one but the
 *  Japanese IE1. */
const hasDifficulty = (g: GameSettings, game?: Game) => g["has.match_difficulty"] === "true" && game?.id !== "YEEJ";

/** What is chosen before a game rather than during it: the match difficulty, the match
 *  statistics and the speedrun timer. The timer's corner is set where it is used, in the pause
 *  menu. Per game (every version); nothing applies online. */
export function PlaySection({ g, save, game }: { g: GameSettings; save: (c: GameSettings) => void; game?: Game }) {
  const { t } = useTranslation();
  const toggle = (id: string) => <Toggle on={g[id] === "true"} onChange={(v) => save({ [id]: String(v) })} />;
  const has = (f: string) => g[`has.${f}`] === "true";
  const levels = ["normal", "hard", "expert"];
  return (
    <>
      {hasDifficulty(g, game) && <Opt k="play.difficulty"><Pick values={levels} labels={levels.map((l) => t(`settings.play.difficulty.choices.${l}`))}
        value={g["game.match_difficulty"]} onChange={(v) => save({ "game.match_difficulty": v })} /></Opt>}
      {trialsOffered && has("match_stats") && <Opt k="play.matchStats">{toggle("ui.match_stats")}</Opt>}
      {trialsOffered && has("speedrun") && <Opt k="play.speedrunTimer">{toggle("ui.speedrun_timer")}</Opt>}
      {trialsOffered && has("speedrun") && g["ui.speedrun_timer"] === "true" && <p className="opt-note">{t("settings.play.speedrunNote")}</p>}
      {trialsOffered && <p className="opt-note">{t("settings.play.pauseNote")}</p>}
    </>
  );
}
