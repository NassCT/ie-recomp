// The controls binder (Settings > Controls): a Nintendo DS drawn for the project, its buttons
// showing the key or controller button of each, then the port's shortcuts. Choosing a button
// waits for a key (or a controller button); Esc cancels. The rules are the pause menu's
// (runtime/ui/ui.cpp, finish_binding): an input belongs to one action only, so taking one from
// another action gives that action the input replaced (a swap), or removes it there when the
// input was added. Saved at once in the game's settings (game_settings.rs).
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Sk } from "./ui";
import { Face } from "../icons/Glyph";
import { usePadStyle, type PadStyle } from "../lib/pad";
import { pauseNavigation } from "../lib/nav";
import {
  actions, defaults, dsButtons, fromPrintedName, items, join, padInputs, same, sdlName, shortcuts, useKeyLabel,
  type Action, type Device,
} from "../lib/keys";
import type { GameSettings } from "../data/source";

/** Waiting for an input: for this action, in place of its input `index` (-1: one more). */
interface Pending { action: Action; index: number }

type Bindings = Record<Action, string>;

/** The bindings of a device from the game's settings. An older file's keys (by_position
 *  false) are the names its layout printed: placed here with the layout in use. */
function bindingsOf(g: GameSettings, device: Device): Bindings {
  const out = {} as Bindings;
  const old = device === "keyboard" && g["keyboard.by_position"] === "false";
  for (const a of actions) {
    const v = g[`${device}.${a}`] ?? defaults[device][a];
    out[a] = old ? join(items(v).map(fromPrintedName)) : v;
  }
  return out;
}

/** A controller input as the chosen icons show it. */
function PadLabel({ input, style }: { input: string; style: PadStyle }) {
  const s = style === "keyboard" ? "xbox" : style;
  const pick = (x: string, p: string, n: string) => (s === "playstation" ? p : s === "nintendo" ? n : x);
  const pill = (text: string) => <i className="glyph-sh">{text}</i>;
  const name = input.toLowerCase();
  const face = ["south", "east", "west", "north"].indexOf(name);
  if (face >= 0) return <Face place={face} style={s} />;
  const dpad = ["dpup", "dpdown", "dpleft", "dpright"].indexOf(name);
  if (dpad >= 0) return pill(`✚ ${"↑↓←→"[dpad]}`);
  const sticks = /^(left|right)([xy])([+-])$/.exec(name);
  if (sticks) {
    const arrow = sticks[2] === "y" ? (sticks[3] === "-" ? "↑" : "↓") : sticks[3] === "-" ? "←" : "→";
    return pill(`${sticks[1] === "left" ? "LS" : "RS"} ${arrow}`);
  }
  const named: Record<string, string> = {
    leftshoulder: pick("LB", "L1", "L"), rightshoulder: pick("RB", "R1", "R"), lefttrigger: pick("LT", "L2", "ZL"),
    righttrigger: pick("RT", "R2", "ZR"), start: pick("Menu", "Options", "+"), back: pick("View", "Share", "−"),
    guide: pick("Xbox", "PS", "Home"), leftstick: pick("LS", "L3", "L") + " ●", rightstick: pick("RS", "R3", "R") + " ●",
  };
  return pill(named[name] ?? input);
}

/** One input, drawn as a key cap or a controller button. */
function Input({ input, device, style }: { input: string; device: Device; style: PadStyle }) {
  const { t } = useTranslation();
  const label = useKeyLabel();
  if (device === "gamepad") return <PadLabel input={input} style={style} />;
  return <i className="key">{label(input, t)}</i>;
}

/** Where the DS's buttons are on the drawing (its viewBox, 640 × 460), and their shape. */
const places: Record<(typeof dsButtons)[number], { x: number; y: number; shape: "arm" | "face" | "pill" | "shoulder" }> = {
  UP: { x: 130, y: 254, shape: "arm" }, DOWN: { x: 130, y: 346, shape: "arm" }, LEFT: { x: 84, y: 300, shape: "arm" },
  RIGHT: { x: 176, y: 300, shape: "arm" }, X: { x: 510, y: 252, shape: "face" }, A: { x: 558, y: 300, shape: "face" },
  B: { x: 510, y: 348, shape: "face" }, Y: { x: 462, y: 300, shape: "face" }, SELECT: { x: 466, y: 414, shape: "pill" },
  START: { x: 556, y: 414, shape: "pill" }, L: { x: 96, y: 206, shape: "shoulder" }, R: { x: 544, y: 206, shape: "shoulder" },
};

