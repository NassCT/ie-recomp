import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Game } from "../../data/types";
import { cloudErrorText, onlineCharacterMe, onlineCharacters, onlineChooseCharacter, onlineFriends, onlineMyClub, onlineMyCoopMilestones, onlineMyMatches, onlineMyTrades, onlineStatus, type AccountStatus, type OnlineCharacter, type OnlineCharacters, type OnlineClub, type OnlineCoopMilestone, type OnlineFriends, type OnlineGame, type OnlineGameDetails, type OnlineMyMatches, type OnlineServerStatus, type OnlineTradeReceipt } from "../../lib/cloud";
import { PrivacyNotice } from "../account/LegalNotices";
import { Card } from "../account/parts";
import { useMounted } from "../account/useRequest";
import { CreateCharacter } from "./CreateCharacter";
import { charactersOf, freeSlot } from "./OnlineCharacters";
import { OnlineClubPage } from "./OnlineClubPage";
import { OnlineFriendsPage } from "./OnlineFriendsPage";
import { OnlineHome } from "./OnlineHome";
import { OnlineProfile } from "./OnlineProfile";
import { useOnlinePlay } from "./useOnlinePlay";

/** The pages of the Multiplayer side (App.tsx): each one is a part of the same online hub, so the
 *  queue, the game started online and the save sent back keep going from one page to the next. */
export type OnlineSection = "play" | "profile" | "friends" | "club";

