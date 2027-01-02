// Settings › Game (Solo only): the pause menu's Game page, in the same order.
import { useTranslation } from "react-i18next";
import type { Note } from "../../components/Dialogs";
import { Toggle } from "../../components/ui";
import { trialsOffered, type GameSettings } from "../../data/source";
import type { Game } from "../../data/types";
import { GameLanguage } from "./Language";
import { isAndroidLauncher } from "../../lib/mobile";
import { Group, Opt, Pick } from "./rows";

/** The rivals' orders need the match addresses of the cartridge (the engine's match_ai_supported): every IE1 and IE2 one but the
 *  Japanese IE1. */
const hasDifficulty = (g: GameSettings, game: Game) => g["has.match_difficulty"] === "true" && game.id !== "YEEJ";

const levels = ["normal", "hard", "expert"], speeds = ["game", "fast", "instant"], faster = ["2", "3", "4", "6", "8", "10"], back = ["10", "30", "60", "120"];
const hours = ["game", "cycle", "dawn", "evening", "night", "clock"], weathers = ["game", "changing", "petals", "leaves", "clouds", "snow", "blizzard", "rain", "storm", "fog"];

/** The choices, and the value of the settings file when it is another one. */
const withOwn = (list: string[], own?: string) => (!own || list.includes(own) ? list : [...list, own].sort((a, b) => +a - +b));

/** What the game lacks is shown in grey (the owner's rule of 2026-12-26). Nothing here applies online. */
export function PlaySection({ g, save, game, ctr, onNote }: { g: GameSettings; save: (c: GameSettings) => void; game: Game; ctr: boolean; onNote: (n: Note) => void }) {
  const { t } = useTranslation();
  const toggle = (id: string) => <Toggle on={g[id] === "true"} onChange={(v) => save({ [id]: String(v) })} />;
  const has = (f: string) => g[`has.${f}`] === "true";
  const missing = t("settings.missing");
  /** One list of the settings file's values; `here`: this game has it, else its first choice is shown in grey. */
  const list = (k: string, id: string, values: string[], here = true) => (
    <Opt k={`play.${k}`} dim={!here} desc={here ? undefined : missing}><Pick values={here ? values : values.slice(0, 1)} disabled={!here} labels={(here ? values : values.slice(0, 1)).map((v) => t(`settings.play.${k}.choices.${v}`))}
      value={g[id]} onChange={(v) => save({ [id]: v })} /></Opt>
  );
  const fasts = withOwn(faster, g["game.fast_forward_speed"]), backs = withOwn(back, g["game.rewind_seconds"]);
  // The train between IE1 and IE2: what the other game lacks for it is said under the switch.
  const other = g["train.other"] ?? "none", line = other !== "none";
  const lacks = line && other !== "ready" && (other !== "station" || g["game.station"] === "true");
  const sky = game.game !== "iego", dynamic = sky && g["video.sky_weather"] === "changing";
  return (
    <>
      <Group>{t("settings.groups.match")}</Group>
      {list("difficulty", "game.match_difficulty", levels, hasDifficulty(g, game))}
      {trialsOffered && has("match_stats") && <Opt k="play.matchStats">{toggle("ui.match_stats")}</Opt>}
      <Group>{t("settings.groups.comfort")}</Group>
      {list("textSpeed", "game.text_speed", speeds)}
      <Opt k="play.fastForward"><Pick values={fasts} labels={fasts.map((n) => `×${n}`)} value={g["game.fast_forward_speed"]} onChange={(v) => save({ "game.fast_forward_speed": v })} /></Opt>
      <Opt k="play.rewind"><Pick values={["off", ...backs]} labels={[t("settings.off"), ...backs.map((s) => `${s} s`)]} value={g["game.rewind"] === "false" ? "off" : g["game.rewind_seconds"]}
        onChange={(v) => save(v === "off" ? { "game.rewind": "false" } : { "game.rewind": "true", "game.rewind_seconds": v })} /></Opt>
      {isAndroidLauncher() && !ctr && <Opt k="mobile.suspendState">{toggle("game.suspend_state")}</Opt>}
      <Group>{t("settings.groups.atmosphere")}</Group>
      {list("skyTime", "video.sky_time", hours, sky)}
      {list("skyWeather", "video.sky_weather", weathers, sky)}
      <Opt k="play.skySeasons" dim={!dynamic} desc={sky ? undefined : missing}><Toggle on={dynamic && g["video.sky_seasons"] === "true"} onChange={dynamic ? (v) => save({ "video.sky_seasons": String(v) }) : undefined} /></Opt>
      {trialsOffered && !isAndroidLauncher() && <>
        <Group>{t("settings.groups.travel")}</Group>
        <Opt k="play.train" dim={!line} desc={line ? undefined : missing}><Toggle on={line && g["game.station"] === "true"} onChange={line ? (v) => save({ "game.station": String(v) }) : undefined} /></Opt>
        {lacks && <p className="opt-note">{t(`settings.play.train.lacks.${other}`, { game: game.game === "ie1" ? "Inazuma Eleven 2" : "Inazuma Eleven" })}</p>}
      </>}
      <GameLanguage group g={g} save={save} ctr={ctr} gameId={game.id} onNote={onNote} />
      {trialsOffered && has("speedrun") && <Opt k="play.speedrunTimer">{toggle("ui.speedrun_timer")}</Opt>}
      {trialsOffered && has("speedrun") && g["ui.speedrun_timer"] === "true" && <p className="opt-note">{t("settings.play.speedrunNote")}</p>}
      {trialsOffered && <p className="opt-note">{t("settings.play.pauseNote")}</p>}
    </>
  );
}
