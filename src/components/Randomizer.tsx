// Mods › Randomizer: a seed and options make a data mod from the player's cartridge (Rust:
// randomizer.rs), installed and enabled for the version played. Solo only: the Mods page is not
// part of the Multiplayer side.
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Act, More, Sk, Tag, Toggle } from "./ui";
import { Icon } from "../icons/Icon";
import { TableToolsNotice } from "./TableToolsNotice";
import type { MobileCartridgeLink } from "./MobileCartridge";
import type { Mod } from "../data/types";
import { randomizerGenerate, randomizerSpoiler, type RandomizerResult } from "../data/source";
import { OPTIONS, OPTIONS_3DS, SEED_MAX, defaultOptions, defaultOptions3ds, isChaos, needs, optionWords, randomSeed, seedOk, type AnyOption, type Options, type Options3ds, type TableToolState } from "../lib/randomizer";

type Props = {
  /** The exact edition selected when this Randomizer was mounted. */
  gameCode: string;
  /** The mods of the version played: the randomizer mod turned on, if any, is shown. */
  mods: Mod[];
  /** Inazuma Eleven 3: its own options (Rust randomizer_3ds.rs). */
  ie3?: boolean; toolState?: TableToolState; cartridgeLink?: MobileCartridgeLink; onPrepare?: () => void;
  /** A mod was made: the list is read again. */
  onGenerated: (r: RandomizerResult) => void;
  onError: (e: unknown) => void;
};

