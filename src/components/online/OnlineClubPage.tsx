import { useCallback, useEffect, useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Tag } from "../ui";
import { Face } from "./OnlineFace";
import { CartLabel } from "./OnlineLook";
import {
  clubRoleTone, onlineCreateClub, onlineFindClubs, onlineJoinClub, onlineKickClubMember, onlineLeaveClub, onlineMyClub, onlineSetClubRole,
  type OnlineClub, type OnlineClubMember, type OnlineClubsFound,
} from "../../lib/cloud";
import { Card, Said } from "../account/parts";
import { useMounted, useRequest, type Request } from "../account/useRequest";

const RANK: Record<string, number> = { leader: 0, officer: 1, member: 2 };
/** Captain, officers, members; the players online first in each. */
export function sortClubMembers(members: readonly OnlineClubMember[]): OnlineClubMember[] {
  return [...members].sort((a, b) =>
    (RANK[a.role] ?? 2) - (RANK[b.role] ?? 2) || Number(b.online) - Number(a.online) || a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
}

type Asking = { id: string; what: "kick" | "leader" } | null;

function Member({ cartridge, m, me, myRole, req, asking, onAsk, act }: {
  cartridge: string; m: OnlineClubMember; me: string; myRole: string; req: Request; asking: Asking; onAsk: (a: Asking) => void; act: (f: () => Promise<void>) => void;
}) {
  const { t } = useTranslation();
  const captain = myRole === "leader" && m.characterId !== me;
  const canKick = captain || (myRole === "officer" && m.role === "member" && m.characterId !== me);
  const ask = asking?.id === m.characterId ? asking.what : null;
  return (
    <div className={`item${m.online ? " is-ok" : ""}`}>
      <Face cartridge={cartridge} name={m.name} look={m.look} avatar={m.avatar} />
      <div className="item-tx item-line">
        <b>{m.name}</b>
        <Tag tone={clubRoleTone(m.role) || "neutral"}>{t(`online.social.roles.${RANK[m.role] === undefined ? "member" : m.role}`)}</Tag>
        <CartLabel code={m.cartridge} />
        {m.online && <small>{t("online.social.statusOnline")}</small>}
      </div>
      <div className="actions">
        {ask ? <>
          <Sk size="sm" red disabled={req.busy} onClick={() => act(() => ask === "kick" ? onlineKickClubMember(m.characterId) : onlineSetClubRole(m.characterId, "leader"))}>
            {t(ask === "kick" ? "multi.club.kickConfirm" : "multi.club.leaderConfirm", { name: m.name })}
          </Sk>
          <Sk size="sm" disabled={req.busy} onClick={() => onAsk(null)}>{t("online.look.cancel")}</Sk>
        </> : <>
          {captain && <Sk size="sm" disabled={req.busy} onClick={() => act(() => onlineSetClubRole(m.characterId, m.role === "officer" ? "member" : "officer"))}>
            {t(m.role === "officer" ? "multi.club.toMember" : "multi.club.toOfficer")}
          </Sk>}
          {captain && m.role === "officer" && <Sk size="sm" disabled={req.busy} onClick={() => onAsk({ id: m.characterId, what: "leader" })}>{t("multi.club.toLeader")}</Sk>}
          {canKick && <Sk size="sm" disabled={req.busy} onClick={() => onAsk({ id: m.characterId, what: "kick" })}>{t("multi.club.kick")}</Sk>}
        </>}
      </div>
    </div>
  );
}

function MyClub({ cartridge, club, me, onClub }: { cartridge: string; club: OnlineClub; me: string; onClub: (c: OnlineClub | null) => void }) {
  const { t } = useTranslation();
  const req = useRequest();
  const [asking, setAsking] = useState<Asking>(null);
  const [leaving, setLeaving] = useState(false);
  const act = (f: () => Promise<void>) => void req.run(async () => { await f(); setAsking(null); onClub(await onlineMyClub()); });
  const online = club.members.filter((m) => m.online).length;
  return (
    <Card title={<>{club.name} <Tag tone="ok">{club.tag}</Tag></>}
      side={<><Tag>{t("online.social.clubMembersCount", { count: club.members.length })}</Tag><Tag tone={online ? "ok" : "neutral"}>{t("multi.club.online", { count: online })}</Tag></>}>
      <Said req={req} />
      <p className="cloud-muted">{t("multi.club.chatHint")}</p>
      <div className="items">
        {sortClubMembers(club.members).map((m) => <Member key={m.characterId} cartridge={cartridge} m={m} me={me} myRole={club.myRole} req={req} asking={asking} onAsk={setAsking} act={act} />)}
      </div>
      <div className="mp-look-actions">
        {leaving ? <>
          <Sk size="sm" red disabled={req.busy} onClick={() => void req.run(async () => { await onlineLeaveClub(); onClub(null); })}>{t("online.social.clubLeaveConfirm")}</Sk>
          <Sk size="sm" disabled={req.busy} onClick={() => setLeaving(false)}>{t("online.look.cancel")}</Sk>
        </> : <Sk size="sm" disabled={req.busy} onClick={() => setLeaving(true)}>{t("online.social.clubLeave")}</Sk>}
      </div>
    </Card>
  );
}

/** No club yet: find one by its name or its tag, or make one. */
function FindClub({ onClub }: { onClub: (c: OnlineClub | null) => void }) {
  const { t } = useTranslation();
  const mounted = useMounted();
  const req = useRequest(), membership = useRequest();
  const [search, setSearch] = useState("");
  const [found, setFound] = useState<OnlineClubsFound | null>(null);
  const [name, setName] = useState("");
  const [tag, setTag] = useState("");
  const { run } = req;
  const find = useCallback((text: string) => run(async () => {
    const f = await onlineFindClubs(text);
    if (mounted.current) setFound(f);
  }), [run, mounted]);
  useEffect(() => { void find(""); }, [find]);
  const create = (e: FormEvent) => { e.preventDefault(); void membership.run(async () => onClub(await onlineCreateClub(name, tag))); };
  return (
    <>
    <Said req={membership} />
    <div className="mp-cols">
      <Card title={t("online.social.clubJoinTitle")}>
        <Said req={req} />
        <form className="social-inline-form" onSubmit={(e) => { e.preventDefault(); void find(search); }}>
          <label className="cloud-field-label social-grow">
            <span>{t("multi.club.searchLabel")}</span>
            <input className="field sm" maxLength={24} value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <Sk size="sm" on type="submit" disabled={req.busy}>{t("multi.club.search")}</Sk>
        </form>
        {found && (found.clubs.length ? (
          <div className="items">{found.clubs.map((c) => {
            const full = c.members >= found.maxMembers;
            return (
              <div key={c.id} className="item">
                <div className="item-tx item-line">
                  <b>{c.name}</b><Tag tone="ok">{c.tag}</Tag>
                  <small>{t("multi.club.foundBy", { name: c.leaderName })} · {t("multi.club.size", { count: c.members, max: found.maxMembers })}</small>
                </div>
                <div className="actions">
                  <Sk size="sm" on disabled={req.busy || membership.busy || full} onClick={() => void membership.run(async () => { await onlineJoinClub(c.id); onClub(await onlineMyClub()); })}>
                    {t(full ? "multi.club.full" : "online.social.clubJoinButton")}
                  </Sk>
                </div>
              </div>
            );
          })}</div>
        ) : <p className="cloud-muted">{t("multi.club.nothing")}</p>)}
      </Card>
      <Card title={t("online.social.clubCreateTitle")}>
        <form className="mp-club-new" onSubmit={create}>
          <label className="cloud-field-label"><span>{t("online.social.clubNameLabel")}</span>
            <input className="field sm" maxLength={20} value={name} onChange={(e) => setName(e.target.value)} /></label>
          <label className="cloud-field-label"><span>{t("online.social.clubTagLabel")}</span>
            <input className="field sm" maxLength={5} value={tag} onChange={(e) => setTag(e.target.value.toUpperCase())} /></label>
          <div><Sk size="sm" on type="submit" disabled={membership.busy || !name.trim() || !tag.trim()}>{t("online.social.clubCreateButton")}</Sk></div>
        </form>
      </Card>
    </div>
    </>
  );
}

/** The club: its players and their roles, or how to get one. `club` undefined: not read yet. */
export function OnlineClubPage({ cartridge, club, me, onClub }: { cartridge: string; club: OnlineClub | null | undefined; me: string; onClub: (c: OnlineClub | null) => void }) {
  const { t } = useTranslation();
  if (club === undefined) return <Card><p className="cloud-muted">{t("multi.loading")}</p></Card>;
  return club ? <MyClub cartridge={cartridge} club={club} me={me} onClub={onClub} /> : <FindClub onClub={onClub} />;
}
