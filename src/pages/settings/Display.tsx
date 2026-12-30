// Settings › Display.
import { useTranslation } from "react-i18next";
import { More, Slider, Toggle } from "../../components/ui";
import { themesOffered, type GameSettings } from "../../data/source";
import { autoWide, displayScreenControls, effectiveRendererApi, frameRate, frameRateChanges, frameRates, hasGpuShaders, rendererApis, resolutionChoices, wides, wides3ds, type FrameRate } from "../../lib/scale";
import { isAndroidLauncher } from "../../lib/mobile";
import { mobileLayoutChanges, phoneDisplay } from "../../lib/mobileSettings";
import { Group, Opt, Pick } from "./rows";
import { GraphicsPresets } from "./GraphicsPresets";

const userAgent = typeof navigator !== "undefined" ? (navigator.userAgent ?? "") : "";

const layouts = ["hybrid", "stacked", "side-by-side", "single"];

/** Android is always full-screen. The DS's phone layout and the 3DS's
 * built-in phone rendering are different modes with the same screen arrangement. */
export function MobileDisplayRows({ g, ctr, save }: { g: GameSettings; ctr: boolean; save: (c: GameSettings) => void }) {
  const { t } = useTranslation();
  const phone = phoneDisplay(g, ctr);
  const arrangements = ["auto", "stacked", "side-by-side"];
  const activeWides = ctr ? wides3ds : wides;
  return <>
    <p className="opt-note">{t("settings.mobile.fullscreenNote")}</p>
    {!ctr && <Opt k="mobile.layout"><Pick values={phone.dsLayouts} labels={phone.dsLayouts.map((v) =>
      v === "phone" ? t("settings.mobile.phone") : t(`settings.layout.choices.${v}`))}
      value={phone.layout} onChange={(v) => save(mobileLayoutChanges(v))} /></Opt>}
    {phone.phone && <Opt k="mobile.arrangement" desc={t(ctr ? "settings.mobile.arrangement.desc3ds" : "settings.mobile.arrangement.desc")}>
      <Pick values={arrangements} labels={arrangements.map((v) => v === "stacked" && ctr ? t("settings.layout.stacked3ds") : t(`settings.mobile.arrangement.choices.${v}`))}
        value={phone.arrangement} onChange={(v) => save({ "video.phone_screens": v })} />
    </Opt>}
    {!phone.phone && <p className="opt-note">{t("settings.mobile.controllerLayout")}</p>}
    {ctr && <Opt k="widescreen" desc={t("settings.mobile.widescreen3ds")}>
      <Pick values={activeWides} labels={activeWides.map((v) => v === "off" ? t("settings.off") : v === "auto" ? t("settings.widescreen.auto") : v)}
        value={g["video.widescreen"] ?? "auto"} onChange={(v) => save({ "video.widescreen": v })} />
    </Opt>}
    <Opt k="swap"><Toggle on={g["video.swap_screens"] === "true"} onChange={(v) => save({ "video.swap_screens": String(v) })} /></Opt>
  </>;
}

/** Settings > Display: the pause menu's Display page, in the same order and words; read by the
 *  game when it starts (the pause menu changes them during the game, at once). */
