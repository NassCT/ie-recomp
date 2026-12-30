// A player in 3D, as Rust's world/figure.rs sends it, and its drawing with WebGL. Drawn only when
// something moves: a figure at rest costs nothing.

import { figureZoomForCount } from "./figureGesture";

export interface Mesh { width: number; height: number; repeat: [boolean, boolean]; flip: [boolean, boolean]; rgba: Uint8Array; /** place, normal, place on the texture */ corners: Float32Array }
export type Figure = Mesh[];

/** The kits of a team (`world_kits`): which of the four each is, and who wears it. */
export function readKits(buffer: ArrayBuffer): { kit: number; figure: Figure }[] {
  const d = new DataView(buffer), out: { kit: number; figure: Figure }[] = [], seen = new Set<number>();
  for (let at = 0; at < buffer.byteLength;) {
    if (buffer.byteLength - at < 8) throw new Error("Invalid kit data");
    const kit = d.getUint32(at, true), size = d.getUint32(at + 4, true);
    if (kit > 3 || seen.has(kit) || size < 4 || size > buffer.byteLength - at - 8) throw new Error("Invalid kit data");
    seen.add(kit);
    // Each figure stays inside the declared size of this kit, not the following one.
    out.push({ kit, figure: readFigure(buffer, at + 8, size) });
    at += 8 + size;
  }
  return out;
}

export const kitNames = ["wiki.kitHome", "wiki.kitKeeper", "wiki.kitAway", "wiki.kitAwayKeeper"] as const;

/** A valid explicit choice wins; otherwise keep the player's usual home/goalkeeper preference. */
export function playerKit(kits: ReturnType<typeof readKits>, keeper: boolean, requested?: number) {
  const order = keeper ? [1, 3, 0, 2] : [0, 2, 1, 3];
  const readable = (kit: number) => kits.find((entry) => entry.kit === kit && entry.figure.length > 0);
  return (requested === undefined ? undefined : readable(requested)) ?? order.map(readable).find(Boolean);
}

export function readFigure(buffer: ArrayBuffer, from = 0, size = buffer.byteLength - from): Figure {
  const d = new DataView(buffer), end = from + size;
  let at = from;
  const bad = (): never => { throw new Error("Invalid figure data"); };
  if (!Number.isSafeInteger(from) || from < 0 || !Number.isSafeInteger(size) || size < 4 || end > buffer.byteLength) bad();
  const take = (n: number) => {
    if (!Number.isSafeInteger(n) || n < 0 || n > end - at) bad();
    const start = at; at += n; return start;
  };
  const next = () => d.getUint32(take(4), true);
  const count = next();
  if (count > (end - at) / 16) bad();
  const figure = Array.from({ length: count }, () => {
    const width = next(), height = next(), ways = next(), count = next();
    if (!width || !height || !count || ways > 15) bad();
    const bytes = width * height * 4, rgba = new Uint8Array(buffer, take(bytes), bytes);
    const start = take(count * 8 * 4);
    const corners = new Float32Array(count * 8).map((_, i) => d.getFloat32(start + 4 * i, true));
    if (!corners.every(Number.isFinite)) bad();
    return { width, height, repeat: [!!(ways & 1), !!(ways & 2)] as [boolean, boolean], flip: [!!(ways & 4), !!(ways & 8)] as [boolean, boolean], rgba, corners };
  });
  if (at !== end) bad();
  return figure;
}

/** The ends of a figure: the lowest point, the highest, and how far it reaches from its axis. */
export function reach(f: Figure): { low: number; high: number; wide: number; middle: [number, number] } {
  let [low, high, x0, x1, z0, z1] = [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity];
  for (const { corners: c } of f) for (let i = 0; i < c.length; i += 8) {
    low = Math.min(low, c[i + 1]); high = Math.max(high, c[i + 1]);
    x0 = Math.min(x0, c[i]); x1 = Math.max(x1, c[i]); z0 = Math.min(z0, c[i + 2]); z1 = Math.max(z1, c[i + 2]);
  }
  return { low, high, wide: Math.hypot(x1 - x0, z1 - z0), middle: [(x0 + x1) / 2, (z0 + z1) / 2] };
}

