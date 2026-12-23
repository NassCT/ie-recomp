import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Tag } from "../ui";
import { Card } from "../account/parts";
import { Face } from "./OnlineFace";
import { CartLabel } from "./OnlineLook";
import { formatDate, formatRelativeDate } from "../../lib/format";
import { matchOutcome, matchRecord, type OnlineMatchHistoryEntry } from "../../lib/cloud";

const TONES = { win: "ok", loss: "danger", draw: "neutral", pending: "muted" } as const;

/** The matches played online, the newest first: the result, the score, against whom, when.
 *  `limit`: only the last ones (the home). */
export function OnlineMatches({ cartridge, matches, limit, side }: { cartridge: string; matches: OnlineMatchHistoryEntry[]; limit?: number; side?: ReactNode }) {
  const { t, i18n } = useTranslation();
  if (!matches.length) return null;
  const record = matchRecord(matches);
  return (
    <Card title={t("online.pvp.recentTitle")} side={side ?? <Tag>{t("online.pvp.wdlRecord", record)}</Tag>}>
      <div className="items">
        {matches.slice(0, limit).map((m) => {
          const outcome = matchOutcome(m);
          return (
            <div key={m.id} className="item">
              <div className="item-tx item-line mp-match">
                <Tag tone={TONES[outcome]}>{t(outcome === "pending" ? `online.pvp.statuses.${m.status}` : `online.pvp.outcomes.${outcome}`)}</Tag>
                {m.myScore != null && m.opponentScore != null && <b className="mp-score">{m.myScore} – {m.opponentScore}</b>}
                <Face cartridge={cartridge} name={m.opponentName} look={m.opponentLook} avatar={m.opponentAvatar} />
                <span>{m.opponentName}</span>
                <CartLabel code={m.opponentCartridge} />
              </div>
              <small title={formatDate(m.finishedAt ?? m.createdAt, i18n.language)}>{formatRelativeDate(m.finishedAt ?? m.createdAt, t, i18n.language)}</small>
            </div>
          );
        })}
      </div>
    </Card>
  );
}
