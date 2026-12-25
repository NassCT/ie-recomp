// Mods › Randomizer: a seed and options make a data mod from the player's cartridge (Rust:
// randomizer.rs), installed and enabled for the version played. Solo only: the Mods page is not
// part of the Multiplayer side.
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, More, Sk, Tag, Toggle } from "./ui";
import { Icon } from "../icons/Icon";
import type { Mod } from "../data/types";
import { randomizerGenerate, randomizerSpoiler, type RandomizerResult } from "../data/source";
import { OPTIONS, OPTIONS_3DS, SEED_MAX, defaultOptions, defaultOptions3ds, isChaos, needs, optionWords, randomSeed, seedOk, type AnyOption, type Options, type Options3ds } from "../lib/randomizer";

type Props = {
  /** The mods of the version played: the randomizer mod turned on, if any, is shown. */
  mods: Mod[];
  /** Inazuma Eleven 3: its own options (Rust randomizer_3ds.rs). */
  ie3?: boolean;
  /** A mod was made: the list is read again. */
  onGenerated: (r: RandomizerResult) => void;
  onError: (e: unknown) => void;
};

export function Randomizer({ mods, ie3 = false, onGenerated, onError }: Props) {
  const { t } = useTranslation();
  const current = mods.find((m) => m.enabled && m.randomizer);
  const [seed, setSeed] = useState(() => current?.randomizer ?? randomSeed());
  const [opt, setOpt] = useState<Options>(defaultOptions);
  const [opt3, setOpt3] = useState<Options3ds>(defaultOptions3ds);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<RandomizerResult | null>(null);
  const [spoiler, setSpoiler] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const ok = seedOk(seed);

  const options: readonly AnyOption[] = ie3 ? OPTIONS_3DS : OPTIONS;
  const on = (ie3 ? opt3 : opt) as Record<AnyOption, boolean>;
  const set = (o: AnyOption, v: boolean) => (ie3 ? setOpt3((x) => ({ ...x, [o]: v })) : setOpt((x) => ({ ...x, [o]: v })));
  const generate = () => {
    if (!ok || busy) return;
    setBusy(true);
    setSpoiler(null);
    randomizerGenerate(seed.trim(), ie3 ? opt3 : opt)
      .then((r) => { setDone(r); onGenerated(r); })
      .catch(onError)
      .finally(() => setBusy(false));
  };
  const spoilerOf = done?.id ?? current?.id;
  const toggleSpoiler = () => {
    if (spoiler !== null) { setSpoiler(null); return; }
    if (spoilerOf) randomizerSpoiler(spoilerOf).then(setSpoiler).catch(onError);
  };
  const copy = () => { void navigator.clipboard?.writeText(seed.trim()).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1500); }).catch(() => {}); };

  const row = (o: AnyOption) => {
    const need = needs(o);
    const off = !!need && !on[need];
    return (
      <label key={o} className={`rando-opt${off ? " off" : ""}`}>
        <Toggle on={on[o]} onChange={(v) => set(o, v)} />
        <span><b>{t(`${optionWords(o, ie3)}.name`)}</b><small>{t(`${optionWords(o, ie3)}.help`)}</small></span>
      </label>
    );
  };

  return (
    <div className="page rando-page">
      <div className="rando-main">
        <p className="rando-intro">{t(ie3 ? "randomizer.intro3ds" : "randomizer.intro")}</p>
        <div className="rando-seed">
          <label htmlFor="rando-seed"><b>{t("randomizer.seed")}</b></label>
          <div className="rando-seed-line">
            <input id="rando-seed" className={`field${ok ? "" : " bad"}`} value={seed} maxLength={SEED_MAX * 2} spellCheck={false} autoComplete="off"
              aria-invalid={!ok} onChange={(e) => { setSeed(e.target.value); setDone(null); }} onKeyDown={(e) => { if (e.key === "Enter") generate(); }} />
            <Sk icon="dice" className="icon-only" title={t("randomizer.dice")} onClick={() => { setSeed(randomSeed()); setDone(null); }} />
            <Sk icon={copied ? "check" : "copy"} className="icon-only" title={t(copied ? "randomizer.copied" : "randomizer.copy")} disabled={!ok} onClick={copy} />
          </div>
          <small className={ok ? "" : "bad"}>{ok ? t("randomizer.seedHelp", { max: SEED_MAX }) : t("randomizer.badSeed", { max: SEED_MAX })}</small>
        </div>
        <h2>{t("randomizer.options")}</h2>
        <div className="rando-opts">{options.filter((o) => !isChaos(o)).map(row)}</div>
        <More tone="warn" label={<>{t("randomizer.chaos")}{options.some((o) => isChaos(o) && on[o]) && <Tag tone="warn" size="sm">{options.filter((o) => isChaos(o) && on[o]).length}</Tag>}</>}>
          <div className="warn rando-chaos-warn"><Icon name="bolt" /> {t("randomizer.chaosWarn")}</div>
          <div className="rando-opts">{options.filter(isChaos).map(row)}</div>
        </More>
      </div>
      <aside className="rando-side">
        {current && <div className="rando-current"><Icon name="check" /> {t("randomizer.current", { seed: current.randomizer })}</div>}
        <Act compact icon="dice" label={t(busy ? "randomizer.generating" : "randomizer.generate")} busy={busy} disabled={!ok} onClick={generate} />
        <p className="rando-note"><Icon name="info" /> {t("randomizer.newGame")}</p>
        <p className="rando-note"><Icon name="mods" /> {t("randomizer.othersOff")}</p>
        {done && (
          <div className="rando-done" role="status">
            <b>{t("randomizer.done", { name: done.name })}</b>
            <small>{ie3
              ? t("randomizer.changed3ds", { players: done.changed.players ?? 0, techniques: done.changed.techniques ?? 0, teams: done.changed.teams ?? 0, shops: done.changed.shops ?? 0 })
              : t("randomizer.changed", { players: done.changed.players ?? 0, teams: done.changed.teams ?? 0, shops: done.changed.shops ?? 0 })}</small>
          </div>
        )}
        {spoilerOf && (
          <div className="rando-spoiler">
            <Sk size="sm" icon="news" on={spoiler !== null} onClick={toggleSpoiler}>{spoiler !== null ? t("randomizer.spoilerHide") : t("randomizer.spoilerShow")}</Sk>
            <small>{t("randomizer.spoilerWarn")}</small>
            {spoiler !== null && <pre className="rando-spoiler-text" tabIndex={0} aria-label={t("randomizer.spoiler")}>{spoiler}</pre>}
          </div>
        )}
      </aside>
    </div>
  );
}
