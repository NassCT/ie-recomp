// Everything that differs from the game: before, after, and one button to put each back.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Face, itemIcons, moveIcons } from "../../components/game";
import { Empty, Sk, Tag } from "../../components/ui";
import { Icon, type FilledName } from "../../icons/Icon";
import { kinds, type Kind, type Tables } from "../../lib/editorBook";
import { differences, type Names } from "../../lib/editorDiff";
import { Group } from "../wiki/parts";
import { useEditing, type EditorTarget } from "./context";
import { faceOf } from "./parts";



export function ChangesTab({ onResetAll }: { onResetAll: () => void }) {
  const { t } = useTranslation();
  const { book, list, get, before, changed, unsaved, reset, go } = useEditing();
  const names = useMemo((): Names => {
    const people = new Map(list("players").map((p) => [p.uid, p.short || p.name])), teams = new Map(book.opponents), music = new Map(book.music), kits = new Map<number, string>();
    for (const x of list("teams")) if (x.kit !== undefined && !kits.has(x.kit)) kits.set(x.kit, x.name);
    return {
      player: (uid) => (uid ? people.get(uid) ?? `#${uid}` : "–"), technique: (id) => get("techniques", id)?.name ?? `#${id}`, item: (id) => (id ? get("items", id)?.name ?? `#${id}` : "–"),
      opponent: (n) => teams.get(n) ?? `#${n}`, formation: (id) => book.formations[id - 1] ?? "–", kit: (k) => kits.get(k) ?? "–", music: (id) => music.get(id) ?? "", eachHalf: book.game === "ie3",
    };
  }, [book, list, get]);
  const total = kinds.reduce((n, k) => n + changed[k].size, 0);
  if (!total) return <Empty icon="pen" title={t("editor.noChange")} text={t("editor.noChangeText")} />;

  const show = <K extends Kind>(kind: K, id: number): { name: string; note?: string; face?: number; icon?: FilledName; to?: EditorTarget } => {
    const r = get(kind, id);
    const as = <T extends Kind>(k: T) => ((kind as Kind) === k ? (r as unknown as Tables[T] | undefined) : undefined);
    const player = as("players"), team = as("teams"), match = as("matches"), rule = as("rules"), move = as("techniques"), item = as("items"), shop = as("shops");
    if (player) return { name: player.name, note: player.position && t(`editor.positions.${player.position}`), face: player.uid, to: { tab: "players", id } };
    if (team) return { name: team.name, face: faceOf(team), icon: "pitch", to: { tab: "teams", id } };
    if (match) return { name: names.opponent(match.opponent), note: t("editor.matchNumber", { number: match.number }), icon: "ball", to: { tab: "matches", id } };
    if (rule) { const of = list("matches").filter((m) => m.rule === id); return { name: t("editor.toWin"), note: of.length === 1 ? t("editor.matchNumber", { number: of[0].number }) : of.length ? t("editor.usedBy", { matches: of.slice(0, 4).map((m) => m.number).join(", ") + (of.length > 4 ? "…" : "") }) : "", icon: "trophy", to: of[0] && { tab: "matches", id: of[0].id } }; }
    if (move) return { name: move.name, note: t(`editor.kinds.${move.kind}`), icon: moveIcons[move.kind], to: { tab: "moves", id } };
    if (item) return { name: item.name, note: t(`editor.itemKinds.${item.kind}`), icon: itemIcons[item.kind], to: { tab: "shops", id: -1 } };
    if (shop) return { name: shop.name || `#${id}`, icon: "shop", to: { tab: "shops", id } };
    const of = list("teams").find((x) => x.formation === id);
    return { name: names.formation(id), note: of?.name, icon: "pitch", to: of && { tab: "teams", id: of.id } };
  };
  const row = (kind: Kind, id: number) => {
    const s = show(kind, id), now = get(kind, id), old = before(kind, id);
    const list = now && old ? differences(kind, old, now, t, names) : [];
    return (
      <div className="ed-change" key={id}>
        {s.face ? <Face uid={s.face} /> : <span className="face"><Icon name={s.icon ?? "pen"} /></span>}
        <div className="ed-change-who"><b>{s.name}</b><small>{s.note}</small></div>
        <div className="ed-change-what">{list.map((d, i) => <span key={i}><small>{d.label}</small>{d.before && <s>{d.before}</s>}<b>{d.after}</b></span>)}{!list.length && <small>{t("editor.elsewhere")}</small>}</div>
        {unsaved(kind, id) && <Tag tone="warn" size="sm">{t("editor.unsaved")}</Tag>}
        {s.to && <Sk size="sm" icon="pen" onClick={() => go(s.to!)}>{t("editor.open")}</Sk>}
        {book.original[kind].some((x) => x.id === id) || unsaved(kind, id) ? <Sk size="sm" icon="refresh" title={t("editor.reset")} onClick={() => reset(kind, id)}>{t("editor.takeBack")}</Sk> : null}
      </div>
    );
  };
  return (
    <div className="wk-body ed-changes">
      <div className="vp ed-panel ed-shop-head"><p className="ed-note">{t("editor.scopeNote")}{book.game === "ie3" && ` ${t("editor.ie3Private")}`}</p><Sk size="sm" icon="refresh" onClick={onResetAll}>{t("editor.resetAll")}</Sk></div>
      <div className="vp ed-fill">{kinds.filter((k) => changed[k].size > 0).map((k) => <Group key={k} title={t(k === "techniques" ? "wiki.moves" : `editor.${k}`)} count={changed[k].size}><div className="lns">{[...changed[k]].map((id) => row(k, id))}</div></Group>)}</div>
    </div>
  );
}