/** The DS itself (no button: those are the controls over it). */
function DsBody({ children }: { children?: ReactNode }) {
  return (
    <svg className="ds-body" viewBox="0 0 640 460" aria-hidden>
      <defs>
        <linearGradient id="ds-shell" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#16306e" /><stop offset="1" stopColor="#0a1a42" /></linearGradient>
        <linearGradient id="ds-screen" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#061233" /><stop offset="1" stopColor="#0b2a66" /></linearGradient>
      </defs>
      {/* the lid, the hinge, the lower half */}
      <rect x="104" y="8" width="432" height="194" rx="16" fill="url(#ds-shell)" stroke="rgba(120,190,255,.35)" strokeWidth="1.5" />
      <rect x="212" y="26" width="216" height="160" rx="3" fill="url(#ds-screen)" stroke="rgba(58,208,255,.55)" strokeWidth="1.5" />
      <path d="M212 26h120l-14 6H212z" fill="#3ad0ff" opacity=".55" />
      <rect x="150" y="200" width="340" height="14" rx="4" fill="#0a1a42" stroke="rgba(120,190,255,.25)" />
      <rect x="20" y="212" width="600" height="238" rx="20" fill="url(#ds-shell)" stroke="rgba(120,190,255,.35)" strokeWidth="1.5" />
      <rect x="212" y="240" width="216" height="160" rx="3" fill="url(#ds-screen)" stroke="rgba(58,208,255,.55)" strokeWidth="1.5" />
      <path d="M428 400h-120l14-6h106z" fill="#2a6bff" opacity=".55" />
      {/* the d-pad's cross and the face buttons' well */}
      <path d="M107 231h46v46h46v46h-46v46h-46v-46H61v-46h46z" fill="#0b1636" stroke="rgba(255,255,255,.12)" />
      <circle cx="510" cy="300" r="86" fill="rgba(255,255,255,.03)" stroke="rgba(120,190,255,.12)" />
      {children}
    </svg>
  );
}