export function Randomizer({ gameCode, mods, ie3 = false, toolState = "ready", cartridgeLink, onPrepare, onGenerated, onError }: Props) {
  const { t } = useTranslation();
  const current = mods.find((m) => m.enabled && m.randomizer);
  const [seed, setSeed] = useState(() => current?.randomizer ?? randomSeed());
  const [opt, setOpt] = useState<Options>(defaultOptions);
  const [opt3, setOpt3] = useState<Options3ds>(defaultOptions3ds);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<RandomizerResult | null>(null);
  const [spoiler, setSpoiler] = useState<string | null>(null);
  const [copyStatus, setCopyStatus] = useState<"copied" | "select" | null>(null);
  const [spoilerBusy, setSpoilerBusy] = useState(false);
  const generating = useRef(false);
  const mounted = useRef(true);
  const seedInput = useRef<HTMLInputElement>(null);
  const copyTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const spoilerTurn = useRef(0);
  const spoilerReading = useRef(false);
  const copyTurn = useRef(0);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; spoilerTurn.current++; copyTurn.current++; if (copyTimer.current !== null) clearTimeout(copyTimer.current); };
  }, []);
  const ok = seedOk(seed);

  const options: readonly AnyOption[] = ie3 ? OPTIONS_3DS : OPTIONS;
  const on = (ie3 ? opt3 : opt) as Record<AnyOption, boolean>;
  const clearSpoiler = () => { spoilerTurn.current++; spoilerReading.current = false; setSpoiler(null); setSpoilerBusy(false); };
  const clearResult = () => { setDone(null); clearSpoiler(); copyTurn.current++; setCopyStatus(null); };
  const set = (o: AnyOption, v: boolean) => {
    if (generating.current) return;
    clearResult();
    if (ie3) setOpt3((x) => ({ ...x, [o]: v }));
    else setOpt((x) => ({ ...x, [o]: v }));
  };
  const changeSeed = (value: string) => {
    if (generating.current) return;
    setSeed(value); clearResult();
  };
  const generate = () => {
    // React's busy state may not have committed yet after a tap/IME action.
    if (toolState !== "ready") return;
    if (!ok || generating.current) return;
    generating.current = true;
    setBusy(true); clearSpoiler(); setDone(null);
    randomizerGenerate(seed.trim(), { ...(ie3 ? opt3 : opt) }, gameCode)
      .then((r) => { if (mounted.current) setDone(r); onGenerated(r); })
      .catch(onError)
      .finally(() => { generating.current = false; if (mounted.current) setBusy(false); });
  };
  const spoilerOf = done?.id ?? current?.id;
  useEffect(() => { clearSpoiler(); }, [spoilerOf]);
  const toggleSpoiler = () => {
    if (spoiler !== null) { clearSpoiler(); return; }
    if (!spoilerOf || spoilerReading.current || generating.current) return;
    spoilerReading.current = true;
    const turn = ++spoilerTurn.current;
    setSpoilerBusy(true);
    randomizerSpoiler(spoilerOf, gameCode)
      .then((text) => { if (mounted.current && spoilerTurn.current === turn) setSpoiler(text); })
      .catch((e) => { if (mounted.current && spoilerTurn.current === turn) onError(e); })
      .finally(() => { if (mounted.current && spoilerTurn.current === turn) { spoilerReading.current = false; setSpoilerBusy(false); } });
  };
  const copy = async () => {
    if (!ok) return;
    if (copyTimer.current !== null) clearTimeout(copyTimer.current);
    const turn = ++copyTurn.current;
    try {
      if (!navigator.clipboard) throw new Error("clipboard unavailable");
      await navigator.clipboard.writeText(seed.trim());
      if (!mounted.current || copyTurn.current !== turn) return;
      setCopyStatus("copied");
    } catch {
      if (!mounted.current || copyTurn.current !== turn) return;
      // Some mobile WebViews cannot write the clipboard. Select the real
      // seed for manual copy, rather than silently pretending it was copied.
      seedInput.current?.focus(); seedInput.current?.select();
      setCopyStatus("select");
    }
    copyTimer.current = setTimeout(() => { if (mounted.current && copyTurn.current === turn) setCopyStatus(null); }, 2500);
  };

  const row = (o: AnyOption) => {
    const need = needs(o);
    const off = !!need && !on[need];
    return (
      <label key={o} className={`opt${off ? " dim" : ""}`}>
        <span className="tx"><b>{t(`${optionWords(o, ie3)}.name`)}</b><small>{t(`${optionWords(o, ie3)}.help`)}</small></span>
        <Toggle label={t(`${optionWords(o, ie3)}.name`)} on={on[o]} onChange={busy ? undefined : (v) => set(o, v)} />
      </label>
    );
  };

  if (toolState === "unsupported") return <TableToolsNotice state={toolState} randomizer />;
  return (
    <>
      <div className="opts rando" aria-busy={busy}>
        {toolState !== "ready" && <TableToolsNotice state={toolState} link={cartridgeLink} onPrepare={onPrepare} randomizer />}
        <h2 className="vt opt-group">{t("randomizer.seed")}</h2>
        <p className="opt-note">{t(ie3 ? "randomizer.intro3ds" : "randomizer.intro")}</p>
        <p className="opt-note rando-scope">{t("randomizer.newGame")} {t("randomizer.othersOff")}</p>
        <div className="rando-seed-line">
          <input ref={seedInput} id="rando-seed" className={`field${ok ? "" : " bad"}`} aria-label={t("randomizer.seed")} value={seed} maxLength={SEED_MAX * 2} spellCheck={false} autoComplete="off" autoCapitalize="none" autoCorrect="off" enterKeyHint="go" readOnly={busy}
            aria-invalid={!ok} aria-describedby="rando-seed-help" onChange={(e) => changeSeed(e.target.value)} onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing && e.nativeEvent.keyCode !== 229) { e.preventDefault(); generate(); }
            }} />
          <Sk icon="dice" className="icon-only" title={t("randomizer.dice")} label={t("randomizer.dice")} disabled={busy} onClick={() => changeSeed(randomSeed())} />
          <Sk icon={copyStatus === "copied" ? "check" : "copy"} className="icon-only" title={t("randomizer.copy")} label={t("randomizer.copy")} disabled={!ok} onClick={() => void copy()} />
          <small id="rando-seed-help" className={ok ? "" : "bad"}>{ok ? t("randomizer.seedHelp", { max: SEED_MAX }) : t("randomizer.badSeed", { max: SEED_MAX })}</small>
          {copyStatus && <small className="rando-copy-status" role="status">{t(copyStatus === "copied" ? "randomizer.copied" : "randomizer.copySelect")}</small>}
        </div>
        <h2 className="vt opt-group">{t("randomizer.options")}</h2>
        <div className="rando-opts">{options.filter((o) => !isChaos(o)).map(row)}</div>
        <More tone="warn" label={<>{t("randomizer.chaos")}{options.some((o) => isChaos(o) && on[o]) && <Tag tone="warn" size="sm">{options.filter((o) => isChaos(o) && on[o]).length}</Tag>}</>}>
          <div className="warn rando-chaos-warn"><Icon name="bolt" /> {t("randomizer.chaosWarn")}</div>
          <div className="rando-opts">{options.filter(isChaos).map(row)}</div>
        </More>
        {spoilerOf && (
          <div className="opt">
            <div className="tx"><b>{t("randomizer.spoiler")}</b><small>{t("randomizer.spoilerWarn")}</small></div>
            <Sk size="sm" icon="news" on={spoiler !== null} disabled={busy || spoilerBusy} onClick={toggleSpoiler}>{spoiler !== null ? t("randomizer.spoilerHide") : t("randomizer.spoilerShow")}</Sk>
          </div>
        )}
        {spoiler !== null && <pre className="rando-spoiler-text" tabIndex={0} aria-label={t("randomizer.spoiler")}>{spoiler}</pre>}
      </div>
      <div className="work-bar rando-work-bar">
        <p role="status">{done ? <><Icon name="check" /><b>{t("randomizer.done", { name: done.name })}</b> <small>{ie3
          ? t("randomizer.changed3ds", { players: done.changed.players ?? 0, techniques: done.changed.techniques ?? 0, teams: done.changed.teams ?? 0, shops: done.changed.shops ?? 0 })
          : t("randomizer.changed", { players: done.changed.players ?? 0, teams: done.changed.teams ?? 0, shops: done.changed.shops ?? 0 })}</small></>
          : current && <><Icon name="check" />{t("randomizer.current", { seed: current.randomizer })}</>}</p>
        <Act compact icon="dice" label={t(busy ? "randomizer.generating" : "randomizer.generate")} busy={busy} disabled={!ok || toolState !== "ready"} onClick={generate} />
      </div>
    </>
  );
}
