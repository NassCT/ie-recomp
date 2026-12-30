import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ONLINE_GAME_CARTRIDGES, cloudErrorText, onlineLeaderboard, onlineLiveMatches, type OnlineLeaderboard, type OnlineLiveMatches } from "../../lib/cloud";
import { formatDate } from "../../lib/format";
import { arenaLive, arenaRanks } from "../../lib/onlineArena";
import { Card } from "../account/parts";
import { Sk, Tag } from "../ui";
import { CartLabel } from "./OnlineLook";

/** Read-only stadium, on the Multiplayer home. It uses the existing IE1 PvP
 * endpoints; opening the board never joins a match, changes a rating or asks
 * for a ticket. A collapsed or hidden board makes no requests. */
export function OnlineArena({ characterId }: { characterId: string }) {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState<"live" | "ranks">("live");
  const [liveSnapshot, setLive] = useState<{ data: OnlineLiveMatches; at: number } | null>(null);
  const [rankSnapshot, setRanks] = useState<{ data: OnlineLeaderboard; at: number } | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    if (!open) return;
    let alive = true;
    let busy = false;
    const read = async () => {
      if (!alive || busy || document.hidden) return;
      busy = true;
      setLoading(true);
      setError(null);
      try {
        if (tab === "live") {
          const response = await onlineLiveMatches();
          if (alive) setLive({ data: response, at: Date.now() });
        } else {
          const response = await onlineLeaderboard();
          if (alive) setRanks({ data: response, at: Date.now() });
        }
      } catch (e) { if (alive) setError(e); }
      finally { busy = false; if (alive) setLoading(false); }
    };
    void read();
    // Live scores need a periodic refresh; standings only when opened or asked.
    const timer = tab === "live" ? window.setInterval(read, 20_000) : undefined;
    window.addEventListener("focus", read);
    document.addEventListener("visibilitychange", read);
    return () => { alive = false; window.clearInterval(timer); window.removeEventListener("focus", read); document.removeEventListener("visibilitychange", read); };
  }, [open, tab, refresh]);

  const live = liveSnapshot?.data;
  const ranks = rankSnapshot?.data;
  const snapshot = tab === "live" ? liveSnapshot : rankSnapshot;
  const matches = arenaLive(live?.matches ?? [], ONLINE_GAME_CARTRIDGES.ie1);
  const entries = arenaRanks((ranks?.entries ?? []).filter((entry) => ONLINE_GAME_CARTRIDGES.ie1.some((code) => code === entry.cartridge.toUpperCase())), characterId);
  const number = new Intl.NumberFormat(i18n.language);
  return (
    <Card title={t("multi.arena.title")} className="mp-arena" side={<Sk size="sm" on={open} onClick={() => setOpen(!open)}>{t(open ? "app.close" : "multi.home.seeAll")}</Sk>}>
      {!open ? <p className="cloud-muted">{t("multi.arena.intro")}</p> : (
        <>
          <div className="mp-arena-tools" role="group" aria-label={t("multi.arena.title")}>
            <Sk size="sm" on={tab === "live"} onClick={() => setTab("live")}>{t("multi.arena.live")}</Sk>
            <Sk size="sm" on={tab === "ranks"} onClick={() => setTab("ranks")}>{t("multi.arena.ranks")}</Sk>
            <Sk size="sm" disabled={loading} onClick={() => setRefresh((n) => n + 1)}>{t("multi.arena.refresh")}</Sk>
          </div>
          <div aria-busy={loading}>
            {error != null && <p className="cloud-bar-err" role="alert">{cloudErrorText(error, t)}</p>}
            {snapshot && <div className="mp-arena-snapshot">
              <small>{t("multi.arena.updatedAt", { when: formatDate(snapshot.at, i18n.language) })}</small>
              {(loading || error != null) && <Tag tone="muted">{t(error != null ? "multi.arena.cached" : "multi.arena.refreshing")}</Tag>}
            </div>}
            {tab === "live" ? live ? matches.length ? (
              <div className="mp-arena-list">
                {matches.map((m) => (
                  <div className="item mp-arena-match" key={m.matchId}>
                    <div className="mp-arena-scoreboard">
                      <div className="mp-arena-team"><b>{m.home.name}</b><CartLabel code={m.home.cartridge} /></div>
                      <strong>{m.scoreHome} – {m.scoreAway}</strong>
                      <div className="mp-arena-team away"><b>{m.away.name}</b><CartLabel code={m.away.cartridge} /></div>
                    </div>
                    <div className="mp-arena-meta"><Tag tone={m.rated ? "ok" : "neutral"}>{t(m.rated ? "multi.arena.ranked" : "multi.arena.friendly")}</Tag>
                      <small>{t("multi.arena.spectators", { count: number.format(m.spectatorCount), max: number.format(m.maxSpectators) })}</small></div>
                  </div>
                ))}
              </div>
            ) : <p className="cloud-muted">{t(error != null || loading ? "multi.arena.noCachedLive" : "multi.arena.noLive")}</p> : !error && <p className="cloud-muted">{t("multi.loading")}</p>
              : ranks ? entries.length ? (
                <>
                  <p className="mp-arena-season"><Tag>{t("multi.arena.season", { season: ranks.season })}</Tag></p>
                  <div className="mp-arena-list">
                    {entries.map((entry) => (
                      <div className={`item mp-arena-rank${entry.characterId === characterId ? " own" : ""}`} key={entry.characterId}>
                        <strong>#{number.format(entry.rank)}</strong>
                        <div className="mp-arena-player"><b>{entry.name} {entry.characterId === characterId && <Tag tone="ok">{t("multi.arena.you")}</Tag>}</b><div className="mp-arena-meta"><CartLabel code={entry.cartridge} /><small>{t("online.pvp.wdlRecord", { wins: entry.wins, draws: entry.draws, losses: entry.losses })}</small></div></div>
                        <strong>{number.format(entry.elo)} <small>Elo</small></strong>
                      </div>
                    ))}
                  </div>
                </>
              ) : <p className="cloud-muted">{t(error != null || loading ? "multi.arena.noCachedRanks" : "multi.arena.noRanks")}</p> : !error && <p className="cloud-muted">{t("multi.loading")}</p>}
          </div>
        </>
      )}
    </Card>
  );
}
