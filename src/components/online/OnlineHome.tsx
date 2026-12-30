import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, Sk, Tag } from "../ui";
import { CartLabel } from "./OnlineLook";
import { Face } from "./OnlineFace";
import { CharacterPlaces, charactersOf, freeSlot, useProgress } from "./OnlineCharacters";
import { sortClubMembers } from "./OnlineClubPage";
import { OnlineMatches } from "./OnlineMatches";
import { OnlineArena } from "./OnlineArena";
import { Card, Portal } from "../account/parts";
import { Confirm } from "../Dialogs";
import { DontAsk } from "../../app/DontAsk";
import { usePageKeys } from "../../lib/nav";
import { loadMods } from "../../data/source";
import type { Game } from "../../data/types";
import { TermsDialog } from "../account/LegalNotices";
import { formatRelativeDate, versionText } from "../../lib/format";
import { cloudErrorText, friendRendezvous, onlinePlayBlocker, sortOnlineFriends, type AccountStatus, type OnlineCharacter, type OnlineCharacters, type OnlineClub, type OnlineFriends, type OnlineGame, type OnlineMyMatches, type OnlineServerStatus } from "../../lib/cloud";
import type { OnlinePlay } from "./useOnlinePlay";

/** The rows of each list of the home; its page has the rest. */
const HOME_ROWS = 5;

