import { launchLabel, type LaunchPhase } from "../lib/gameLaunch";
import { Fragment, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, Chapters, Empty, PageTitle, Sk, Tag } from "../components/ui";
import { Icon } from "../icons/Icon";
import { PrivateFolder } from "../components/PrivateFolder";
import { MobileDetailBack } from "../components/MobileDetailBack";
import { isMobileLayout, revealMobile } from "../lib/mobile";
import { Art } from "../lib/art";
import { MoreActions } from "../components/MoreActions";
import { ago, isOtherVersion, playTime, saveName, saveNameParts, saveOrigin, withTeam } from "../lib/format";
import { rulesFor, unlockedCount } from "../data/achievements";
import type { Game, Save } from "../data/types";
import { usePageKeys } from "../lib/nav";
import { openFolder } from "../data/source";
import { is3ds } from "../lib/cartridges";
import { DamagedSaves, QuickSavesOnly, sharedTeamsShown } from "../components/SaveFiles";
import { SaveEditButton } from "../components/SaveEditor";
import { CloudSaves } from "../components/account/CloudSaves";

type Sort = "recent" | "chapter" | "level";
const sorters: Record<Sort, (a: Save, b: Save) => number> = {
  recent: (a, b) => b.lastPlayed.localeCompare(a.lastPlayed),
  chapter: (a, b) => b.chapter - a.chapter,
  level: (a, b) => b.level - a.level,
};

export interface SaveActions { onImport: () => void; onDuplicate: (id: string) => void; onRename: (id: string) => void; onBackups: (id: string) => void; onExport: (id: string) => void; onTeams: (id: string) => void; onDelete: (id: string) => void }

export function Saves({ game, saves, current, running, playPhase, onPick, onPlay, onNew, actions, damaged, onRepair, deleted, states, onFiles }: {
  /** Damaged saves that a copy can bring back, and what does it. */
  damaged: number; onRepair: () => void;
  game: Game; saves: Save[]; current: string; running: boolean; playPhase?: LaunchPhase; onPick: (id: string) => void; onPlay: () => void; onNew: () => void; actions: SaveActions;
  /** How many deleted saves and quick saves there are; `onFiles` opens their list. */
  deleted: number; states: number; onFiles: (which: "deleted" | "states") => void;
}) {
  const { t, i18n } = useTranslation();
  const ctr = is3ds(game);
  const [sort, setSort] = useState<Sort>("recent");
  const s = saves.find((x) => x.id === current) ?? saves[0];
  const when = (x: Save) => ago(t, x.lastPlayed, i18n.language);
  const name = (x: Save) => saveName(t, x);
  const origin = (x: Save) => saveOrigin(t, x.code, game.id);
  // The version's own saves first; those made by another cartridge after, under « Other versions ».
  const all = [...saves].sort(sorters[sort]);
  const others = all.filter((x) => isOtherVersion(x, game.id));
  const sorted = [...all.filter((x) => !isOtherVersion(x, game.id)), ...others];
  // The list scrolls: the chosen save stays in sight when the keys or the controller move it.
  const tapDetail = useRef<string | null>(null);
  useEffect(() => {
    if (tapDetail.current === s.id) {
      tapDetail.current = null;
      revealMobile(".saves-page > .detail");
    } else document.querySelector(".save-row.picked")?.scrollIntoView({ block: "nearest" });
  }, [s.id, sort]);
  const pick = (x: Save) => {
    if (isMobileLayout()) {
      if (x.id === s.id) revealMobile(".saves-page > .detail");
      else tapDetail.current = x.id;
    }
    onPick(x.id);
  };
  const step = (d: number) => { const next = sorted[sorted.findIndex((x) => x.id === s.id) + d]; if (!next) return false; onPick(next.id); return true; };
  usePageKeys({ a: onPlay, x: () => actions.onDuplicate(s.id), up: () => step(-1), down: () => step(1) });
  const tag = (x: Save) => (
    <>
      {origin(x) && <Tag tone="region" title={t("saves.originTitle", { code: x.code })}>{origin(x)}</Tag>}
      {x.marks?.modified && <Tag tone="warn" title={t("saves.markModifiedTitle")}>{t("saves.markModified")}</Tag>}
      {x.marks?.imported && <Tag tone="warn" title={t("saves.markImportedTitle")}>{t("saves.markImported")}</Tag>}
      {x.randomizer && <Tag tone="info" title={t("saves.randomizerTitle")}><Icon name="dice" /> {t("saves.randomizer", { seed: x.randomizer })}</Tag>}
    </>
  );
  return (
    <>
      <PageTitle title={t("saves.title")}>{t("home.count", { count: saves.length })}</PageTitle>
      <div className="tools saves-tools">
        {(["recent", "chapter", "level"] as Sort[]).map((k) => (
          <Sk key={k} size="sm" icon={k === "recent" ? "clock" : undefined} on={sort === k} onClick={() => setSort(k)}>{t(`saves.${k}`)}</Sk>
        ))}
        <Sk size="sm" icon="ball" disabled={running} onClick={onNew}>{t("home.newFile")}</Sk>
      </div>
      <div className="page split saves-page">
        <div className="list">
          <DamagedSaves count={damaged} running={running} onRepair={onRepair} />
          {sorted.map((x) => (
            <Fragment key={x.id}>
            {x === others[0] && <div className="list-sep" title={t("saves.otherVersionsHint")}>{t("saves.otherVersions")}</div>}
            <button className={`row save-row${x.id === s.id ? " picked" : ""}`} onClick={() => pick(x)} onDoubleClick={onPlay}>
              <Art id={x.art} className="thumb-row" />
              <div><b className="nm2" title={name(x)}><span>{saveNameParts(t, x)[0]}</span>{saveNameParts(t, x)[1] && <em>{saveNameParts(t, x)[1]}</em>}</b><div className="sub chips-line">{tag(x)}<span className="tx-cut">{[x.team, x.location, playTime(t, x.playMinutes), when(x)].filter(Boolean).join(" · ")}</span></div></div>
              <Chapters done={x.chapter} />
              <div className="n"><small>{t("home.level")}</small>{x.level}</div>
            </button>
            </Fragment>
          ))}
          <button className="drop" onClick={actions.onImport}><Icon name="import" /> {t(ctr ? "saves.import" : "saves.importSav")}</button>
          <div className="list-tools">
            <PrivateFolder label={t("saves.openFolder")} onOpen={() => void openFolder("saves")} />
            {states > 0 && <Sk size="sm" icon="bolt" onClick={() => onFiles("states")}>{t("saves.states.button", { count: states })}</Sk>}
            {deleted > 0 && <Sk size="sm" icon="refresh" onClick={() => onFiles("deleted")}>{t("saves.deletedButton", { count: deleted })}</Sk>}
          </div>
          {ctr && <p className="opt-note">{t("saves.foldersNote", { folder: `saves/${game.stem ?? "ie3"}/` })}</p>}
          <CloudSaves key={game.id} game={game} selected={s} running={running} />
        </div>
        <div className="vp detail">
          <MobileDetailBack target=".saves-page > .list" />
          <Art id={s.art} className="img" sharp="focus">
            <div className="nm"><span>{[t("saves.selected"), s.location].filter(Boolean).join(" · ")}</span><b>{name(s)}</b>{tag(s)}</div>
          </Art>
          <div className="stats">
            <div><small>{t("saves.level")}</small><b>{s.level}</b></div>
            <div><small>{t("saves.members")}</small><b>{s.members}</b></div>
            <div><small>{t("saves.time")}</small><b>{playTime(t, s.playMinutes)}</b></div>
            <div><small>{t("saves.achievements")}</small><b>{unlockedCount(s, game.game)}/{rulesFor(game.game).length}</b></div>
          </div>
          <div className="row2">{withTeam(t, "saves.team", s.team, { when: when(s) })}<b>{t("saves.chapterOf", { chapter: s.chapter })}{ctr && s.finished ? " ★" : ""}</b></div>
          <Chapters done={s.chapter} />
          <div className="actions">
            <Act compact label={t(launchLabel(playPhase, "saves.play", running))} busy={running} onClick={onPlay} />
            <Sk size="lg" icon="copy" onClick={() => actions.onDuplicate(s.id)}>{t("saves.duplicate")}</Sk>
            <SaveEditButton save={s} gameCode={game.id} running={running} unchecked={!ctr && game.editor === false} />
            <MoreActions items={[
              { icon: "pen", label: t("saves.rename"), onClick: () => actions.onRename(s.id) },
              { icon: "clock", label: t("backups.title"), onClick: () => actions.onBackups(s.id) },
              { icon: "export", label: t("saves.export"), onClick: () => actions.onExport(s.id) },
              ...(!sharedTeamsShown(ctr) ? [] : [{ icon: "person" as const, label: t("saves.teams.title"), onClick: () => actions.onTeams(s.id) }]),
              { icon: "trash", label: t("saves.delete"), red: true, onClick: () => actions.onDelete(s.id) },
            ]} />
          </div>
        </div>
      </div>
    </>
  );
}

