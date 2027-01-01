// A match of the story: against whom, at what level, how it is won, and what surrounds it.
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Chip, Face } from "../../components/game";
import { More, Sk, Tag, Toggle } from "../../components/ui";
import type { FilledName } from "../../icons/Icon";
import type { Match, Objective, Rule } from "../../data/types";
import { countMatters, firstHalf, OBJECTIVES, withKind, blocksStory } from "../../lib/editorRules";
import { sameValue } from "../../lib/editor3ds";
import { Group } from "../wiki/parts";
import { useEditing } from "./context";
import { Choice, EditorBack, EntryColumn, faceOf, Field, Num, Range, Reset, unnamed, useChoosing, useWorld } from "./parts";

const goalIcons: Record<number, FilledName> = { 1: "ball", 6: "trophy", 7: "shield", 8: "boot" };

export function MatchesTab({ gameCode }: { gameCode: string }) {
  const { t } = useTranslation();
  const { book, list, get, before, edit, reset, changed, at, pick, go } = useEditing();
  const all = list("matches"), teams = list("teams");
  // The team of each number: IE3 teams carry their number directly; DS lists align with teams.
  const teamOf = useMemo(() => {
    const byNumber = new Map<number, (typeof teams)[number]>();
    for (const x of teams) if (x.number !== undefined && !byNumber.has(x.number)) byNumber.set(x.number, x);
    const byName = new Map(teams.map((x) => [before("teams", x.id)?.name ?? x.name, x]));
    const m = new Map<number, (typeof teams)[number]>();
    book.opponents.forEach(([n, name], i) => {
      const x = byNumber.get(n) ?? (book.opponents.length === teams.length ? teams[i] : teams.find((y) => y.name === name) ?? byName.get(name));
      if (x && !m.has(n)) m.set(n, x);
    });
    return m;
  }, [book, teams, before]);
  const named = useMemo(() => new Map([...book.opponents].reverse().map(([n, name]) => [n, teamOf.get(n)?.name ?? name])), [book, teamOf]);
  const nameOf = (n: number) => named.get(n) ?? `#${n}`;
  const world = useWorld(gameCode);
  // The same team comes in several matches: what tells them apart is when each is played.
  const moments = useMemo(() => new Map(world?.scenes?.map((x) => [x.id, x.chapter])), [world]);
  const momentOf = (x: Match) => {
    const chapter = moments.get(x.id), later = (before("matches", x.id) ?? x).start_half === 2 ? t("editor.fromHalf") : "";
    const when = chapter ? t("editor.chapter", { number: chapter }) : moments.size ? t("editor.offStory") : "";
    return [when, later].filter(Boolean).join(", ");
  };
  const entries = useMemo(() => all.map((m) => ({ id: m.id, sub: [t("editor.matchNumber", { number: m.number }), momentOf(m)].filter(Boolean).join(" · "), name: named.get(m.opponent) ?? `#${m.opponent}`, uid: faceOf(teamOf.get(m.opponent)) ?? 0, words: `${m.number}`, mine: changed.matches.has(m.id) || changed.rules.has(m.rule), hidden: unnamed(named.get(m.opponent) ?? ""),
    note: <em>{m.level || "–"}</em> })), [all, named, teamOf, changed, moments, t]); // eslint-disable-line react-hooks/exhaustive-deps
  const m = (at.id !== undefined && get("matches", at.id)) || all.find((x) => !unnamed(nameOf(x.opponent))) || all[0];
  const [choosing, choose] = useChoosing<true>(m?.id);
  const foes = useMemo(() => [...named].map(([n, name]) => ({ id: n, name, uid: faceOf(teamOf.get(n)), hidden: unnamed(name) })), [named, teamOf]);
  if (!m) return <p className="note">{t("editor.none")}</p>;
  const was = before("matches", m.id) ?? m;
  const set = (field: string, change: (x: Match) => void) => edit("matches", m.id, change, field);
  const original = (x: Match) => before("matches", x.id) ?? x;
  const rule = get("rules", m.rule), foe = teamOf.get(m.opponent);
  /** What can only be that of a match of the game: each once, under the first match that has it. */
  const like = (key: "field" | "script" | "rule" | "music_sr", no?: string) => {
    const seen = new Map<number, string>();
    if (no) seen.set(0, no);
    for (const x of all) {
      const g = original(x), v = g[key] ?? 0;
      if (!seen.has(v)) seen.set(v, t("editor.likeMatch", { number: g.number, opponent: nameOf(g.opponent) }));
    }
    if (!seen.has(m[key] ?? 0)) seen.set(m[key] ?? 0, "–");
    return [...seen];
  };
  const tracks = [...new Set([m.music, ...all.map((x) => original(x).music)])].map((n) => [n, book.music.find(([k]) => k === n)?.[1] ?? t("editor.likeMatch", { number: original(all.find((x) => original(x).music === n) ?? m).number, opponent: nameOf(original(all.find((x) => original(x).music === n) ?? m).opponent) })] as const);
  const more = m.field !== was.field || m.script !== was.script || m.rule !== was.rule || m.music_sr !== was.music_sr;
  // Match editor_3ds_tables.rs: saving switches the script only if the player kept the game's (or KEEP_SCRIPT) and a friendly script exists.
  const autoScript = (() => {
    if (book.game !== "ie3" || (m.opponent === was.opponent && (m.rule >= 80) === (was.rule >= 80))) return false;
    if (m.script !== was.script && m.script !== 0xffffffff) return false;
    const four = m.rule >= 80;
    const counts = new Map<number, number>();
    for (const x of all) {
      const g = original(x);
      if ((g.rule >= 80) === four) counts.set(g.script, (counts.get(g.script) ?? 0) + 1);
    }
    let usual: number | undefined, best = 1;
    for (const [s, n] of counts) if (n > best || (n === best && usual !== undefined && s > usual)) { usual = s; best = n; }
    return usual !== undefined && usual !== m.script;
  })();

  const checked = book.game !== "ie1"; // « keeps players you recruited » was seen in a match of IE2 and of IE3

  return (
    <div className="wk-body ed-body">
      {choosing ? <EntryColumn key="foes" name="foes" kind="teams" label={t("wiki.findTeam")} entries={foes} on={m.opponent} choosing={{ title: t("editor.pickOpponent"), onClose: () => choose(null) }} onPick={(n) => { set("", (x) => { x.opponent = n; }); choose(null); }} />
        : <EntryColumn key="matches" name="matches" kind="matches" label={t("wiki.findTeam")} entries={entries} on={m.id} onPick={(id) => pick(id)} />}
      <div className="ed-stack ed-record" tabIndex={-1} key={m.id}>
        <EditorBack />
        <div className="vp ed-versus">
          <Face uid={faceOf(foe) ?? 0} /><div><small>{[t("editor.matchNumber", { number: m.number }), momentOf(m)].filter(Boolean).join(" · ")}</small><h2>{nameOf(m.opponent)}</h2></div>
          <span className="ed-versus-do"><Sk size="sm" icon="pitch" on={!!choosing} onClick={() => choose(choosing ? null : true)}>{t("editor.pickOpponent")}</Sk>
          {foe && <Sk size="sm" icon="pen" onClick={() => go({ tab: "teams", id: foe.id })}>{t("editor.openTeam")}</Sk>}
          <Reset kind="matches" id={m.id} /></span>
        </div>
        {autoScript && <p className="ed-note">{t("editor.ie3OpponentScript")}</p>}
        <div className="ed-halves">
          <div className="vp ed-panel">
            <Group title={t("editor.opponentLevel")}>
              <div className="ed-level"><Num value={m.level} min={1} max={99} label={t("editor.opponentLevel")} changed={m.level !== was.level} onChange={(n) => set("level", (x) => { x.level = n; })} />
                <Range values={[m.level]} before={[was.level]} min={1} max={99} labels={[t("editor.opponentLevel")]} onChange={(_, n) => set("level", (x) => { x.level = n; })} />
                <small>{m.level !== was.level && t("editor.was", { value: was.level || "–" })}</small></div>
              {was.level === 0 && <p className="ed-note">{t("editor.levelByStory")}</p>}
            </Group>
            {rule?.objectives && rule.first_half !== undefined && rulePart(rule)}
          </div>
          <div className="vp ed-panel">
            <Group title={t("editor.around")}>
              <Field label={t("editor.music")} changed={m.music !== was.music}><Choice value={m.music} options={tracks} onChange={(v) => set("", (x) => { x.music = Number(v); })} /></Field>
              <div className="ed-switch"><span>{t("editor.vsScreen")}</span><Toggle on={m.vs_screen} label={t("editor.vsScreen")} onChange={(on) => set("", (x) => { x.vs_screen = on; })} /></div>
              <div className="ed-switch"><span>{t("editor.secondHalfStart")}</span><Toggle on={m.start_half === 2} label={t("editor.secondHalfStart")} onChange={(on) => set("", (x) => { x.start_half = on ? 2 : 1; })} /></div>
              <div className="ed-switch" title={checked ? undefined : t("editor.experimentalHint")}><span>{t("editor.keepRecruited")}{!checked && <> <Tag tone="warn" size="sm">{t("editor.experimental")}</Tag></>}</span><Toggle on={m.keep_recruited} label={t("editor.keepRecruited")} onChange={(on) => set("", (x) => { x.keep_recruited = on; })} /></div>
              <p className="ed-note">{t("editor.keepRecruitedHint")}</p>
              <More label={t("editor.more")} open={more}>
                {book.game === "ie1" && <Field label={t("editor.musicSr")} changed={m.music_sr !== was.music_sr}><Choice value={m.music_sr ?? 0} options={like("music_sr", t("editor.noMusicSr"))} onChange={(v) => set("", (x) => { x.music_sr = Number(v); })} /></Field>}
                <Field label={t("editor.field")} changed={m.field !== was.field}><Choice value={m.field} options={like("field")} onChange={(v) => set("", (x) => { x.field = Number(v); })} /></Field>
                <Field label={t("editor.script")} changed={m.script !== was.script}><Choice value={m.script} options={like("script")} onChange={(v) => set("", (x) => { x.script = Number(v); })} /></Field>
                <Field label={t("editor.rule")} changed={m.rule !== was.rule}><Choice value={m.rule} options={like("rule")} onChange={(v) => set("", (x) => { x.rule = Number(v); })} /></Field>
              </More>
            </Group>
          </div>
        </div>
      </div>
    </div>
  );

  /** What each side must do and the first half: they belong to the rule, which other matches may have too. */
  function rulePart(rule: Rule) {
    const sides = rule.objectives!, half = rule.first_half!, old = before("rules", rule.id) ?? rule;
    const setR = (field: string, change: (x: Rule) => void) => edit("rules", rule.id, change, field);
    const others = all.filter((x) => x.rule === rule.id && x.id !== m!.id).map((x) => x.number);
    const goal = (side: 0 | 1) => {
      const o = sides[side], to = (n: Objective) => setR(`goal${side}`, (x) => { x.objectives![side] = n; });
      return (
        <div className={`ed-goal${sameValue(o, old.objectives?.[side]) ? "" : " changed"}`}><span>{t(side ? "editor.sideOpponent" : "editor.sideYou")}</span>
          <div className="chips">{Object.entries(OBJECTIVES).filter(([k]) => o.kind === Number(k) || !blocksStory(book.game, rule.id, Number(k))).map(([k, { key }]) => <Chip key={k} icon={goalIcons[Number(k)]} on={o.kind === Number(k)} title={t(`editor.objectiveHelp.${key}`, { count: withKind(o, Number(k)).count })} onClick={() => o.kind !== Number(k) && to(withKind(o, Number(k)))}>{t(`editor.objectives.${key}`)}</Chip>)}</div>
          {countMatters(o.kind) && <Field label={t(o.kind === 8 ? "editor.objectiveSteals" : "editor.objectiveGoals")}><Num value={o.count} min={1} max={99} label={t(o.kind === 8 ? "editor.objectiveSteals" : "editor.objectiveGoals")} onChange={(n) => to({ ...o, count: n })} /></Field>}</div>
      );
    };
    return (
      <Group title={t("editor.toWin")} side={changed.rules.has(rule.id) && <Chip onClick={() => reset("rules", rule.id)}>{t("editor.reset")}</Chip>}>
        {goal(0)}{goal(1)}
        <div className="ed-goal"><span>{t(book.game === "ie3" ? "editor.eachHalf" : "editor.firstHalf1")}</span><div className="ed-time">
          <Num value={Math.floor(half / 60)} min={1} max={1092} label={t("editor.minutes")} changed={Math.floor(half / 60) !== Math.floor(old.first_half! / 60)} onChange={(n) => setR("half", (x) => { x.first_half = firstHalf(n * 60 + (half % 60)); })} />{t("editor.minutes")}
          <Num value={half % 60} max={59} label={t("editor.seconds")} changed={half % 60 !== old.first_half! % 60} onChange={(n) => setR("half", (x) => { x.first_half = firstHalf(Math.floor(half / 60) * 60 + n); })} />{t("editor.seconds")}</div></div>
        {sides.some((o) => blocksStory(book.game, rule.id, o.kind)) && <p className="ed-note">{t("editor.objectiveBlocks")}</p>}
        {rule.objective && <p className="ed-note">{t("editor.ruleText")}{t("editor.colon")}« {rule.objective} ». {t("editor.ruleTextNote")}</p>}
        {others.length > 0 && <p className="ed-note">{t("editor.ruleShared", { matches: others.slice(0, 6).join(", ") + (others.length > 6 ? "…" : ""), count: others.length })}</p>}
      </Group>
    );
  }
}
