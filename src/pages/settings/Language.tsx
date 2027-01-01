// Settings: the language of the game's text: the console's (IE3), or a translation mod's (IE1 and IE2).
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { Note } from "../../components/Dialogs";
import { currentGame, loadMods, setTranslation, type GameSettings } from "../../data/source";
import type { Mod } from "../../data/types";
import { errorText } from "../../lib/errors";
import { languageName } from "../../lib/format";
import { Group, Opt, Pick, Seg } from "./rows";

const ctrLanguages = ["auto", "en", "fr", "de", "it", "es"];

/** The game's text (4.2.b): the cartridge's, or a translation mod's. Shown once one is installed. */
function GameText({ gameId, group, fail }: { gameId?: string; group: boolean; fail: (e: unknown) => void }) {
  const { t } = useTranslation();
  const [mods, setMods] = useState<Mod[]>([]);
  useEffect(() => {
    let alive = true;
    loadMods(gameId ?? null).then((list) => { if (alive) setMods(list); }).catch((e) => { if (alive) fail(e); });
    return () => { alive = false; };
  }, [fail, gameId]);
  // An existing unsupported translation can be turned off, never enabled.
  const translations = mods.filter((m) => m.language && (m.native?.problem !== "androidUnsupported" || m.enabled));
  // None: the cartridge's own, in grey as in the pause menu (not chosen by the game, as the 3DS's is).
  if (!translations.length) return (
    <>{group && <Group>{t("settings.groups.language")}</Group>}
    <Opt k="gameLanguage" dim desc={t("settings.missing")}><Pick values={["cartridge"]} disabled labels={[t("settings.gameText.cartridge", { region: currentGame()?.region ?? "FR" })]} value="cartridge" onChange={() => {}} /></Opt></>
  );
  const pick = (i: number) => {
    const chosen = i ? translations[i - 1] : undefined;
    if (chosen?.native?.problem === "androidUnsupported") return;
    const id = chosen?.id ?? null;
    setMods((all) => all.map((m) => (m.language ? { ...m, enabled: m.id === id } : m)));
    setTranslation(id, gameId ?? null).catch((e) => { fail(e); loadMods(gameId ?? null).then(list => { if (currentGame()?.id === gameId) setMods(list); }).catch(() => {}); });
  };
  return (
    <>{group && <Group>{t("settings.groups.language")}</Group>}
    <Opt k="gameText" desc={t("settings.gameText.note")}><Seg items={[t("settings.gameText.cartridge", { region: currentGame()?.region ?? "FR" }), ...translations.map((m) => `${m.name} (${m.language})${m.native?.problem === "androidUnsupported" ? ` · ${t("mods.native.androidUnsupportedShort")}` : ""}`)]}
      value={translations.findIndex((m) => m.enabled) + 1} onChange={pick} /></Opt></>
  );
}

/** `group`: with the title of its group, when there is something to choose. */
export function GameLanguage({ g, save, ctr, gameId, group = false, onNote }: {
  g: GameSettings; save: (c: GameSettings) => void; ctr: boolean; gameId?: string; group?: boolean; onNote: (n: Note) => void;
}) {
  const { t } = useTranslation();
  const fail = useCallback((e: unknown) => onNote({ text: errorText(e, t), error: true }), [onNote, t]);
  if (!ctr) return gameId ? <GameText gameId={gameId} group={group} fail={fail} /> : null;
  return (
    <>
      {group && <Group>{t("settings.groups.language")}</Group>}
      <Opt k="gameLanguage" desc={t("settings.gameLanguage.note")}>
        <Pick values={ctrLanguages} labels={ctrLanguages.map((l) => (l === "auto" ? t("settings.gameLanguage.auto") : languageName(l)))}
          value={g["game.language"] ?? "auto"} onChange={(v) => save({ "game.language": v })} />
      </Opt>
    </>
  );
}
