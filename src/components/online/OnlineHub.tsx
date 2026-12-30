import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Game } from "../../data/types";
import { cloudErrorText, isOtherIe2Edition, onlineCharacterMe, onlineCharacters, onlineChooseCharacter, onlineFriends, onlineMyClub, onlineMyCoopMilestones, onlineMyMatches, onlineMyTrades, onlineStatus, type AccountStatus, type OnlineCharacter, type OnlineCharacters, type OnlineClub, type OnlineCoopMilestone, type OnlineFriends, type OnlineGame, type OnlineGameDetails, type OnlineMyMatches, type OnlineServerStatus, type OnlineTradeReceipt } from "../../lib/cloud";
import { PrivacyNotice } from "../account/LegalNotices";
import { Card } from "../account/parts";
import { errorCode } from "../../lib/errors";
import { Sk } from "../ui";
import { RequestScope, useMounted } from "../account/useRequest";
import { serialLatest } from "../../lib/serialLatest";
import { refreshGate } from "../../lib/refreshGate";
import { BeforePlaying } from "./BeforePlaying";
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

/** What the window around the pages says: friend requests waiting for an answer (on the tab), and
 *  whether the home has its « Play online » button (Enter plays). */
export type OnlineStateSetter = (s: { requests: number; ready: boolean; busy: boolean }) => void;

/** What is shown is read again this often, and each time the window comes back in front. */
const REFRESH_MS = 20_000;
/** The server did not answer: asked again this often. */
const RETRY_MS = 5_000;

