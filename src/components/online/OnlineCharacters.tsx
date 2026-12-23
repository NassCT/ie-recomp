import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Tag } from "../ui";
import { Icon } from "../../icons/Icon";
import { AvatarBadge } from "./OnlineAvatar";
import { formatDate, formatRelativeDate, playTime } from "../../lib/format";
import { onlineDeleteCharacter, onlineRestoreCharacter, type OnlineCharacter, type OnlineCharacters, type OnlineCharacterSlot, type OnlineGame } from "../../lib/cloud";
import { Card, Said } from "../account/parts";
import { useRequest } from "../account/useRequest";

/** The account's characters of one game, by place. */
export function charactersOf(list: OnlineCharacters | null, game: OnlineGame): OnlineCharacterSlot[] {
  return (list?.characters ?? []).filter((c) => c.game === game).sort((a, b) => a.slot - b.slot);
}

/** The first free place for a new character; null when the game is full (or only knows one). */
export function freeSlot(list: OnlineCharacters | null, game: OnlineGame): number | null {
  const taken = new Set(charactersOf(list, game).map((c) => c.slot));
  for (let s = 1; s <= (list?.maxPerGame ?? 1); s++) if (!taken.has(s)) return s;
  return null;
}

/** A character's picture: the made-to-measure one, else a jersey. */
export function CharacterPicture({ cartridge, avatar }: Pick<OnlineCharacter, "cartridge" | "avatar">) {
  return avatar ? <AvatarBadge cartridge={cartridge} avatar={avatar} /> : <span className="mp-face"><Icon name="jersey" /></span>;
}

/** Where a character is in its adventure: « Chapter 4 · Level 23 · 11 h 42 ». */
export function useProgress() {
  const { t } = useTranslation();
  return (save: { chapter?: number | null; level?: number | null; playFrames?: number | null } | null | undefined) => {
    if (!save) return t("multi.characters.fresh");
    return [
      save.chapter != null && t("multi.characters.chapter", { chapter: save.chapter }),
      save.level != null && t("multi.characters.level", { level: save.level }),
      save.playFrames != null && playTime(t, Math.floor(save.playFrames / 3600)),
    ].filter(Boolean).join(" · ");
  };
}

/** The places for characters: choose one, make another, take back a deleted one. */
export function CharacterPlaces({ list, game, current, locked, onChoose, onNew, onChanged }: {
  list: OnlineCharacters; game: OnlineGame; current: string;
  /** The game runs, or waits for a place: the character stays. */
  locked: boolean;
  onChoose: (id: string) => void; onNew: (slot: number) => void; onChanged: () => Promise<void>;
}) {
  const { t, i18n } = useTranslation();
  const req = useRequest();
  const progress = useProgress();
  const mine = charactersOf(list, game);
  const free = freeSlot(list, game);
  if (list.maxPerGame <= 1) return null;
  return (
    <Card title={t("multi.characters.title")} side={<Tag>{t("multi.characters.count", { count: mine.length, max: list.maxPerGame })}</Tag>}>
      <Said req={req} />
      <div className="mp-places" role="group" aria-label={t("multi.characters.title")}>
        {mine.map((c) => c.deleteAfter ? (
          <div key={c.id} className="mp-place is-gone">
            <b>{c.name}</b>
            <small>{t("multi.characters.goneOn", { date: formatDate(c.deleteAfter, i18n.language) })}</small>
            <Sk size="sm" disabled={req.busy} onClick={() => void req.run(async () => { await onlineRestoreCharacter(c.id); await onChanged(); })}>{t("multi.characters.restore")}</Sk>
          </div>
        ) : (
          <button key={c.id} type="button" className={`mp-place${c.id === current ? " on" : ""}`} aria-pressed={c.id === current}
            disabled={locked && c.id !== current} onClick={() => { if (c.id !== current) onChoose(c.id); }}>
            <b>{c.name}</b>
            <span>{c.teamName}</span>
            <small>{progress(c.save)}</small>
            <small>{c.connected ? t("multi.characters.inGame") : c.lastPlayedAt ? t("multi.characters.played", { when: formatRelativeDate(c.lastPlayedAt, t, i18n.language) }) : t("multi.characters.neverPlayed")}</small>
          </button>
        ))}
        {free !== null && (
          <button type="button" className="mp-place is-free" disabled={locked} onClick={() => onNew(free)}>
            <Icon name="jersey" /><b>{t("multi.characters.new")}</b>
          </button>
        )}
      </div>
    </Card>
  );
}

/** Deletes the character shown: its name typed again; the server keeps it a few days. */
export function DeleteCharacter({ character, days, locked, onDeleted }: { character: OnlineCharacter; days: number; locked: boolean; onDeleted: () => Promise<void> }) {
  const { t } = useTranslation();
  const req = useRequest();
  const [asking, setAsking] = useState(false);
  const [name, setName] = useState("");
  if (!asking) return (
    <div><Sk size="sm" disabled={locked} onClick={() => { setName(""); setAsking(true); }}>{t("multi.characters.delete")}</Sk></div>
  );
  const same = name.trim().toLowerCase() === character.name.toLowerCase();
  return (
    <form className="cloud-danger-body" onSubmit={(e) => { e.preventDefault(); if (same) void req.run(async () => { await onlineDeleteCharacter(character.id, character.name); await onDeleted(); }); }}>
      <Said req={req} />
      <p>{t("multi.characters.deleteText", { name: character.name, count: days })}</p>
      <label className="cloud-field-label">
        <span>{t("multi.characters.deleteName", { name: character.name })}</span>
        <input className="field sm" maxLength={24} value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <div className="mp-look-actions">
        <Sk size="sm" red type="submit" disabled={req.busy || !same || locked}>{t("multi.characters.delete")}</Sk>
        <Sk size="sm" disabled={req.busy} onClick={() => setAsking(false)}>{t("online.look.cancel")}</Sk>
      </div>
    </form>
  );
}
