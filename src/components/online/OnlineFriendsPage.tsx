import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Sk, Tag } from "../ui";
import { Face } from "./OnlineFace";
import { CartLabel } from "./OnlineLook";
import { formatDate, formatRelativeDate } from "../../lib/format";
import { friendRendezvous, onlineAcceptFriendRequest, onlineBlocks, onlineFriends, onlineRemoveFriend, onlineSendFriendRequest, sortOnlineFriends, onlineUnblock, type OnlineAvatar, type OnlineBlock, type OnlineFriends } from "../../lib/cloud";
import { Card, Said } from "../account/parts";
import { useMounted, useRequest } from "../account/useRequest";

/** A player in one of the lists: the face, the name, the cartridge, and what can be done. */
function Player({ mine, name, cartridge, look, avatar, online, channel, since, children }: {
  /** The cartridge the face is drawn from; none: a player known by name only. */
  mine?: string; look?: number | null; avatar?: OnlineAvatar | null; name: string; cartridge?: string | null; online?: boolean; channel?: number | null; since?: string; children: ReactNode }) {
  const { t, i18n } = useTranslation();
  return (
    <div className={`item${online ? " is-ok" : ""}`}>
      {mine && <Face cartridge={mine} name={name} look={look} avatar={avatar} />}
      <div className="item-tx item-line">
        {online !== undefined && <Tag tone={online ? "ok" : "neutral"}>{t(online ? "online.social.statusOnline" : "online.social.statusOffline")}</Tag>}
        <b>{name}</b>
        {cartridge && <CartLabel code={cartridge} />}
        {online && channel != null && <small>{t("online.social.channelBadge", { channel })}</small>}
        {since && <small title={formatDate(since, i18n.language)}>{formatRelativeDate(since, t, i18n.language)}</small>}
      </div>
      <div className="actions">{children}</div>
    </div>
  );
}

/** The players blocked, from the game most of the time; nothing at all when there is none. */
function Blocked() {
  const { t } = useTranslation();
  const req = useRequest();
  const mounted = useMounted();
  const [blocks, setBlocks] = useState<OnlineBlock[] | null>(null);
  const { run } = req;
  const reload = useCallback(() => run(async () => {
    const list = await onlineBlocks();
    if (mounted.current) setBlocks(list);
  }), [run, mounted]);
  useEffect(() => { void reload(); }, [reload]);
  if (blocks?.length === 0 && !req.error) return null;
  return (
    <Card title={t("multi.blocked.title")} side={blocks && <Tag count>{blocks.length}</Tag>}>
      <Said req={req} />
      <p className="cloud-muted">{t("multi.blocked.desc")}</p>
      {req.error && <div className="mp-look-actions"><Sk size="sm" disabled={req.busy} onClick={() => void reload()}>{t("online.play.retry")}</Sk></div>}
      {blocks === null && !req.error && <p className="cloud-muted">{t("multi.loading")}</p>}
      <div className="items">{(blocks ?? []).map((b) => (
        <Player key={b.accountId} name={b.name ?? t("multi.blocked.unknown")} since={b.createdAt}>
          <Sk size="sm" disabled={req.busy} onClick={() => void req.run(async () => { await onlineUnblock(b.accountId);
            // Reflect the confirmed removal even if the follow-up read fails.
            if (mounted.current) setBlocks((current) => current?.filter((x) => x.accountId !== b.accountId) ?? null);
            const next = await onlineBlocks();
            if (mounted.current) setBlocks(next); })}>{t("multi.blocked.unblock")}</Sk>
        </Player>
      ))}</div>
    </Card>
  );
}

