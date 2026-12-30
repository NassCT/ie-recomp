import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Select, Sk } from "../../components/ui";
import type { GameSettings } from "../../data/source";
import { activeGraphicsPreset, graphicsPresetChanges, graphicsPresets, type GraphicsPreset } from "../../lib/graphicsPresets";
import { Opt } from "./rows";

// A preview-and-apply choice, so browsing the profiles never changes a setting.
// All four applied values stay visible in the ordinary settings directly below.
export function GraphicsPresets({ g, ctr, gpu, save }: { g: GameSettings; ctr: boolean; gpu: boolean; save: (c: GameSettings) => void }) {
  const { t } = useTranslation();
  const key = "settings.graphicsPresets.";
  const [picked, setPicked] = useState<GraphicsPreset | "">("");
  const active = activeGraphicsPreset(g, ctr, gpu);
  const preview = picked ? graphicsPresetChanges(picked, g, ctr, gpu) : null;
  const resolution = preview?.["video.resolution_3d"];
  const text = preview ? t(key + "preview", {
    scale: resolution === "auto" ? t("settings.resolution3d.auto") : `×${resolution}`,
    smoothing: t(preview["video.smooth_textures"] === "true" ? key + "on" : "settings.off"),
    edges: preview["video.post_aa"] === "smaa" ? "SMAA" : t("settings.off"),
  }) : "";
  return <Opt k="graphicsPresets" wide>
    <div className="graphics-profile">
      <div className="graphics-profile-choice">
        <Select aria-label={t(key + "name")} value={picked} onChange={(e) => setPicked(e.target.value as GraphicsPreset | "")}>
          <option value="">{active ? t(key + "active", { profile: t(key + active) }) : t(key + "custom")}</option>
          {graphicsPresets.map(preset => <option key={preset} value={preset}>{t(key + preset)}</option>)}
        </Select>
        <Sk size="sm" disabled={!picked || picked === active} onClick={() => {
          if (!preview) return;
          save(preview);
          setPicked("");
        }}>{t(key + "apply")}</Sk>
      </div>
      {preview && <small className="opt-note">{text}</small>}
    </div>
  </Opt>;
}