/** The Multiplayer side's home: who plays and where they are, « Play online », the friends. */
export function OnlineHome({ game, onlineGame, pvp, character, characters, friends, club, server, status, myMatches, play, locked, onOwnCartridge, onSection, onChoose, onNew, onChanged }: {
  game: Game; onlineGame: OnlineGame; pvp: boolean; character: OnlineCharacter; characters: OnlineCharacters | null; club: OnlineClub | null | undefined; friends: OnlineFriends | null; server: OnlineServerStatus | null; status: AccountStatus;
  myMatches: OnlineMyMatches | null; play: OnlinePlay; locked: boolean; onSection: (page: "character" | "friends" | "club") => void;
  /** Another cartridge than the character's is launched, and the player has that one. */
  onOwnCartridge?: () => void;
  onChoose: (id: string) => void; onNew: (slot: number) => void; onChanged: () => Promise<void>;
}) {
  const { t, i18n } = useTranslation();
  const progress = useProgress();
  const summary = (character.save?.summary ?? {}) as Record<string, unknown>;
  const num = (k: string) => (typeof summary[k] === "number" ? (summary[k] as number) : null);
  // Who is online first; the others after them, as far as the page has room.
  const friendList = sortOnlineFriends(friends?.friends ?? []);
  const clubList = sortClubMembers(club?.members ?? []).filter((m) => m.characterId !== character.id).sort((a, b) => Number(b.online) - Number(a.online));
  const incomingCount = friends?.incomingRequests.length ?? 0;
  const blocker = onlinePlayBlocker(status.profile, game.id, character.cartridge);
  // The enabled mods the game leaves out online, named before playing (the game says it again).
  const [modsOff, setModsOff] = useState<string[]>([]);
  useEffect(() => {
    let alive = true;
    loadMods().then((all) => { if (alive) setModsOff(all.filter((m) => m.enabled && m.offOnline).map((m) => m.name)); }).catch(() => {});
    return () => { alive = false; };
  }, [game.id]);
  const canPlay = blocker === null && !locked && play.phase === "idle" && server?.enabled !== false;
  // Enter (A) plays, as the line at the bottom says.
  usePageKeys({ a: () => { if (canPlay) void play.start(); } });
  // One character: the card above is enough, with a way to make another.
  const mine = charactersOf(characters, onlineGame), free = freeSlot(characters, onlineGame);
  const waitMinutes = play.queue?.estimatedWaitSecs ? Math.max(1, Math.round(play.queue.estimatedWaitSecs / 60)) : null;
  const editionName = (code: string) => versionText(t, code).game || code;
  return (
    <div className="mp-cols">
      <div className="mp-col">
      <div className="card mp-hero">
        <Face size="lg" cartridge={character.cartridge} name={character.name} look={character.look} avatar={character.avatar} />
        <div className="mp-hero-main">
        <div className="mp-hero-who">
          <b className="mp-hero-name">{character.name}</b>
          <div className="mp-hero-meta">
            <span>{character.teamName}</span>
            <CartLabel code={character.cartridge} />
          </div>
          <div className="mp-hero-where">
            <span>{progress(character.save && { chapter: num("chapter"), level: num("level"), playFrames: num("play_frames") })}</span>
            {character.save && <small>{t("multi.home.savedAt", { when: formatRelativeDate(character.save.savedAt, t, i18n.language) })}</small>}
          </div>
        </div>
        <div className="mp-hero-play">
          {(play.phase === "queued" || play.phase === "cancelling") ? (
            <Sk size="lg" disabled={play.phase === "cancelling"} onClick={() => void play.cancel()}>{t("online.play.cancel")}</Sk>
          ) : (
            <Act
              icon="bolt"
              label={play.phase === "checking" ? t("multi.home.connecting") : play.phase === "playing" ? t("multi.home.playing") : play.phase === "saving" ? t("multi.save.session.state.uploading") : play.error ? t("online.play.retry") : t("online.play.button")}
              busy={play.phase === "checking" || play.phase === "saving"}
              disabled={!canPlay}
              onClick={() => void play.start()}
            />
          )}
        </div>
        </div>
      </div>
      <div className="mp-line" role="status">
        {server ? (
          <span className={`mp-dot${server.enabled ? " ok" : " off"}`}>
            {server.enabled
              ? <>{server.onlinePlayers > 0 ? t("multi.home.players", { count: server.onlinePlayers }) : t("multi.home.open")}{server.queueLen > 0 && <> · {t("multi.home.waiting", { count: server.queueLen })}</>}</>
              : t("multi.home.closed")}
          </span>
        ) : (
          <span className="mp-dot off">{t("multi.home.unreachable")}</span>
        )}
        {mine.length === 1 && free !== null && <Sk size="sm" icon="jersey" disabled={locked} onClick={() => onNew(free)}>{t("multi.characters.new")}</Sk>}
      </div>
      {modsOff.length > 0 && <div className="cloud-bar-note">{t("multi.home.modsOff", { mods: modsOff.join(", ") })}</div>}
      {play.terms.notice && <TermsDialog notice={play.terms.notice} status={status} onAccepted={play.terms.accepted} onLater={play.terms.later} />}
      {play.edition.ask && (
        <Portal onClose={play.edition.cancel}>
          <Confirm safe title={t("online.ie2.editionTitle")} ok={t("saves.playAnyway")} onOk={play.edition.playAnyway} onCancel={play.edition.cancel}
            text={t("online.ie2.editionText", { character: editionName(character.cartridge), game: editionName(game.id) })}>
            <DontAsk on={play.edition.dontAsk} onChange={play.edition.setDontAsk} />
          </Confirm>
        </Portal>
      )}
      {blocker === "cartridge" && <div className="cloud-bar-err">{t("online.play.wrongGame", { character: versionText(t, character.cartridge).region, current: versionText(t, game.id).region })}{" "}
        {onOwnCartridge && <Sk size="sm" icon="cart" onClick={onOwnCartridge}>{t("multi.home.ownCartridge", { cartridge: versionText(t, character.cartridge).region })}</Sk>}</div>}
      {play.phase === "queued" && play.queue && (
        <div className="cloud-bar-note">
          {t("multi.home.queued", { position: play.queue.position ?? 1, total: play.queue.queueLen ?? play.queue.position ?? 1 })}
          {waitMinutes !== null && <> {t("online.play.queuedWait", { minutes: waitMinutes })}</>}
        </div>
      )}
      {play.error && <div className="cloud-bar-err">{play.error}</div>}
      {play.saveFailing && play.save?.error && <div className="cloud-bar-err">{cloudErrorText(play.save.error, t)}</div>}
      {play.note && play.phase === "idle" && <div className="cloud-bar-note">{play.note}</div>}
      {characters && mine.length > 1 && <CharacterPlaces list={characters} game={onlineGame} current={character.id} locked={locked} onChoose={onChoose} onNew={onNew} onChanged={onChanged} />}
      <OnlineMatches cartridge={character.cartridge} matches={myMatches?.matches ?? []} rating={myMatches?.rating} limit={HOME_ROWS} side={<Sk size="sm" onClick={() => onSection("character")}>{t("multi.home.seeAll")}</Sk>} />
      {pvp && onlineGame === "ie1" && server?.enabled !== false && <OnlineArena characterId={character.id} />}
      </div>
      <div className="mp-col">
        <Card title={<>{t("online.social.friendsTitle")} {friendList.length > 0 && <Tag tone={friendList[0].online ? "ok" : "neutral"}>{t("multi.club.online", { count: friendList.filter((f) => f.online).length })}</Tag>}</>} side={incomingCount > 0
          ? <Sk size="sm" on icon="ball" onClick={() => onSection("friends")}>{t("multi.play.requests", { count: incomingCount })}</Sk>
          : <Sk size="sm" onClick={() => onSection("friends")}>{t("multi.home.seeAll")}</Sk>}>
          {friendList.length ? (
            <div className="items">{friendList.slice(0, HOME_ROWS).map((f) => {
              const where = friendRendezvous(f, character.cartridge, character.mapId);
              const place = [where.channel !== null ? t("online.social.channelBadge", { channel: where.channel }) : null,
                where.sameRecordedMap ? t("multi.home.sameRecordedMap") : null].filter(Boolean).join(" · ");
              return <div key={f.id} className={`item${f.online ? " is-ok" : ""}`}><Face cartridge={character.cartridge} name={f.name} look={f.look} avatar={f.avatar} /><div className="item-tx item-line">
                <b>{f.name}</b>
                <small>{!f.online ? t("online.social.statusOffline") : place || t("online.social.statusOnline")}</small>
              </div></div>;
            })}</div>
          ) : <p className="cloud-muted">{t(friends === null ? "multi.loading" : "multi.home.noFriend")}</p>}
        </Card>
        <Card title={club ? <>{club.name} <Tag tone="ok">{club.tag}</Tag></> : t("online.social.clubTitle")}
          side={<Sk size="sm" onClick={() => onSection("club")}>{t(club ? "multi.home.seeAll" : "multi.home.findClub")}</Sk>}>
          {clubList.length ? (
            <div className="items">{clubList.slice(0, HOME_ROWS).map((m) => (
              <div key={m.characterId} className={`item${m.online ? " is-ok" : ""}`}><Face cartridge={character.cartridge} name={m.name} look={m.look} avatar={m.avatar} /><div className="item-tx item-line">
                <b>{m.name}</b>
                <small>{t(m.online ? "online.social.statusOnline" : "online.social.statusOffline")}</small>
              </div></div>
            ))}</div>
          ) : <p className="cloud-muted">{club === undefined ? t("multi.loading") : club ? t("online.social.clubMembersCount", { count: club.members.length }) : t("multi.home.noClub")}</p>}
        </Card>
      </div>
    </div>
  );
}