/** Saves tab of a Nintendo 3DS game without a save: a new game, an import, what was deleted. */
export function NoSave3ds({ game, damaged, onRepair, quick, running, playPhase, onPlay, onImport, states, deleted, onFiles }: {
  game: Game; running: boolean; playPhase?: LaunchPhase; onPlay: () => void; onImport: () => void;
  /** Damaged saves that a copy can bring back, and what does it. */
  damaged: number; onRepair: () => void;
  /** The quick saves the game still loads (`QuickSavesOnly`). */
  quick: number;
  /** How many deleted saves and quick saves there are; `onFiles` opens their list. */
  deleted: number; states: number; onFiles: (which: "deleted" | "states") => void;
}) {
  const { t } = useTranslation();
  usePageKeys({ a: onPlay });
  return (
    <>
      <PageTitle title={t("saves.title")} />
      <div className="page nosave">
        <DamagedSaves count={damaged} running={running} onRepair={onRepair} />
        <QuickSavesOnly count={quick} onOpen={() => onFiles("states")} />
        <Empty icon="save" title={t("empty.savesTitle")} text={t("empty.saves3ds")}
          action={<div className="empty-actions">
            <Act compact label={t(launchLabel(playPhase, "home.newGame", running))} busy={running} onClick={onPlay} />
            <Sk size="sm" icon="import" onClick={onImport}>{t("saves.import")}</Sk>
            {!quick && states > 0 && <Sk size="sm" icon="bolt" onClick={() => onFiles("states")}>{t("saves.states.button", { count: states })}</Sk>}
            {deleted > 0 && <Sk size="sm" icon="refresh" onClick={() => onFiles("deleted")}>{t("saves.deletedButton", { count: deleted })}</Sk>}
            <PrivateFolder label={t("saves.openFolder")} onOpen={() => void openFolder("saves")} />
          </div>} />
        <CloudSaves key={game.id} game={game} selected={undefined} running={running} />
      </div>
    </>
  );
}
