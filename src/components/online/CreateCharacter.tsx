import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "../ui";
import { Face } from "./OnlineFace";
import { LookPicker, looksOf } from "./OnlineLook";
import type { Game } from "../../data/types";
import { DEFAULT_LOOK, onlineCreateCharacter, type OnlineCharacter } from "../../lib/cloud";
import { Said } from "../account/parts";
import { usePageKeys } from "../../lib/nav";
import { useRequest } from "../account/useRequest";

/** A new character: a name, a team and a look (the first step online, or another place). */
export function CreateCharacter({ game, looks, oneLook, slot = 1, onCreated, onCancel }: { game: Game; looks?: number[]; oneLook: boolean; slot?: number; onCreated: (c: OnlineCharacter) => void; onCancel?: () => void }) {
  const { t } = useTranslation();
  const req = useRequest();
  const [name, setName] = useState("");
  const [team, setTeam] = useState("");
  // A face from the start, not the same for everyone; another one is a click away.
  const [look, setLook] = useState<number>(() => {
    const list = oneLook ? [DEFAULT_LOOK] : looksOf(looks);
    return list[Math.floor(Math.random() * list.length)] ?? DEFAULT_LOOK;
  });
  // Esc (B) leaves a text field first, then the form.
  usePageKeys({ back: () => { if (!onCancel || document.activeElement instanceof HTMLInputElement) return false; onCancel(); return true; } });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    return req.run(async () => onCreated(await onlineCreateCharacter(game.id, name, team, oneLook ? DEFAULT_LOOK : look, slot)));
  };
  return (
    <form className="card mp-create" onSubmit={(e) => void submit(e)}>
      <h2>{t("online.createCharacterTitle")}</h2>
      <p>{t("online.createCharacterDesc")}</p>
      <div className="mp-create-who">
      <Face size="lg" cartridge={game.id} name={name} look={look} />
      <div className="cloud-form-row">
        <label className="cloud-field-label">
          <span>{t("online.characterName")}</span>
          <input className="field sm" required autoFocus={!!onCancel} maxLength={24} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="cloud-field-label">
          <span>{t("online.teamName")}</span>
          <input className="field sm" required maxLength={24} value={team} onChange={(e) => setTeam(e.target.value)} />
        </label>
      </div>
      </div>
      {!oneLook && (
        <div className="mp-look">
          <span className="cloud-field-label"><span>{t("online.look.title")}</span></span>
          <LookPicker cartridge={game.id} value={look} looks={looks} disabled={req.busy} onPick={setLook} />
          <p className="cloud-muted">{t("online.look.hint")}</p>
        </div>
      )}
      <Said req={req} />
      <div className="mp-look-actions">
        <Sk size="lg" on icon="jersey" type="submit" disabled={req.busy || !name.trim() || !team.trim()}>
          {t("online.createCharacterButton")}
        </Sk>
        {onCancel && <Sk size="lg" disabled={req.busy} onClick={onCancel}>{t("online.look.cancel")}</Sk>}
      </div>
    </form>
  );
}
