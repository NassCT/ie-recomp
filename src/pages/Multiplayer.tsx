// The Multiplayer side of the launcher (owner's decision of 2026-12-21): only what matters online,
// for the European IE1 cartridges and, when the server opens it, the French IE2 ones (roadmap 5.8:
// a choice IE1 / IE2 at the top; each game has its own online character). Its pages are parts of one online hub (AccountCloud.tsx,
// OnlineHub), kept mounted while the side is shown so the queue and the game started online keep
// going from one page to the next.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AccountPanel } from "../components/account/AccountPanel";
import { OnlineHub, type OnlineSection, type OnlineStateSetter } from "../components/online/OnlineHub";
import { PageTitle, Empty, Sk } from "../components/ui";
import { CartLabel } from "../components/online/OnlineLook";
import {
  ONLINE_GAME_CARTRIDGES, onlineGameDetails, onlineGameOf, onlineGamesOf, onlineSetGame, onlineStatus,
  cloudErrorText, oncePerGame, type AccountStatus, type OnlineGame, type OnlineServerStatus,
} from "../lib/cloud";
import { cartridgeTitle, type AddFor } from "../lib/cartridges";
import { cartridgeLanguages } from "../lib/format";
import type { Game } from "../data/types";
import type { MultiPageId } from "../components/Nav";
import { serialLatest } from "../lib/serialLatest";

// The native online game is a launcher-wide choice, not a component-local one.
const gameSelection = serialLatest();

/** The cartridges the online server accepts (regions mixed). */
export const ONLINE_CARTRIDGES = ONLINE_GAME_CARTRIDGES.ie1;

const sections: Partial<Record<MultiPageId, OnlineSection>> = {
  online: "play", character: "profile", friends: "friends", club: "club",
};

/** Not the right cartridge: which ones play online, and a way to switch to one (or add one). */
function Eligible({ online, games, onPick, onAdd }: { online: OnlineGame; games: Game[]; onPick: (id: string) => void; onAdd: (what: AddFor) => void }) {
  const { t } = useTranslation();
  const owned = games.filter((g) => g.ready && isOnlineGame(g, online));
  return (
    <div className="card mp-eligible">
      <h2>{t("multi.eligible.title")}</h2>
      <p>{t(online === "ie2" ? "multi.eligible.descIe2" : "multi.eligible.desc")}</p>
      <div className="mp-carts">
        {ONLINE_GAME_CARTRIDGES[online].map((code) => <CartLabel key={code} code={code} />)}
      </div>
      {owned.length > 0 ? (
        <>
          <p>{t("multi.eligible.switch")}</p>
          <div className="card-actions">
            {owned.map((g) => (
              <Sk key={g.id} size="sm" on icon="cart" onClick={() => onPick(g.id)}>
                {[cartridgeTitle(g, "short", t), g.region, cartridgeLanguages(g.languages)].filter(Boolean).join(" · ")}
              </Sk>
            ))}
          </div>
        </>
      ) : (
        <>
          <p>{t("multi.eligible.none")}</p>
          <div className="card-actions">
            <Sk size="sm" on icon="import" onClick={() => onAdd({ family: online })}>{t("multi.eligible.add")}</Sk>
          </div>
        </>
      )}
    </div>
  );
}

/** Whether a launcher game plays `online` (DS cartridge of that game's online list). */
function isOnlineGame(g: Game, online: OnlineGame): boolean {
  return (g.game ?? "ie2") === online && onlineGameOf(g.id) === online;
}

/** IE1 / IE2: which game's online character the side is about (only when the server opens both). */
function GamePick({ games, value, locked, onChange }: { games: OnlineGame[]; value: OnlineGame; locked: boolean; onChange: (g: OnlineGame) => void }) {
  const { t } = useTranslation();
  return (
    <div className="mp-games seg" role="group" aria-label={t("multi.games.label")}>
      {games.map((g) => (
        <Sk key={g} size="sm" on={g === value} disabled={locked && g !== value} icon="cart" onClick={() => onChange(g)}>{t(`multi.games.${g}`)}</Sk>
      ))}
    </div>
  );
}