/** The Multiplayer side's content: one mounted hub, the page shown by `section`. */
export function OnlineHub({ game, onlineGame = "ie1", details, status, section, needCartridge, onAccount, onSocial }: {
  game: Game;
  /** The online game of the side (IE1 or IE2); the account calls are already set to it. */
  onlineGame?: OnlineGame;
  /** What this game offers online (looks, PvP, avatars); IE1's full set when absent. */
  details?: OnlineGameDetails;
  status: AccountStatus; section: OnlineSection;
  /** Opens the Account page (age, e-mail). */
  onAccount: () => void;
  /** Another cartridge is launched: what to show where one of this game is needed. */
  needCartridge: ReactNode | null;
  onSocial: (page: "friends" | "club") => void;
}) {
  const { t } = useTranslation();
  const mounted = useMounted();
  const [server, setServer] = useState<OnlineServerStatus | null>(null);
  const [character, setCharacter] = useState<OnlineCharacter | null | undefined>(undefined);
  const [characters, setCharacters] = useState<OnlineCharacters | null>(null);
  /** Making another character, in this place. */
  const [newSlot, setNewSlot] = useState<number | null>(null);
  const [club, setClub] = useState<OnlineClub | null | undefined>(undefined);
  const [myMatches, setMyMatches] = useState<OnlineMyMatches | null>(null);
  const [friends, setFriends] = useState<OnlineFriends | null>(null);
  const [trades, setTrades] = useState<OnlineTradeReceipt[] | null>(null);
  const [coopMilestones, setCoopMilestones] = useState<OnlineCoopMilestone[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  // IE2 has PvP, several looks and avatars only when the server says so (roadmap 5.8).
  const pvp = details?.pvp ?? onlineGame === "ie1";
  const hasAvatar = details?.avatar ?? onlineGame === "ie1";
  const oneLook = (details?.looks.length ?? (onlineGame === "ie1" ? 2 : 1)) <= 1;

  /** What goes with a character: its friends, its matches, its trades, its chapters together. */
  const loadAround = useCallback(async () => {
    const [fr, mine, myTrades, coop, myClub] = await Promise.all([
      onlineFriends().catch(() => null),
      pvp ? onlineMyMatches().catch(() => null) : null,
      onlineMyTrades().catch(() => null),
      onlineMyCoopMilestones().catch(() => null),
      onlineMyClub().catch(() => null),
    ]);
    if (!mounted.current) return;
    setFriends(fr);
    setMyMatches(mine);
    setTrades(myTrades);
    setCoopMilestones(coop);
    setClub(myClub);
  }, [mounted, pvp]);

  /** Reads the character `id` (none: the one played last, else the server's first) and what goes with it. */
  const loadCharacter = useCallback(async (id: string | null) => {
    const list = await onlineCharacters().catch(() => null);
    const alive = charactersOf(list, onlineGame).filter((c) => !c.deleteAfter);
    const last = [...alive].sort((a, b) => (b.lastPlayedAt ?? "").localeCompare(a.lastPlayedAt ?? ""))[0];
    const wanted = alive.find((c) => c.id === id) ?? last;
    await onlineChooseCharacter(onlineGame, wanted?.id ?? null).catch(() => {});
    const ch = await onlineCharacterMe().catch(() => null);
    if (!mounted.current) return;
    setCharacters(list);
    setNewSlot(null);
    setClub(undefined);
    setCharacter(ch);
    if (ch) void loadAround();
  }, [loadAround, mounted, onlineGame]);

  useEffect(() => {
    if (!status.configured) return;
    setError(null);
    onlineStatus().then((st) => { if (mounted.current) setServer(st); }).catch((e) => { if (mounted.current) setError(cloudErrorText(e, t)); });
    if (!status.signedIn) { setCharacter(null); return; }
    void loadCharacter(null);
  }, [status.configured, status.signedIn, loadCharacter, mounted, t]);

  const hasCharacter = !!character;
  // The server line and the friends on Home stay current while the page is shown (every 30 s).
  useEffect(() => {
    if (section !== "play" || !status.configured) return;
    const id = window.setInterval(() => {
      onlineStatus().then((st) => { if (mounted.current) setServer(st); }).catch(() => { if (mounted.current) setServer(null); });
      if (hasCharacter) onlineFriends().then((f) => { if (mounted.current) setFriends(f); }).catch(() => {});
    }, 30_000);
    return () => window.clearInterval(id);
  }, [section, status.configured, hasCharacter, mounted]);

  const onSaved = useCallback(() => {
    void onlineCharacterMe().then((ch) => { if (mounted.current) setCharacter(ch); }).catch(() => {});
    void onlineCharacters().then((l) => { if (mounted.current && l) setCharacters(l); }).catch(() => {});
  }, [mounted]);
  const play = useOnlinePlay({ game, character, onSaved });

  if (!status.configured || !status.signedIn) return null;
  return (
    <div className="mp-hub">
      {error && <div className="cloud-bar-err" role="alert">{error}</div>}
      {section === "play" && <PrivacyNotice status={status} />}
      {/* No character yet: every page shows how to make it (or waits for the answer). */}
      {character === undefined ? <Card><p className="cloud-muted">{t("multi.loading")}</p></Card>
        : character === null || (newSlot !== null && section === "play") ? needCartridge ?? (
            <CreateCharacter game={game} looks={details?.looks} oneLook={oneLook} slot={newSlot ?? freeSlot(characters, onlineGame) ?? 1}
              onCreated={(c) => void loadCharacter(c.id)} onCancel={character ? () => setNewSlot(null) : undefined} />
          )
          : section === "play" ? needCartridge ?? <OnlineHome game={game} onlineGame={onlineGame} character={character} characters={characters} friends={friends} club={club} server={server} status={status}
              play={play} onAccount={onAccount} onSocial={onSocial} onChoose={(id) => void loadCharacter(id)} onNew={setNewSlot} onChanged={() => loadCharacter(character.id)} />
            : section === "friends" ? <OnlineFriendsPage friends={friends} onFriends={setFriends} />
            : section === "club" ? <OnlineClubPage club={club} me={character.id} onClub={setClub} />
              : <OnlineProfile key={character.id} deletionDays={characters ? characters.deletionDays : null} onDeleted={() => loadCharacter(null)} character={character} oneLook={oneLook} hasAvatar={hasAvatar} myMatches={myMatches} trades={trades} coopMilestones={coopMilestones} play={play} onCharacter={setCharacter} />}
    </div>
  );
}