/** Friends: add one by name, answer the requests, remove one. */
export function OnlineFriendsPage({ cartridge, friends, onFriends }: { cartridge: string; friends: OnlineFriends | null; onFriends: (f: OnlineFriends | null) => void }) {
  const { t } = useTranslation();
  const req = useRequest();
  const mounted = useMounted();
  const [input, setInput] = useState("");
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);
  const reload = async () => {
    // Keep a newer list from the hub if refreshing after an action fails.
    const next = await onlineFriends().catch(() => null);
    if (mounted.current && next) onFriends(next);
  };
  const add = (e: FormEvent) => {
    e.preventDefault();
    return req.run(async () => {
      const receipt = await onlineSendFriendRequest({ targetName: input });
      setInput("");
      await reload();
      return t("online.social.requestSentNotice", { name: receipt.targetName });
    });
  };
  const accept = (id: string) => req.run(async () => { await onlineAcceptFriendRequest(id); await reload(); return t("online.social.requestAcceptedNotice"); });
  const remove = (id: string) => req.run(async () => { setConfirmRemove(null); await onlineRemoveFriend(id); await reload(); return t("online.social.friendRemovedNotice"); });
  const list = friends ? sortOnlineFriends(friends.friends) : [];
  const incoming = friends?.incomingRequests ?? [], outgoing = friends?.outgoingRequests ?? [];
  return (
    <>
      <Said req={req} />
      <Card title={t("online.social.friendsTitle")}
        side={list.length > 0 && <Tag tone={list.some((f) => f.online) ? "ok" : "neutral"}>{t("online.social.friendsCount", { online: list.filter((f) => f.online).length, total: list.length })}</Tag>}>
        <form className="social-inline-form" onSubmit={(e) => void add(e)}>
          <label className="cloud-field-label social-grow">
            <span>{t("online.social.addFriendLabel")}</span>
            <input className="field sm" maxLength={24} placeholder={t("online.social.addFriendPlaceholder")} value={input} onChange={(e) => setInput(e.target.value)} />
          </label>
          <Sk size="sm" on type="submit" disabled={req.busy || !input.trim()}>{t("online.social.addFriendButton")}</Sk>
        </form>
        {incoming.length > 0 && <h3>{t("online.social.incomingTitle", { count: incoming.length })}</h3>}
        {incoming.length > 0 && <div className="items">{incoming.map((r) => (
          <Player key={r.id} mine={cartridge} look={r.look} avatar={r.avatar} name={r.name} cartridge={r.cartridge} since={r.createdAt}>
            <Sk size="sm" on icon="check" disabled={req.busy} onClick={() => void accept(r.id)}>{t("online.social.accept")}</Sk>
            <Sk size="sm" disabled={req.busy} onClick={() => void remove(r.id)}>{t("online.social.decline")}</Sk>
          </Player>
        ))}</div>}
        {list.length > 0 && (incoming.length > 0 || outgoing.length > 0) && <h3>{t("online.social.acceptedTitle", { count: list.length })}</h3>}
        {list.length > 0 && <div className="items">{list.map((f) => (
          <Player key={f.id} mine={cartridge} look={f.look} avatar={f.avatar} name={f.name} cartridge={f.cartridge} online={f.online} channel={friendRendezvous(f, cartridge).channel}>
            {confirmRemove === f.id ? <>
              <Sk size="sm" red disabled={req.busy} onClick={() => void remove(f.id)}>{t("online.social.removeConfirm")}</Sk>
              <Sk size="sm" disabled={req.busy} onClick={() => setConfirmRemove(null)}>{t("online.look.cancel")}</Sk>
            </> : <Sk size="sm" disabled={req.busy} onClick={() => setConfirmRemove(f.id)}>{t("online.social.removeFriend")}</Sk>}
          </Player>
        ))}</div>}
        {outgoing.length > 0 && <h3>{t("online.social.outgoingTitle", { count: outgoing.length })}</h3>}
        {outgoing.length > 0 && <div className="items">{outgoing.map((r) => (
          <Player key={r.id} mine={cartridge} look={r.look} avatar={r.avatar} name={r.name} cartridge={r.cartridge} since={r.createdAt}>
            <Sk size="sm" disabled={req.busy} onClick={() => void remove(r.id)}>{t("online.social.cancelRequest")}</Sk>
          </Player>
        ))}</div>}
        {!list.length && !incoming.length && !outgoing.length && <p className="cloud-muted">{t(friends === null ? "multi.loading" : "online.social.friendsEmpty")}</p>}
      </Card>
      <Blocked />
    </>
  );
}
