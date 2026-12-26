// Settings › Display.
import { useTranslation } from "react-i18next";
import { More, Toggle } from "../../components/ui";
import { themesOffered, type GameSettings } from "../../data/source";
import { autoWide, displayScreenControls, effectiveRendererApi, frameRate, frameRateChanges, frameRates, hasGpuShaders, rendererApis, resolutionChoices, wides, wides3ds, type FrameRate } from "../../lib/scale";
import { Group, Opt, Pick } from "./rows";

const userAgent = typeof navigator !== "undefined" ? (navigator.userAgent ?? "") : "";

const layouts = ["hybrid", "stacked", "side-by-side", "single"];

/** Settings > Display: the pause menu's Display page, in the same order and words; read by the
 *  game when it starts (the pause menu changes them during the game, at once). */
export function DisplaySection({ g, save, ctr = false, family }: { g: GameSettings; save: (c: GameSettings) => void; ctr?: boolean; family: string }) {
  const { t } = useTranslation();
  const set = (id: string) => (v: string) => save({ [id]: v });
  const on = (id: string) => g[id] === "true";
  const toggle = (id: string, disabled?: boolean) => <Toggle on={on(id) && !disabled} onChange={disabled ? undefined : (v) => save({ [id]: String(v) })} />;
  // Second window and widescreen override the layout, on DS and 3DS. Auto follows the display shape.
  const picked = autoWide(window.screen.width, window.screen.height);
  const activeWides = ctr ? wides3ds : wides;
  const widescreen = g["video.widescreen"] ?? "auto";
  const wide = (widescreen === "auto" ? picked : widescreen) !== "off";
  const { showLayout, showPip, effectiveLayout } = displayScreenControls(ctr, wide, on("video.second_window"));
  const layout = effectiveLayout(g["video.layout"]);
  // The DS smooths its textures only above its own size.
  const ds3d = !ctr && g["video.resolution_3d"] !== "auto" && +(g["video.resolution_3d"] ?? 2) <= 1;
  const apis = rendererApis(userAgent, ctr);
  const apiValue = effectiveRendererApi(g["video.api"], ctr);
  // Edge smoothing is a pass of Direct3D 12, Vulkan and Metal (Auto picks one of them).
  const gpu = hasGpuShaders(g["video.api"]);
  const res = resolutionChoices(ctr, g["video.resolution_3d"]);
  const native = t(ctr ? "settings.resolution3d.ctr" : "settings.resolution3d.ds");
  const rateNames = { original: native, unlimited: t("settings.frameRate.unlimited"), cap30: t("settings.frameRate.cap30") };
  // The redrawn pictures take the place of the screen filter on the DS games.
  const hd = !ctr && on("video.hd_textures");
  // The graphics card alone draws them on the 3DS; on the DS, twice its size has no room for them (its pause menu does the same).
  const hdOff = ctr && !gpu;
  const small = !ctr && g["video.resolution_3d"] !== "auto" && +(g["video.resolution_3d"] ?? 2) <= 2;
  // Something in « More picture settings » was changed: it opens on it.
  const changed = (id: string, base: string) => (g[id] ?? base) !== base;
  const tuned = apiValue !== "auto" || changed("video.hd_textures", "false") || changed("video.filter", "nearest") || changed("video.integer_scale", "false");
  return (
    <>
      <Group>{t("settings.scopeAll")}</Group>
      <Opt k="mode"><Pick values={["false", "true"]} labels={[t("settings.mode.window"), t("settings.mode.fullscreen")]} value={g["video.fullscreen"]} onChange={set("video.fullscreen")} /></Opt>
      <Opt k="widescreen"><Pick values={activeWides} labels={activeWides.map((w) => (w === "off" ? t("settings.off") : w === "auto" ? `${t("settings.widescreen.auto")} (${picked === "off" ? t("settings.off") : picked})` : w))} value={widescreen} onChange={set("video.widescreen")} /></Opt>
      <Opt k="vsync" desc={ctr ? t("settings.vsync.desc3ds") : undefined}><Pick values={["auto", "on", "off"]} labels={[t("settings.vsync.auto"), t("settings.vsync.on"), t("settings.vsync.off")]} value={g["video.vsync"]} onChange={set("video.vsync")} /></Opt>
      {family && !ctr && <Opt k="gameMenus"><Pick values={themesOffered ? ["original", "modern"] : ["original"]} labels={[t("settings.gameMenus.original"), ...(themesOffered ? [t("settings.gameMenus.modern")] : [])]} value={themesOffered ? g["video.game_menus"] : "original"} onChange={(v) => themesOffered && set("video.game_menus")(v)} /></Opt>}
      {/* No cartridge yet: only what is common to every game. */}
      {family && <>
      <Group>{t("settings.scopeGame", { game: family })}</Group>
      <Opt k="resolution3d" desc={ctr ? t("settings.resolution3d.desc3ds") : undefined}><Pick values={res.list.map((s) => s.value)} value={res.value} onChange={set("video.resolution_3d")}
        labels={res.list.map((s) => `${s.key ? t(s.name) : s.name}${s.n ? ` (×${s.n})` : ""}`)} /></Opt>
      <Opt k="antialiasing" dim={!gpu} desc={gpu ? undefined : t("settings.antialiasing.needs")}><Toggle on={gpu && g["video.post_aa"] === "smaa"} onChange={gpu ? (v) => save({ "video.post_aa": v ? "smaa" : "off" }) : undefined} /></Opt>
      <Opt k="textures" desc={ctr ? t("settings.textures.desc3ds") : undefined} dim={ds3d}>{toggle("video.smooth_textures", ds3d)}</Opt>
      <Opt k="frameRate"><Pick values={[...frameRates]} labels={frameRates.map((r) => rateNames[r])}
        value={frameRate(g, ctr)} onChange={(v) => save(frameRateChanges(v as FrameRate, g, ctr))} /></Opt>
      <Opt k="showFps">{toggle("video.show_fps")}</Opt>
      <Opt k="secondWindow">{toggle("video.second_window")}</Opt>
      {showLayout && <Opt k="layout" desc={ctr ? t("settings.layout.desc3ds") : undefined}><Pick values={layouts}
        labels={layouts.map((l) => (ctr && l === "stacked" ? t("settings.layout.stacked3ds") : t(`settings.layout.choices.${l}`)))} value={layout} onChange={set("video.layout")} /></Opt>}
      {showPip(g["video.layout"]) && <Opt k="pip">{toggle("video.pip")}</Opt>}
      {layout === "hybrid" && <Opt k={ctr ? "wideSide3ds" : "wideSide"}><Pick values={["left", "right"]} labels={[t("settings.wideSide.left"), t("settings.wideSide.right")]} value={g["video.wide_side"]} onChange={set("video.wide_side")} /></Opt>}
      <Opt k="swap">{toggle("video.swap_screens")}</Opt>
      <More label={t("settings.display.more")} open={tuned}>
        <Opt k="hdTextures" dim={hdOff} desc={hdOff ? t("settings.antialiasing.needs") : undefined}><Toggle on={on("video.hd_textures") && !hdOff}
          onChange={hdOff ? undefined : (v) => save({ "video.hd_textures": String(v), ...(v && small ? { "video.resolution_3d": "auto" } : {}) })} /></Opt>
        <Opt k="filter" dim={hd} desc={hd ? t("settings.filter.unused") : ctr ? t("settings.filter.desc3ds") : undefined}><Pick values={["nearest", "lcd"]} disabled={hd}
          labels={[t("settings.filter.choices.nearest"), t(`settings.filter.choices.${ctr ? "lcd3ds" : "lcd"}`)]} value={g["video.filter"]} onChange={set("video.filter")} /></Opt>
        <Opt k="renderer" desc={ctr ? t("settings.renderer.desc3ds") : undefined}><Pick values={apis} labels={apis.map((a) => t(`settings.renderer.choices.${a}`))} value={apiValue} onChange={set("video.api")} /></Opt>
        {(layout === "stacked" || layout === "side-by-side") && <Opt k="integerScale">{toggle("video.integer_scale")}</Opt>}
      </More>
      </>}
      <p className="opt-note">{t("settings.display.note")}</p>
    </>
  );
}