export function Binder({ settings, onChange }: { settings: GameSettings; onChange: (changes: GameSettings) => void }) {
  const { t } = useTranslation();
  const style = usePadStyle();
  const [device, setDevice] = useState<Device>(() => ((navigator.getGamepads?.() ?? []).some(Boolean) ? "gamepad" : "keyboard"));
  const [pending, setPending] = useState<Pending | null>(null);
  const [chosen, setChosen] = useState<Action>("A");
  const [notice, setNotice] = useState<string | null>(null);
  const bindings = bindingsOf(settings, device);
  const label = useKeyLabel();
  const legacy = device === "keyboard" && settings["keyboard.by_position"] === "false";

  const name = useCallback((a: Action) => t(`settings.binder.actions.${a}`), [t]);
  const inputText = useCallback((input: string) => (device === "keyboard" ? label(input, t) : input), [device, label, t]);

  /** Writes these actions' new bindings (an older file: the whole keyboard, by place). */
  const write = useCallback((next: Bindings, changed: Action[]) => {
    const list = legacy ? actions : changed;
    onChange(Object.fromEntries(list.map((a) => [`${device}.${a}`, next[a]])));
  }, [device, legacy, onChange]);

  /** The input captured goes to the action waiting (the pause menu's rules, above). */
  const bind = useCallback((input: string) => {
    if (!pending) return;
    const next = { ...bindings };
    const own = items(next[pending.action]);
    let replaced = "";
    if (pending.index >= 0 && pending.index < own.length) { replaced = own[pending.index]; own[pending.index] = input; } else own.push(input);
    if (same(replaced, input)) replaced = "";
    next[pending.action] = join(own.filter((v, i) => own.findIndex((w) => same(v, w)) === i));
    const changed: Action[] = [pending.action];
    let note: string | null = null;
    for (const a of actions) {
      if (a === pending.action || !items(next[a]).some((v) => same(v, input))) continue;
      const rest: string[] = [];
      for (const v of items(next[a])) {
        if (!same(v, input)) rest.push(v);
        else if (replaced && !rest.some((w) => same(w, replaced))) rest.push(replaced);
      }
      next[a] = join(rest);
      changed.push(a);
      note = replaced
        ? t("settings.binder.swapped", { input: inputText(input), action: name(a), other: inputText(replaced) })
        : t("settings.binder.moved", { input: inputText(input), action: name(a) });
    }
    setNotice(note);
    setPending(null);
    write(next, changed);
  }, [pending, bindings, write, t, name, inputText]);

  const remove = (a: Action, index: number) => {
    const next = { ...bindings, [a]: join(items(bindings[a]).filter((_, i) => i !== index)) };
    setNotice(null);
    write(next, [a]);
  };
  const reset = () => {
    setPending(null);
    setNotice(null);
    onChange(Object.fromEntries(actions.map((a) => [`${device}.${a}`, defaults[device][a]])));
  };
  const start = (action: Action, index: number) => { setChosen(action); setNotice(null); setPending({ action, index }); };

  // While waiting, every key or button is for the binder: nothing else in the window acts.
  const pendingRef = useRef(pending);
  pendingRef.current = pending;
  useEffect(() => {
    if (!pending) return;
    pauseNavigation(true);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.repeat) return;
      if (e.code === "Escape") { setPending(null); return; }
      if (device !== "keyboard") return;
      const n = sdlName(e.code);
      if (n) bind(n);
    };
    const swallow = (e: KeyboardEvent) => { e.preventDefault(); e.stopImmediatePropagation(); };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", swallow, true);
    // A controller: the first input pressed after those already held when the wait started
    // (the button that chose the action).
    let frame = 0;
    let held: Set<string> | null = null;
    const poll = () => {
      frame = requestAnimationFrame(poll);
      if (device !== "gamepad") return;
      const pad = (navigator.getGamepads?.() ?? []).find((p) => p?.mapping === "standard") ?? (navigator.getGamepads?.() ?? []).find(Boolean);
      if (!pad) return;
      const now = padInputs(pad);
      if (!held) { held = now; return; }
      for (const h of [...held]) if (!now.has(h)) held.delete(h);
      const fresh = [...now].find((i) => !held!.has(i));
      if (fresh) bind(fresh.endsWith("trigger+") ? fresh.slice(0, -1) : fresh);
    };
    frame = requestAnimationFrame(poll);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", swallow, true);
      // The navigation comes back once the input that was bound is released.
      setTimeout(() => { if (!pendingRef.current) pauseNavigation(false); }, 250);
    };
  }, [pending, device, bind]);
  useEffect(() => () => pauseNavigation(false), []);

  const waitText = device === "keyboard" ? t("settings.binder.pressKey") : t("settings.binder.pressButton");
  const first = (a: Action) => items(bindings[a])[0];
  const more = (a: Action) => Math.max(0, items(bindings[a]).length - 1);

  /** The chips of an action: its inputs (choose: replace; right click or Delete: remove), then +. */
  const chips = (a: Action) => (
    <div className="bind-chips">
      {items(bindings[a]).map((input, i) => {
        const waiting = pending?.action === a && pending.index === i;
        return (
          <button key={input + i} className={`bind-chip${waiting ? " waiting" : ""}`} title={t("settings.binder.chipHint")}
            onClick={() => start(a, i)} onContextMenu={(e) => { e.preventDefault(); remove(a, i); }}
            onKeyDown={(e) => { if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); remove(a, i); } }}>
            {waiting ? <em>{waitText}</em> : <Input input={input} device={device} style={style} />}
          </button>
        );
      })}
      <button className={`bind-chip add${pending?.action === a && pending.index < 0 ? " waiting" : ""}`} title={t("settings.binder.add")}
        onClick={() => start(a, -1)}>
        {pending?.action === a && pending.index < 0 ? <em>{waitText}</em> : "+"}
      </button>
    </div>
  );

  return (
    <div className="binder">
      <div className="binder-tools">
        <div className="seg">
          {(["keyboard", "gamepad"] as Device[]).map((d) => (
            <Sk key={d} size="sm" on={device === d}
              onClick={() => { setDevice(d); setPending(null); setNotice(null); }}>{t(`settings.binder.devices.${d}`)}</Sk>
          ))}
        </div>
        <Sk size="sm" icon="refresh" onClick={reset}>{t("settings.binder.reset")}</Sk>
      </div>
      <div className="ds">
        <DsBody />
        <div className="ds-screen top">
          <b>{t(`settings.binder.devices.${device}`)}</b>
          <small>{device === "keyboard" ? t("settings.binder.layoutNote") : t("settings.binder.padNote")}</small>
        </div>
        <div className={`ds-screen bottom${pending ? " waiting" : ""}`}>
          {pending ? (
            <><b>{name(pending.action)}</b><small>{waitText}</small><Sk size="sm" onClick={() => setPending(null)}>{t("settings.binder.cancel")}</Sk></>
          ) : notice ? <small className="notice">{notice}</small> : <small>{t("settings.binder.howTo")}</small>}
        </div>
        {dsButtons.map((a) => {
          const p = places[a];
          const input = first(a);
          const waiting = pending?.action === a;
          return (
            <button key={a} className={`ds-btn ${p.shape}${waiting ? " waiting" : ""}${chosen === a ? " chosen" : ""}`}
              style={{ left: `${(p.x / 640) * 100}%`, top: `${(p.y / 460) * 100}%` }}
              title={name(a)} aria-label={name(a)} onClick={() => start(a, items(bindings[a]).length ? 0 : -1)} onFocus={() => setChosen(a)}>
              <span className="ds-name">{p.shape === "arm" ? "↑↓←→"[["UP", "DOWN", "LEFT", "RIGHT"].indexOf(a)] : name(a)}</span>
              <span className="ds-input">{waiting ? "…" : input ? <Input input={input} device={device} style={style} /> : <i className="none">—</i>}</span>
              {more(a) > 0 && !waiting && <span className="ds-more">+{more(a)}</span>}
            </button>
          );
        })}
      </div>
      <div className="opt bind-row chosen-row">
        <div className="tx"><b>{name(chosen)}</b><small>{t("settings.binder.chosenNote")}</small></div>
        {chips(chosen)}
      </div>
      <div className="vt binder-vt">{t("settings.binder.shortcuts")}</div>
      {shortcuts.map((a) => (
        <div key={a} className="opt bind-row">
          <div className="tx"><b>{name(a)}</b></div>
          {chips(a)}
        </div>
      ))}
      <p className="opt-note">{t("settings.binder.note")}</p>
    </div>
  );
}