export function DisplaySection({ g, save, ctr = false, family }: { g: GameSettings; save: (c: GameSettings) => void; ctr?: boolean; family: string }) {
  const { t } = useTranslation();
  const android = isAndroidLauncher();
  const set = (id: string) => (v: string) => save({ [id]: v });
  const on = (id: string) => g[id] === "true";
  const toggle = (id: string, disabled?: boolean) => <Toggle on={on(id) && !disabled} onChange={disabled ? undefined : (v) => save({ [id]: String(v) })} />;
  // Second window and widescreen override the layout, on DS and 3DS. Auto follows the display shape.
  const picked = autoWide(window.screen.width, window.screen.height);
  const activeWides = ctr ? wides3ds : wides;
  const widescreen = g["video.widescreen"] ?? "auto";
  const wide = (widescreen === "auto" ? picked : widescreen) !== "off";
  const { showLayout, showPip, showWindowScale, showIntegerScale, effectiveLayout } = displayScreenControls(ctr, wide, on("video.second_window"));
  const layout = effectiveLayout(g["video.layout"]);
  const dsPhone = android && !ctr && phoneDisplay(g, false).phone;
  // The DS smooths its textures only above its own size.
  const ds3d = !ctr && g["video.resolution_3d"] !== "auto" && +(g["video.resolution_3d"] ?? 2) <= 1;
  const apis = rendererApis(userAgent, ctr);
  const configuredApi = effectiveRendererApi(g["video.api"], ctr);
  // An imported configuration may ask for an API this host cannot select.
  // Never show Auto as saved or promise GPU passes for that unsupported value.
  const apiValue = apis.includes(configuredApi) ? configuredApi : undefined;
  const gpu = hasGpuShaders(apiValue);
  const supportedGpuApis = apis.filter((a) => a !== "auto" && hasGpuShaders(a));
  const aaNeeds = t("settings.antialiasing.needsAvailable", { renderers: supportedGpuApis.map((a) => t(`settings.renderer.choices.${a}`)).join(" / ") });
  const aaDesc = !gpu ? aaNeeds : apiValue === "auto" ? t("settings.antialiasing.autoConditional") : undefined;
  const res = resolutionChoices(ctr, g["video.resolution_3d"]);
  const native = t(ctr ? "settings.resolution3d.ctr" : "settings.resolution3d.ds");
  const rates = frameRates(ctr, gpu);
  const rateNames = { original: ctr ? `${native} (30 FPS)` : native, "60": "60 FPS", unlimited: t("settings.frameRate.unlimited"), cap30: t("settings.frameRate.cap30") };
  // The redrawn pictures take the place of the screen filter on the DS games.
  const hd = !ctr && on("video.hd_textures");
  // The graphics card alone draws them on the 3DS; on the DS, twice its size has no room for them (its pause menu does the same).
  const hdOff = ctr && !gpu;
  const small = !ctr && g["video.resolution_3d"] !== "auto" && +(g["video.resolution_3d"] ?? 2) <= 2;
  return (
    <>
      {/* No cartridge yet: only what is common to every game. */}
      <Group>{t("settings.groups.window")}</Group>
      {android ? (family ? <MobileDisplayRows g={g} ctr={ctr} save={save} />
        : <p className="opt-note">{t("settings.mobile.chooseEdition")}</p>) : <>
      <Opt k="mode">{toggle("video.fullscreen")}</Opt>
      <Opt k="widescreen"><Pick values={activeWides} labels={activeWides.map((w) => (w === "off" ? t("settings.off") : w === "auto" ? `${t("settings.widescreen.auto")} (${picked === "off" ? t("settings.off") : picked})` : w))} value={widescreen} onChange={set("video.widescreen")} /></Opt>
      {family && <>
      <Opt k="secondWindow">{toggle("video.second_window")}</Opt>
      {showLayout && <Opt k="layout" desc={ctr ? t("settings.layout.desc3ds") : undefined}><Pick values={layouts}
        labels={layouts.map((l) => (ctr && l === "stacked" ? t("settings.layout.stacked3ds") : t(`settings.layout.choices.${l}`)))} value={layout} onChange={set("video.layout")} /></Opt>}
      {showPip(g["video.layout"]) && <Opt k="pip">{toggle("video.pip")}</Opt>}
      {layout === "hybrid" && <Opt k={ctr ? "wideSide3ds" : "wideSide"}><Pick values={["left", "right"]} labels={[t("settings.wideSide.left"), t("settings.wideSide.right")]} value={g["video.wide_side"]} onChange={set("video.wide_side")} /></Opt>}
      <Opt k="swap">{toggle("video.swap_screens")}</Opt>
      {showWindowScale(g["video.layout"]) && <Opt k="windowScale"><Pick values={["1", "2", "3", "4"]} labels={["×1", "×2", "×3", "×4"]} value={g["video.window_scale"]} onChange={set("video.window_scale")} /></Opt>}
      {showIntegerScale(g["video.layout"]) && <Opt k="integerScale">{toggle("video.integer_scale")}</Opt>}
      </>}
      </>}
      {family && <>
      <Group>{t("settings.groups.quality")}</Group>
      <GraphicsPresets key={`${family}-${ctr}`} g={g} ctr={ctr} gpu={gpu} save={save} />
      <Opt k="resolution3d" desc={android ? t(ctr ? "settings.resolution3d.descAndroid3ds" : "settings.resolution3d.descAndroid") : ctr ? t("settings.resolution3d.desc3ds") : undefined}><Pick values={res.list.map((s) => s.value)} value={res.value} onChange={set("video.resolution_3d")}
        labels={res.list.map((s) => `${s.key ? t(s.name) : s.name}${s.n ? ` (×${s.n})` : ""}`)} /></Opt>
      <Opt k="antialiasing" dim={!gpu} desc={aaDesc}><Toggle on={gpu && g["video.post_aa"] === "smaa"} onChange={gpu ? (v) => save({ "video.post_aa": v ? "smaa" : "off" }) : undefined} /></Opt>
      <Opt k="textures" desc={ctr ? t("settings.textures.desc3ds") : undefined} dim={ds3d}>{toggle("video.smooth_textures", ds3d)}</Opt>
      <Opt k="hdTextures" dim={hdOff} desc={hdOff ? aaNeeds : ctr && apiValue === "auto" ? t("settings.hdTextures.autoConditional") : undefined}><Toggle on={on("video.hd_textures") && !hdOff}
        onChange={hdOff ? undefined : (v) => save({ "video.hd_textures": String(v), ...(v && small ? { "video.resolution_3d": "auto" } : {}) })} /></Opt>
      <Group>{t("settings.groups.picture")}</Group>
      <Opt k="cameraZoom" desc={ctr ? t("settings.cameraZoom.desc3ds") : undefined}><div className="slider"><Slider value={Number(g["video.camera_zoom"] ?? 100)} min={60} max={120} step={5} text={`${g["video.camera_zoom"] ?? "100"} %`} onChange={(v) => save({ "video.camera_zoom": String(v) })} /></div></Opt>
      {dsPhone ? <p className="opt-note">{t("settings.mobile.originalFont")}</p> : <Opt k="textFont" desc={ctr ? t("settings.textFont.desc3ds") : undefined}>{ctr
        ? <Pick values={["ds", "game_hd", "sharp"]} labels={[t("settings.textFont.original"), t("settings.textFont.originalSharp"), "Barlow"]} value={g["video.text_font"]} onChange={set("video.text_font")} />
        : <Pick values={["ds", "modern"]} labels={[t("settings.textFont.original"), "Barlow"]} value={g["video.text_font"]} onChange={(v) => save({ "video.text_font": v, ...(v !== "ds" && g["video.resolution_3d"] === "1" ? { "video.resolution_3d": "auto" } : {}) })} />}</Opt>}
      <Opt k="filter" dim={hd} desc={hd ? t("settings.filter.unused") : ctr ? t("settings.filter.desc3ds") : undefined}><Pick values={["nearest", "lcd"]} disabled={hd}
        labels={[t("settings.filter.choices.nearest"), t(`settings.filter.choices.${ctr ? "lcd3ds" : "lcd"}`)]} value={g["video.filter"]} onChange={set("video.filter")} /></Opt>
      </>}
      {(!android || ctr || family) && <Group>{t("settings.groups.smoothness")}</Group>}
      {family && <>
      <Opt k="frameRate" desc={android ? t(ctr ? "settings.frameRate.descAndroid3ds" : "settings.frameRate.descAndroid") : ctr ? t("settings.frameRate.desc3ds") : undefined}><Pick values={rates} labels={rates.map((r) => rateNames[r])}
        value={frameRate(g, ctr, gpu)} onChange={(v) => save(frameRateChanges(v as FrameRate, g, ctr))} /></Opt>
      </>}
      {(!android || ctr) && <Opt k="vsync" desc={ctr ? t("settings.vsync.desc3ds") : undefined}><Pick values={["auto", "on", "off"]} labels={[t("settings.vsync.auto"), t("settings.vsync.on"), t("settings.vsync.off")]} value={g["video.vsync"]} onChange={set("video.vsync")} /></Opt>}
      {family && <>
      <Opt k="showFps">{toggle("video.show_fps")}</Opt>
      {!dsPhone && <Group>{t("settings.groups.appearance")}</Group>}
      {/* The 3DS game has only its own menus: shown for the day it has others. */}
      {!dsPhone && <Opt k="gameMenus" dim={ctr || !themesOffered} desc={ctr ? t("settings.missing") : !themesOffered ? t("settings.gameMenus.onlyOriginal") : undefined}><Pick values={themesOffered && !ctr ? ["original", "modern"] : ["original"]} disabled={ctr || !themesOffered}
        labels={[ctr ? native : t("settings.gameMenus.original"), ...(themesOffered && !ctr ? [t("settings.gameMenus.modern")] : [])]} value={themesOffered ? g["video.game_menus"] : "original"} onChange={(v) => themesOffered && set("video.game_menus")(v)} /></Opt>}
      <More label={t("settings.sections.advanced")} open={apiValue !== "auto"}>
        <Opt k="renderer" desc={apiValue === undefined ? t("settings.renderer.unavailable") : android ? t("settings.renderer.descAndroid") : ctr ? t("settings.renderer.desc3ds") : undefined}><Pick values={apis} labels={apis.map((a) => android && !ctr && a === "opengl" ? "OpenGL ES" : t(`settings.renderer.choices.${a}`))} value={apiValue} onChange={set("video.api")} /></Opt>
      </More>
      </>}
      <p className="opt-note">{t("settings.display.note")}</p>
    </>
  );
}