const VERTEX = `attribute vec3 at; attribute vec3 normal; attribute vec2 uv;
uniform vec2 turn; uniform vec4 fit; uniform vec4 origin; varying vec2 place; varying float light;
void main() {
  vec3 p = at - origin.xyz;
  vec3 q = vec3(p.x * turn.x + p.z * turn.y, p.y, p.z * turn.x - p.x * turn.y);
  vec3 n = normalize(vec3(normal.x * turn.x + normal.z * turn.y, normal.y, normal.z * turn.x - normal.x * turn.y));
  light = .62 + .38 * clamp(dot(n, normalize(vec3(-.45, .6, .75))), 0., 1.);
  float far = 1. - q.z * origin.w;
  gl_Position = vec4(q.x * fit.x + fit.z * far, q.y * fit.y + fit.w * far, -q.z * .01 * far, far);
  place = uv;
}`;
const FRAGMENT = `precision mediump float; uniform sampler2D cloth; varying vec2 place; varying float light;
void main() { vec4 c = texture2D(cloth, place); if (c.a < .5) discard; gl_FragColor = vec4(c.rgb * light, 1.); }`;

interface Drawn { meshes: { corners: WebGLBuffer; count: number; texture: WebGLTexture }[]; origin: [number, number, number]; tall: number; wide: number }

/** Draws figures side by side on a canvas; null where WebGL is missing. */
export function stage(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl", { alpha: true, antialias: true, powerPreference: "low-power" });
  const program = gl?.createProgram();
  if (!gl || !program) return null;
  for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const s = gl.createShader(kind);
    if (!s) return null;
    gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  const where = Object.fromEntries(["turn", "fit", "origin"].map((n) => [n, gl.getUniformLocation(program, n)]));
  const inputs = [["at", 3, 0], ["normal", 3, 12], ["uv", 2, 24]] as const;
  let drawn: Drawn[] = [];
  const drop = () => { for (const f of drawn) for (const m of f.meshes) { gl.deleteBuffer(m.corners); gl.deleteTexture(m.texture); } drawn = []; };
  return {
    show(figures: Figure[]) {
      drop();
      drawn = figures.map((f) => {
        const r = reach(f);
        return { origin: [r.middle[0], r.low, r.middle[1]], tall: r.high - r.low, wide: r.wide, meshes: f.map((m) => {
          const corners = gl.createBuffer(), texture = gl.createTexture();
          gl.bindBuffer(gl.ARRAY_BUFFER, corners); gl.bufferData(gl.ARRAY_BUFFER, m.corners, gl.STATIC_DRAW);
          gl.bindTexture(gl.TEXTURE_2D, texture);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, m.width, m.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, m.rgba);
          for (const [i, side] of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T].entries()) gl.texParameteri(gl.TEXTURE_2D, side, !m.repeat[i] ? gl.CLAMP_TO_EDGE : m.flip[i] ? gl.MIRRORED_REPEAT : gl.REPEAT);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          return { corners, texture, count: m.corners.length / 8 };
        }) };
      });
    },
    /** `angle`: how far they are turned, in radians. Magnification is for one figure only. */
    draw(angle: number, magnification = 1) {
      const ratio = Math.min(2, window.devicePixelRatio || 1), w = Math.round(canvas.clientWidth * ratio), h = Math.round(canvas.clientHeight * ratio);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!drawn.length || !w || !h) return;
      gl.useProgram(program); gl.enable(gl.DEPTH_TEST);
      const tall = Math.max(...drawn.map((f) => f.tall)), wide = Math.max(...drawn.map((f) => f.wide)), room = w / drawn.length;
      // The same size for all: the tallest fills the height, or the widest the width of a place.
      const size = Math.min((h * 0.9) / tall, (room * 0.92) / wide) * figureZoomForCount(magnification, drawn.length);
      drawn.forEach((f, i) => {
        gl.uniform2f(where.turn, Math.cos(angle), Math.sin(angle));
        gl.uniform4f(where.fit, (2 * size) / w, (2 * size) / h, (2 * (i + 0.5)) / drawn.length - 1, -(size * tall) / h);
        gl.uniform4f(where.origin, ...f.origin, 0.12 / tall);
        for (const m of f.meshes) {
          gl.bindBuffer(gl.ARRAY_BUFFER, m.corners); gl.bindTexture(gl.TEXTURE_2D, m.texture);
          for (const [name, n, from] of inputs) { const a = gl.getAttribLocation(program, name); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, n, gl.FLOAT, false, 32, from); }
          gl.drawArrays(gl.TRIANGLES, 0, m.count);
        }
      });
    },
    end() { drop(); gl.getExtension("WEBGL_lose_context")?.loseContext(); },
  };
}