/** The Multiplayer side's content: one mounted hub, the page shown by `section`. */
export function OnlineHub({ game, onlineGame = "ie1", details, status, section, needCartridge, owned, onCartridge, onAccount, onSection, onState }: {
  game: Game;
  /** The online game of the side (IE1 or IE2); the account calls are already set to it. */
  onlineGame?: OnlineGame;
  /** What this game offers online (looks, PvP, avatars); IE1's full set when absent. */
  details?: OnlineGameDetails;
  status: AccountStatus;
  /** The page shown; null: another page of the side (Account, Settings), nothing is drawn. */
  section: OnlineSection | null;
  /** Reads the account again (address confirmed, year of birth given). */
  onAccount: () => void;
  /** Another cartridge is launched: what to show where one of this game is needed. */
  needCartridge: ReactNode | null;
  /** The cartridges of this game the player has, and how to change the one launched. */
  owned: Game[]; onCartridge: (id: string) => void;
  onSection: (page: "character" | "friends" | "club" | "account") => void;
  onState: OnlineStateSetter;
}) {
  const { t } = useTranslation();
  const translate = useRef(t);
  translate.current = t;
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
  /** The account has no access for now: its page says why, and takes the appeal. */
  const [banned, setBanned] = useState(false);
  const [pendingRequests, setPendingRequests] = useState(0);
  const [poll] = useState(refreshGate);
  const requestScope = useCallback((change: 1 | -1) => {
    // Invalidate immediately, even before React renders the disabled buttons.
    const pending = poll.mutation(change);
    if (mounted.current) setPendingRequests(pending);
  }, [mounted, poll]);
  // IE2 has PvP, several looks and avatars only when the server says so (roadmap 5.8).
  const pvp = details?.pvp ?? onlineGame === "ie1";
  const hasAvatar = details?.avatar ?? onlineGame === "ie1";
  const oneLook = (details?.looks.length ?? (onlineGame === "ie1" ? 2 : 1)) <= 1;

  // The account comes first: nothing online works before its address is confirmed.
  const blocked = !!status.profile && (!status.profile.emailVerified || !status.profile.ageDeclared);

  const launched = useRef(game.id);
  launched.current = game.id;
  const [selection] = useState(serialLatest);
  const requested = useRef<string | null>(null);
  const selectionStamp = useRef(0);
  /** Reads the character requested. Never show a previous character while the
   * native selection is changing, or accept a stale response from another one. */
  const loadCharacter = useCallback((id: string | null) => {
    requested.current = id;
    const stamp = ++selectionStamp.current;
    setError(null);
    setCharacter(undefined);
    setFriends(null);
    setClub(undefined);
    setMyMatches(null);
    setTrades(null);
    setCoopMilestones(null);
    return selection.run(async (current) => {
      try {
        const list = await onlineCharacters();
        if (!mounted.current || !current()) return;
        const alive = charactersOf(list, onlineGame).filter((c) => !c.deleteAfter);
        const fits = (c: { cartridge: string }) => Number(c.cartridge.toUpperCase() === launched.current.toUpperCase());
        const last = [...alive].sort((a, b) => fits(b) - fits(a) || (b.lastPlayedAt ?? "").localeCompare(a.lastPlayedAt ?? ""))[0];
        const explicit = alive.find((c) => c.id === id);
        if (id && list && !explicit) throw new Error(translate.current("online.errors.noCharacter"));
        const wanted = explicit ?? last;
        await onlineChooseCharacter(onlineGame, wanted?.id ?? null);
        if (!mounted.current || !current()) return;
        const ch = await onlineCharacterMe();
        if (!mounted.current || !current() || stamp !== selectionStamp.current) return;
        if ((wanted || id) && ch?.id !== (wanted?.id ?? id)) throw new Error(translate.current("online.errors.noCharacter"));
        setError(null);
        setBanned(false);
        setCharacters(list);
        setNewSlot(null);
        setCharacter(ch);
      } catch (e) {
        if (mounted.current && current()) { setError(cloudErrorText(e, translate.current)); setBanned(errorCode(e) === "online.errors.banned"); }
      }
    });
  }, [mounted, onlineGame, selection]);
  useEffect(() => () => selection.cancel(), [selection]);

  useEffect(() => {
    if (!status.configured) return;
    setError(null);
    if (!status.signedIn || blocked) return;
    void loadCharacter(null);
  }, [status.configured, status.signedIn, blocked, loadCharacter]);
  const unread = !!error && character === undefined;
  useEffect(() => {
    if (!unread) return;
    const id = window.setInterval(() => void loadCharacter(requested.current), RETRY_MS);
    return () => window.clearInterval(id);
  }, [unread, loadCharacter]);

  const characterId = character?.id, characterCartridge = character?.cartridge;
  // What the page shows stays current by itself: read again when the page opens, when the window
  // comes back in front, and every few seconds; an answer that fails keeps what is shown.
  useEffect(() => {
    if (!section || !status.configured || !status.signedIn || pendingRequests > 0) return;
    let alive = true;
    const stamp = selectionStamp.current;
    const refresh = async () => {
      if (document.hidden || !alive) return;
      const ticket = poll.begin();
      if (!ticket) return;
      const current = () => alive && mounted.current && selectionStamp.current === stamp && ticket.current();
      const requests: Promise<unknown>[] = [];
      const read = <T,>(asked: Promise<T>, set: (v: T) => void, failed?: () => void) => {
        requests.push(asked.then((v) => { if (current()) set(v); }).catch(() => { if (current()) failed?.(); }));
      };
      try {
        if (section === "play") read(onlineStatus(), setServer, () => setServer(null));
        if (characterId) {
          read(onlineFriends(), setFriends);
          if (section === "play" || section === "club") read(onlineMyClub(), setClub);
          if (pvp && (section === "play" || section === "profile")) read(onlineMyMatches(), setMyMatches);
          if (section === "profile") { read(onlineMyTrades(), setTrades); read(onlineMyCoopMilestones(), setCoopMilestones); }
        }
        await Promise.allSettled(requests);
      } finally { ticket.finish(); }
    };
    void refresh();
    const id = window.setInterval(refresh, REFRESH_MS);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => { alive = false; poll.invalidate(); window.clearInterval(id); window.removeEventListener("focus", refresh); document.removeEventListener("visibilitychange", refresh); };
  }, [section, status.configured, status.signedIn, characterId, pvp, mounted, poll, pendingRequests]);

  // A character belongs to one cartridge (the two IE2 editions share one world: either plays, with
  // a warning). Choosing the character launches its cartridge, when the player has it…
  const plays = !characterCartridge || characterCartridge.toUpperCase() === game.id.toUpperCase() || isOtherIe2Edition(game.id, characterCartridge);
  const own = plays ? undefined : owned.find((g) => g.id.toUpperCase() === characterCartridge.toUpperCase())?.id;
  useEffect(() => {
    if (own) onCartridge(own);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [characterId]);
  // …and choosing a cartridge shows the character made with it, when there is one.
  useEffect(() => {
    if (plays) return;
    const c = charactersOf(characters, onlineGame).find((x) => !x.deleteAfter && x.cartridge.toUpperCase() === game.id.toUpperCase());
    if (c) void loadCharacter(c.id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [game.id]);

  const onSaved = useCallback(() => {
    const stamp = selectionStamp.current;
    if (!characterId) return;
    void onlineCharacterMe().then((ch) => { if (mounted.current && stamp === selectionStamp.current && ch?.id === characterId) setCharacter(ch); }).catch(() => {});
    void onlineCharacters().then((l) => { if (mounted.current && stamp === selectionStamp.current && l) setCharacters(l); }).catch(() => {});
  }, [mounted, characterId]);
  const play = useOnlinePlay({ game, character, onSaved });
  const busy = play.phase !== "idle" || !!play.terms.notice || play.edition.ask || pendingRequests > 0;
  const requests = friends?.incomingRequests.length ?? 0;
  const ready = !busy && !blocked && !!character && newSlot === null && !needCartridge;
  useEffect(() => { onState({ requests, ready, busy }); }, [requests, ready, busy, onState]);
  useEffect(() => () => onState({ requests: 0, ready: false, busy: false }), [onState]);

  if (!status.configured || !status.signedIn || !section) return null;
  const stamp = selectionStamp.current;
  const selectionCurrent = () => mounted.current && selectionStamp.current === stamp;
  return (
    <RequestScope.Provider value={requestScope}>
    <div className="mp-hub">
      {error && <div className="cloud-bar-err" role="alert">{error}</div>}
      {error && banned && <div><Sk size="sm" icon="lock" onClick={() => onSection("account")}>{t("multi.before.why")}</Sk></div>}
      {/* No character yet: every page shows how to make it (or waits for the answer). */}
      {blocked ? <BeforePlaying profile={status.profile!} onRefresh={onAccount} />
        : character === undefined ? !error && <Card><p className="cloud-muted">{t("multi.loading")}</p></Card>
        : character === null || (newSlot !== null && section === "play") ? needCartridge ?? (
            <CreateCharacter game={game} looks={details?.looks} oneLook={oneLook} slot={newSlot ?? freeSlot(characters, onlineGame) ?? 1}
              onCreated={(c) => void loadCharacter(c.id)} onCancel={character ? () => setNewSlot(null) : undefined} />
          )
          : section === "play" ? needCartridge ?? <OnlineHome game={game} onlineGame={onlineGame} pvp={pvp} character={character} characters={characters} friends={friends} club={club} server={server} status={status}
              myMatches={myMatches}
              play={play} locked={busy} onOwnCartridge={own ? () => onCartridge(own) : undefined} onSection={onSection} onChoose={(id) => { if (!busy) void loadCharacter(id); }} onNew={(slot) => { if (!busy) setNewSlot(slot); }} onChanged={() => loadCharacter(character.id)} />
            : section === "friends" ? <OnlineFriendsPage cartridge={character.cartridge} friends={friends} onFriends={(f) => { if (selectionCurrent()) setFriends(f); }} />
            : section === "club" ? <OnlineClubPage cartridge={character.cartridge} club={club} me={character.id} onClub={(c) => { if (selectionCurrent()) setClub(c); }} />
              : <OnlineProfile key={character.id} deletionDays={characters ? characters.deletionDays : null} onDeleted={() => loadCharacter(null)} character={character} oneLook={oneLook} hasAvatar={hasAvatar} myMatches={myMatches} trades={trades} coopMilestones={coopMilestones} play={play} onCharacter={(c) => { if (selectionCurrent() && c?.id === character.id) setCharacter(c); }} />}
      {section === "play" && <PrivacyNotice status={status} />}
    </div>
    </RequestScope.Provider>
  );
}
