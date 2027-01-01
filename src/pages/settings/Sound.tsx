// Settings › Sound: the pause menu's Sound page, in the same order.
import { useTranslation } from "react-i18next";
import { Slider, Toggle } from "../../components/ui";
import type { GameSettings } from "../../data/source";
import { Opt, Pick } from "./rows";

/** The volume, the music and the effects under it, the quality and the background. The audio output is in the player's save: the pause menu alone sets it. */
export function SoundSection({ g, save, ctr }: { g: GameSettings; save: (c: GameSettings) => void; ctr: boolean }) {
  const { t } = useTranslation();
  const muted = g["audio.mute"] === "true";
  const toggle = (id: string) => <Toggle on={g[id] === "true"} onChange={(v) => save({ [id]: String(v) })} />;
  const level = (k: string, id: string, usual: number) => (
    <Opt k={`sound.${k}`} dim={muted}><div className="slider"><Slider value={Number(g[id] ?? usual)} max={100} step={5} text={`${g[id] ?? usual} %`} disabled={muted}
      onChange={(v) => save({ [id]: String(v) })} /></div></Opt>
  );
  return (
    <>
      {level("volume", "audio.volume", 35)}
      <Opt k="sound.mute">{toggle("audio.mute")}</Opt>
      {level("music", "audio.music_volume", 100)}
      {level("effects", "audio.effects_volume", 100)}
      <Opt k="sound.quality" dim={ctr} desc={ctr ? t("settings.missing") : undefined}><Pick values={ctr ? ["false"] : ["false", "true"]} disabled={ctr}
        labels={ctr ? [t("settings.resolution3d.ctr")] : [t("settings.sound.quality.choices.ds"), t("settings.sound.quality.choices.high")]} value={g["audio.native_sound"]} onChange={(v) => save({ "audio.native_sound": v })} /></Opt>
      <Opt k="sound.muteUnfocused" dim={muted}><Toggle on={g["audio.mute_unfocused"] === "true"} onChange={muted ? undefined : (v) => save({ "audio.mute_unfocused": String(v) })} /></Opt>
      <p className="opt-note">{t("settings.sound.note")}</p>
    </>
  );
}