export function Multiplayer({ page, game, games, running, busy, status, onPage, onPick, onAuto, onAdd, onRefresh, onState }: {
  page: MultiPageId; game: Game; games: Game[];
  /** A game is open: the cartridge cannot change until it closes. */
  running: boolean; busy: boolean;
  /** The account (null: not read yet). */
  status: AccountStatus | null;
  onPage: (p: MultiPageId) => void; onAdd: (what: AddFor) => void; onRefresh: () => void;
  /** Launches another cartridge, the page staying as it is; `onAuto`: without the player asking
   *  (the Solo side takes its own back). */
  onPick: (id: string) => void; onAuto: (id: string) => void;
  onState: OnlineStateSetter;
}) {
  const { t } = useTranslation();
  const translate = useRef(t);
  translate.current = t;
  const section = sections[page];
  const shown = page !== "settings";
  // The games the server opens online: the choice IE1 / IE2 shows only when there are two.
  const [server, setServer] = useState<OnlineServerStatus | null>(null);
  useEffect(() => {
    if (!status?.configured) return;
    let alive = true;
    onlineStatus().then((st) => { if (alive) setServer(st); }).catch(() => {});
    return () => { alive = false; };
  }, [status?.configured]);
  const openGames = onlineGamesOf(server);
  // The game asked for while the player has no cartridge of it yet, else the launched cartridge's.
  const [chosen, setChosen] = useState<OnlineGame | null>(null);
  const ownGame = onlineGameOf(game.id);
  const onlineGame: OnlineGame = chosen && openGames.includes(chosen) ? chosen
    : ownGame && openGames.includes(ownGame) ? ownGame : "ie1";
  useEffect(() => { setChosen(null); }, [game.id]);
  const owned = games.filter((g) => g.ready && isOnlineGame(g, onlineGame));
  /** IE1 or IE2: the cartridge launched follows, when there is one. */
  const pickOnlineGame = (g: OnlineGame) => {
    if (busy || running) return;
    setChosen(g);
    const cart = games.find((c) => c.ready && isOnlineGame(c, g));
    if (g !== ownGame && cart) onPick(cart.id);
  };
  // The cartridge of the Solo side does not play online (Inazuma Eleven 3, Japan): one that does.
  const auto = server && !(ownGame && openGames.includes(ownGame))
    ? games.find((c) => c.ready && openGames.some((g) => isOnlineGame(c, g)))?.id : undefined;
  const [autoAsk] = useState(oncePerGame);
  useEffect(() => { if (autoAsk(game.id, auto, running || busy)) onAuto(auto!); }, [autoAsk, game.id, auto, running, busy, onAuto]);
  // The launcher's account calls follow the chosen game; the hub is shown once it is set.
  const [gameSet, setGameSet] = useState<OnlineGame | null>(null);
  const [gameError, setGameError] = useState<string | null>(null);
  useEffect(() => {
    if (!status?.configured) return;
    let alive = true;
    let retry: number | undefined;
    setGameSet(null);
    setGameError(null);
    const choose = () => void gameSelection.run(async (current) => {
      try {
        await onlineSetGame(onlineGame);
        if (alive && current()) { setGameSet(onlineGame); setGameError(null); }
      } catch (e) {
        if (alive && current()) {
          setGameError(cloudErrorText(e, translate.current));
          retry = window.setTimeout(choose, 5000);
        }
      }
    });
    choose();
    return () => { alive = false; gameSelection.cancel(); window.clearTimeout(retry); };
  }, [onlineGame, status?.configured]);
  const eligible = isOnlineGame(game, onlineGame);
  const ready = !!status?.configured && status.signedIn && gameSet === onlineGame;

  let body: React.ReactNode = null;
  if (!status) body = <div className="card"><p className="cloud-muted">{t("multi.loading")}</p></div>;
  else if (!status.configured) body = <Empty icon="lock" title={t("multi.unavailableTitle")} text={t("multi.unavailable")} />;
  else if (page === "account") body = <AccountPanel status={status} onRefresh={onRefresh} />;
  else if (!status.signedIn) body = (
    <AccountPanel online status={status} onRefresh={onRefresh} />
  );

  // Only playing and making a character need the cartridge; friends, club and character do not.
  const needCartridge = eligible ? null : <Eligible online={onlineGame} games={games} onPick={onPick} onAdd={onAdd} />;

  return (
    <>
      {shown && (
        <PageTitle title={t(`multi.titles.${page}`)} className="mp-ttl" />
      )}
      {shown && (
        <div className="tools">
          {openGames.length > 1 && !!status?.signedIn && !!section && <GamePick games={openGames} value={onlineGame} locked={running || busy} onChange={pickOnlineGame} />}
        </div>
      )}
      {shown && body && <div className="page mp-page">{body}</div>}
      {shown && !!section && !body && !ready && <div className="page mp-page"><div className="card">{gameError ? <p className="cloud-bar-err" role="alert">{gameError}</p> : <p className="cloud-muted">{t("multi.loading")}</p>}</div></div>}
      {/* The hub stays mounted on every page of the side (Account and Settings included). */}
      {ready && (
        <div className="page mp-page" hidden={!shown || !section}>
          <OnlineHub key={onlineGame} game={game} onlineGame={onlineGame} details={onlineGameDetails(server, onlineGame)}
            status={status!} section={section ?? null} needCartridge={needCartridge} owned={owned} onCartridge={onAuto}
            onAccount={onRefresh} onSection={onPage} onState={onState} />
        </div>
      )}
    </>
  );
}
