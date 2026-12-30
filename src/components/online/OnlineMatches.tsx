import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Tag } from "../ui";
import { Card } from "../account/parts";
import { Face } from "./OnlineFace";
import { CartLabel } from "./OnlineLook";
import { formatDate, formatRelativeDate } from "../../lib/format";
import { formatEloDelta, formatMatchScore, type OnlineMatchHistoryEntry, type OnlineRating } from "../../lib/cloud";
import { careerHistory, careerSeason, recordedMatch } from "../../lib/onlineCareer";

const TONES = { win: "ok", loss: "danger", draw: "neutral", pending: "muted" } as const;

/** Personal career and recent results: season totals are from the server, while the form, goals
 * and streak describe only the recent recorded results. No extra online request or invented rank. */
export function OnlineMatches({ cartridge, matches, rating, limit, side }: { cartridge: string; matches: OnlineMatchHistoryEntry[]; rating?: OnlineRating | null; limit?: number; side?: ReactNode }) {
  const { t, i18n } = useTranslation();
  const career = careerHistory(matches);
  const season = careerSeason(rating);
  if (!career.matches.length && !season) return null;
  const number = new Intl.NumberFormat(i18n.language);
  const percent = new Intl.NumberFormat(i18n.language, { style: "percent", maximumFractionDigits: 0 });
  return (
    <Card title={t("online.pvp.recentTitle")} side={side ?? (career.recorded ? <Tag>{t("online.pvp.wdlRecord", career.record)}</Tag> : undefined)}>
      {season && <div className="mp-career">
        <div className="mp-career-head"><Tag>{t("multi.arena.season", { season: season.season })}</Tag><small>{t("multi.career.rankedOnly")}</small></div>
        {season.played ? <div className="mp-career-grid">
          <div className="mp-career-stat"><strong>{number.format(season.elo)}</strong><small>Elo</small></div>
          <div className="mp-career-stat"><strong>{percent.format(season.winRate!)}</strong><small>{t("multi.career.winRate")}</small></div>
          <div className="mp-career-stat"><strong>{t("online.pvp.wdlRecord", season)}</strong><small>{t("multi.career.seasonRecord")}</small></div>
        </div> : <p className="cloud-muted">{t("multi.career.noRanked")}</p>}
      </div>}
      {!!career.recorded && <div className="mp-career mp-career-history">
        <div className="mp-career-head"><small>{t("multi.career.form")}</small><Tag>{number.format(career.form.length)}</Tag></div>
        <ol className="mp-career-form" aria-label={t("multi.career.form")}>
          {career.form.map(({ match, outcome, scored, conceded }) => {
            const full = `${t(`online.pvp.outcomes.${outcome}`)} · ${scored} – ${conceded} · ${match.opponentName}`;
            return <li key={match.id} aria-label={full} title={full}><Tag tone={TONES[outcome]} size="lg">{t(`multi.career.short.${outcome}`)}</Tag><small>{scored}–{conceded}</small></li>;
          })}
        </ol>
        <div className="mp-career-grid">
          {career.streak && <div className="mp-career-stat" title={career.streak.atLeast ? t("multi.career.streakBoundary") : undefined}><strong>{career.streak.atLeast ? "≥" : ""}{number.format(career.streak.count)} · {t(`online.pvp.outcomes.${career.streak.outcome}`)}</strong><small>{t("multi.career.streak")}</small></div>}
          {limit === undefined && <><div className="mp-career-stat"><strong>{number.format(career.scored)}</strong><small>{t("multi.career.goalsFor")}</small></div><div className="mp-career-stat"><strong>{number.format(career.conceded)}</strong><small>{t("multi.career.goalsAgainst")}</small></div></>}
        </div>
        <p className="opt-note">{t("multi.career.historyScope", { n: number.format(career.recorded) })}</p>
      </div>}
      {career.matches.length ? <div className="items">
        {career.matches.slice(0, limit).map((m) => {
          const result = recordedMatch(m);
          const outcome = result?.outcome ?? "pending";
          const status = ["active", "completed", "disputed", "cancelled"].includes(m.status) ? t(`online.pvp.statuses.${m.status}`) : t("multi.career.unknownResult");
          const ranked = m.mode === "ranked";
          return (
            <div key={m.id} className="item">
              <div className="item-tx mp-match">
                <div className="item-line mp-match-result"><Tag tone={TONES[outcome]}>{outcome === "pending" ? status : t(`online.pvp.outcomes.${outcome}`)}</Tag>
                  {result && <b className="mp-score">{formatMatchScore(result.scored, result.conceded)}</b>}
                  {(ranked || m.mode === "friendly") && <Tag tone={ranked ? "ok" : "neutral"}>{t(ranked ? "multi.arena.ranked" : "multi.arena.friendly")}</Tag>}
                  {ranked && result && Number.isSafeInteger(m.eloDelta) && <Tag tone={m.eloDelta > 0 ? "ok" : m.eloDelta < 0 ? "danger" : "neutral"}>{formatEloDelta(m.eloDelta)} Elo</Tag>}
                </div>
                <div className="item-line"><Face cartridge={cartridge} name={m.opponentName} look={m.opponentLook} avatar={m.opponentAvatar} /><span>{m.opponentName}</span><CartLabel code={m.opponentCartridge} /></div>
              </div>
              <small title={formatDate(m.finishedAt ?? m.createdAt, i18n.language)}>{formatRelativeDate(m.finishedAt ?? m.createdAt, t, i18n.language)}</small>
            </div>
          );
        })}
      </div> : <p className="cloud-muted">{t("multi.career.noHistory")}</p>}
    </Card>
  );
}
