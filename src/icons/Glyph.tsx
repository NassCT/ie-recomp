// Controller button icons, drawn for the project (no manufacturer's image).
// The buttons are named by their role, as on an Xbox controller: A confirm, B back,
// X and Y the secondary actions; LR the shoulder buttons, UD the D-pad (up / down).
import { useTranslation } from "react-i18next";
import type { ReactNode } from "react";
import type { PadStyle } from "../lib/pad";
import { useKeyLabel } from "../lib/keys";

export type Button = "A" | "B" | "X" | "Y" | "LR" | "UD" | "K";

const round = (fill: string, body: ReactNode, ring = "rgba(255,255,255,.22)") => (
  <svg className="glyph" viewBox="0 0 22 22" aria-hidden>
    <circle cx="11" cy="11" r="10" fill={fill} stroke={ring} strokeWidth="1.2" />
    {body}
  </svg>
);
const letter = (l: string, color: string) => (
  <text x="11" y="15.2" textAnchor="middle" fontFamily="KT" fontSize="12" fill={color}>{l}</text>
);
const pill = (label: string) => <i className="glyph-sh">{label}</i>;
const key = (label: string) => <i className="key">{label}</i>;
const dpad = (
  <svg className="glyph" viewBox="0 0 22 22" aria-hidden>
    <path d="M8 1.5h6v6.5h6.5v6H14v6.5H8V14H1.5V8H8z" fill="#11182e" stroke="rgba(255,255,255,.3)" strokeWidth="1.1" strokeLinejoin="round" />
    <path d="M11 3.6l2.4 3h-4.8zM11 18.4l2.4-3h-4.8z" fill="#fff" />
  </svg>
);

const xbox: Record<"A" | "B" | "X" | "Y", ReactNode> = {
  A: round("#11182e", letter("A", "#5fd35f")), B: round("#11182e", letter("B", "#ff5a5a")),
  X: round("#11182e", letter("X", "#4fa3ff")), Y: round("#11182e", letter("Y", "#ffcc33")),
};
// PlayStation: cross (confirm), circle (back), square, triangle.
const sw = { fill: "none", strokeWidth: 1.9, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
const ps: Record<"A" | "B" | "X" | "Y", ReactNode> = {
  A: round("#11182e", <path d="M7.2 7.2l7.6 7.6M14.8 7.2l-7.6 7.6" stroke="#8fb2ff" {...sw} />),
  B: round("#11182e", <circle cx="11" cy="11" r="4.4" stroke="#ff6b6b" {...sw} />),
  X: round("#11182e", <rect x="7" y="7" width="8" height="8" rx=".6" stroke="#f28fd0" {...sw} />),
  Y: round("#11182e", <path d="M11 6.4l4.8 8.2H6.2z" stroke="#4fd1a5" {...sw} />),
};
// Nintendo: A confirms and B goes back too; the X and Y roles carry the letters Y and X.
const nin: Record<"A" | "B" | "X" | "Y", ReactNode> = {
  A: round("#2a2f3d", letter("A", "#fff")), B: round("#2a2f3d", letter("B", "#fff")),
  X: round("#2a2f3d", letter("Y", "#fff")), Y: round("#2a2f3d", letter("X", "#fff")),
};

/** A face button by its place (0 south, 1 east, 2 west, 3 north), as the controller prints it:
 *  on a Nintendo controller the south button is B. */
export function Face({ place, style }: { place: number; style: PadStyle }): ReactNode {
  const role = (["A", "B", "X", "Y"] as const)[place];
  if (style === "playstation") return ps[role];
  if (style === "nintendo") return round("#2a2f3d", letter(["B", "A", "Y", "X"][place], "#fff"));
  return xbox[role];
}

export function Glyph({ b, style }: { b: Button; style: PadStyle }): ReactNode {
  const { t } = useTranslation();
  const label = useKeyLabel();
  if (b === "K") return key("Ctrl K");
  if (style === "keyboard") {
    // Key names are translated (Enter, Esc…); the tab keys are the places of Q and E, named as
    // the layout prints them (A and E on AZERTY).
    const k: Record<Exclude<Button, "K">, ReactNode> = {
      A: key(t("keys.enter")), B: key(t("keys.escape")), X: key(t("keys.space")), Y: key(t("keys.delete")),
      LR: <>{key(label("Q", t))}{key(label("E", t))}</>, UD: <>{key("↑")}{key("↓")}</>,
    };
    return k[b];
  }
  if (b === "UD") return dpad;
  if (b === "LR") {
    const [l, r] = style === "playstation" ? ["L1", "R1"] : style === "nintendo" ? ["L", "R"] : ["LB", "RB"];
    return <>{pill(l)}{pill(r)}</>;
  }
  return (style === "playstation" ? ps : style === "nintendo" ? nin : xbox)[b];
}
