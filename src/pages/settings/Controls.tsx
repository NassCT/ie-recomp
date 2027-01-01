// Settings › Controls: the button icons, playing with the buttons, the binder, and the stylus moved with a controller.
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Binder } from "../../components/Binder";
import { Slider, Toggle } from "../../components/ui";
import { trialsOffered, type GameSettings } from "../../data/source";
import { getPadChoice, padChoices, setPadChoice, type PadChoice } from "../../lib/pad";
import { isAndroidLauncher } from "../../lib/mobile";
import { phoneDisplay } from "../../lib/mobileSettings";
import { Group, Opt, Pick, Seg } from "./rows";

/** The controller's stylus cursor (the pause menu's Controls page, "Touch screen"): the stick
 *  that moves it over the bottom screen, its speed and its acceleration. */
export function StylusSection({ g, save }: { g: GameSettings; save: (c: GameSettings) => void }) {
  const { t } = useTranslation();
  const sticks = ["right", "left", "off"];
  const off = g["gamepad.cursor_stick"] === "off";
  return (
    <>
      <Group>{t("settings.stylus.title")}</Group>
      <Opt k="stylus.stick"><Pick values={sticks} labels={sticks.map((s) => t(`settings.stylus.stick.choices.${s}`))} value={g["gamepad.cursor_stick"]} onChange={(v) => save({ "gamepad.cursor_stick": v })} /></Opt>
      <Opt k="stylus.speed" dim={off}><div className="slider"><Slider value={Number(g["gamepad.cursor_speed"]) || 4} min={1} max={10} text={g["gamepad.cursor_speed"] ?? "4"} disabled={off}
        onChange={(v) => save({ "gamepad.cursor_speed": String(v) })} /></div></Opt>
      <Opt k="stylus.acceleration" dim={off}><Toggle on={g["gamepad.cursor_acceleration"] === "true" && !off} onChange={off ? undefined : (v) => save({ "gamepad.cursor_acceleration": String(v) })} /></Opt>
    </>
  );
}

/** These are the real [touch] settings in both phone frontends, not the
 * physical controller binding map. Haptics and replay are still private trials. */
export function TouchControlsSection({ g, save, ctr, multi }: { g: GameSettings; save: (c: GameSettings) => void; ctr: boolean; multi: boolean }) {
  const { t } = useTranslation();
  const phone = phoneDisplay(g, ctr);
  const controls = phone.controls;
  const disabled = !phone.phone || controls === "off";
  const values = ["auto", "on", "off"];
  const slider = (key: string, value: string, min: number, max: number, step: number, text: string) =>
    <Opt k={`mobile.${key}`} dim={disabled}>
      <div className="slider"><Slider value={Number(value)} min={min} max={max} step={step} disabled={disabled}
        text={text} onChange={(v) => save({ [`touch.${key}`]: String(v) })} /></div>
    </Opt>;
  const opacity = g["touch.opacity"] ?? "60", size = g["touch.size"] ?? "100", autohide = g["touch.autohide"] ?? "5";
  return <>
    <Group>{t("settings.mobile.touchGroup")}</Group>
    <Opt k="mobile.touchMode" dim={!phone.phone} desc={phone.phone ? undefined : t("settings.mobile.controllerLayout")}>
      <Pick values={values} labels={values.map((v) => t(`settings.mobile.touchMode.choices.${v}`))}
        disabled={!phone.phone} value={controls} onChange={(v) => save({ "touch.controls": v })} />
    </Opt>
    {slider("opacity", opacity, 10, 100, 5, `${opacity} %`)}
    {slider("size", size, 50, 200, 5, `${size} %`)}
    {slider("autohide", autohide, 0, 60, 1, autohide === "0" ? t("settings.off") : `${autohide} s`)}
    <p className="opt-note">{t("settings.mobile.stylusHint")}</p>
    {!multi && <p className="opt-note">{t("settings.mobile.soloShortcuts")}</p>}
    <p className="opt-note">{t("settings.mobile.physicalBindings")}</p>
  </>;
}

const rumbles = ["off", "light", "medium", "strong"];

export function ControlsSection({ g, save, ctr, multi, hasGame = true }: { g: GameSettings | null; save: (c: GameSettings) => void; ctr: boolean; multi: boolean; hasGame?: boolean }) {
  const { t } = useTranslation();
  const [pad, setPad] = useState(getPadChoice);
  const savedPad = g?.["ui.button_icons"];
  useEffect(() => {
    if (!savedPad || !padChoices.includes(savedPad as PadChoice)) return;
    // The pause menu and failed queued writes can change the stored choice.
    setPad(savedPad as PadChoice); setPadChoice(savedPad as PadChoice, false);
  }, [savedPad]);
  const choosePad = (i: number) => {
    const choice = padChoices[i];
    if (!g || !choice) return;
    setPad(choice);
    // Update launcher icons instantly; persist only through this edition's
    // settings queue, with its normal error handling and rollback.
    setPadChoice(choice, false);
    save({ "ui.button_icons": choice });
  };
  return (
    <>
      {isAndroidLauncher() && g && hasGame && <TouchControlsSection g={g} save={save} ctr={ctr} multi={multi} />}
      {trialsOffered && g && <Opt k="buttonPlay" desc={ctr ? t("settings.buttonPlay.desc3ds") : undefined}><Toggle on={g["game.button_play"] === "true"}
        onChange={(v) => save({ "game.button_play": String(v) })} /></Opt>}
      {trialsOffered && g && <Opt k="rumble"><Pick values={rumbles} labels={rumbles.map((r) => t(`settings.rumble.choices.${r}`))} value={g["gamepad.rumble"] ?? "off"}
        onChange={(v) => save({ "gamepad.rumble": v })} /></Opt>}
      {g && <Binder settings={g} onChange={save} is3ds={ctr} online={multi} />}
      {g && <StylusSection g={g} save={save} />}
      <Opt k="buttonIcons"><Seg items={padChoices.map((c) => t(`settings.buttonIcons.choices.${c}`))} value={padChoices.indexOf(pad)} disabled={!g}
        onChange={choosePad} /></Opt>
      {g && hasGame && !multi && <p className="opt-note">{t("settings.controlsNote")}</p>}
      {trialsOffered && !multi && g?.["has.speedrun"] === "true" && <p className="opt-note">{t("settings.play.speedrunCombo")}</p>}
    </>
  );
}
