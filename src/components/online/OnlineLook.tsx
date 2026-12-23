// The online character's look (roadmap 5.2): which IE1 character other players see walking on the
// map. Its portrait is drawn from the player's own cartridge (OnlineFace.tsx); without one, names
// only: the launcher holds no game art.
import { useTranslation } from "react-i18next";
import { Region } from "../ui";
import { useLookFaces } from "./OnlineFace";
import { ONLINE_LOOKS, onlineGameOf } from "../../lib/cloud";
import { cartridgeTitle } from "../../lib/cartridges";
import { gameOfCode, regionOfCode } from "../../data/source";
import { cartridgeLanguages } from "../../lib/format";

/** A look's name in the launcher's language (`online.looks.<id>`). */
export function useLookName() {
  const { t } = useTranslation();
  return (id: number) => t(`online.looks.${id}`, { defaultValue: t("online.looks.1") });
}

/** The looks a character can have, of those the server lists. */
export function looksOf(looks: number[] | undefined): number[] {
  return (looks && looks.length ? looks : [...ONLINE_LOOKS]).filter((id) => (ONLINE_LOOKS as readonly number[]).includes(id));
}

/** The looks, by portrait and name; the chosen one is `on`. Arrow keys move between them. */
export function LookPicker({ cartridge, value, looks, disabled, onPick }: {
  cartridge: string; value: number; looks?: number[]; disabled?: boolean; onPick: (id: number) => void;
}) {
  const { t } = useTranslation();
  const name = useLookName();
  const faces = useLookFaces(cartridge);
  return (
    <div className="look-grid" role="group" aria-label={t("online.look.title")}>
      {looksOf(looks).map((id) => (
        <button key={id} type="button" className={`look-face${id === value ? " on" : ""}`} aria-pressed={id === value} disabled={disabled} onClick={() => onPick(id)}>
          {faces.has(id) && <img src={faces.get(id)} alt="" />}
          <span>{name(id)}</span>
        </button>
      ))}
    </div>
  );
}

/** A cartridge by its region and language (« FR Français »), never by its raw code. The IE2 ones
 *  that play online are all French: their edition's name says more. */
export function CartLabel({ code }: { code: string }) {
  const { t } = useTranslation();
  if (!code) return null;
  const g = gameOfCode(code);
  if (g && onlineGameOf(code) === "ie2") return <span className="mp-edition-name">{cartridgeTitle(g, "short", t)}</span>;
  return <Region code={g?.region ?? regionOfCode(code)} lang={cartridgeLanguages(g?.languages) || undefined} />;
}
