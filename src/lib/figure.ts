// A player in 3D, as Rust's world/figure.rs sends it, and its drawing with WebGL. Each corner is held by a joint, and
// the movements of the game place the joints.

import { figureZoomForCount } from "./figureGesture";

export interface Mesh { width: number; height: number; repeat: [boolean, boolean]; flip: [boolean, boolean]; rgba: Uint8Array; joints: Uint16Array; /** place, normal, place on the texture */ corners: Float32Array }
/** A movement: its pictures a second, and for each its joints (4 lines of 3 numbers). */
export interface Motion { kind: number; rate: number; frames: number; joints: Float32Array }
export interface Figure { meshes: Mesh[]; joints: number; motions: Motion[] }

/** The movements, by the number Rust gives them. */
export const motionNames = ["wiki.motionWait", "wiki.motionRun", "wiki.motionShot", "wiki.motionCatch"] as const;
/** Waiting and running go on; the others are done once, then the player waits a moment. */
export const goesOn = (kind: number) => kind < 2;
const PAUSE = 1;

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
  const readable = (kit: number) => kits.find((entry) => entry.kit === kit && entry.figure.meshes.length > 0);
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
  const reals = (n: number) => {
    const start = take(4 * n), out = new Float32Array(n);
    for (let i = 0; i < n; i++) if (!Number.isFinite(out[i] = d.getFloat32(start + 4 * i, true))) bad();
    return out;
  };
  const count = next(), joints = next(), moves = next();
  if (count > (end - at) / 16 || moves > (end - at) / 12) bad();
  const meshes = Array.from({ length: count }, () => {
    const width = next(), height = next(), ways = next(), count = next();
    if (!width || !height || !count || ways > 15) bad();
    const bytes = width * height * 4, rgba = new Uint8Array(buffer, take(bytes), bytes);
    if (count > (end - at) / 36) bad();
    const held = new Uint16Array(count), corners = new Float32Array(count * 8);
    for (let i = 0; i < count; i++) {
      const joint = next();
      if (joint >= joints) bad();
      held[i] = joint; corners.set(reals(8), i * 8);
    }
    return { width, height, repeat: [!!(ways & 1), !!(ways & 2)] as [boolean, boolean], flip: [!!(ways & 4), !!(ways & 8)] as [boolean, boolean], rgba, joints: held, corners };
  });
  const motions = Array.from({ length: moves }, () => {
    const kind = next(), rate = d.getFloat32(take(4), true), frames = next();
    if (kind >= motionNames.length || !(rate > 0) || !Number.isFinite(rate) || !frames) bad();
    return { kind, rate, frames, joints: reals(frames * joints * 12) };
  });
  if (at !== end) bad();
  return { meshes, joints, motions };
}

/** The two pictures of a movement around a moment, and how far from the first to the second. */
export function momentOf(m: Motion, seconds: number): [number, number, number] {
  const last = m.frames - 1, far = seconds * m.rate;
  // The last picture of a movement that goes on is its first again.
  const at = last && goesOn(m.kind) ? far % last : Math.min(far, last);
  const a = Math.floor(at);
  return [a, Math.min(a + 1, last), at - a];
}

/** The corners of a mesh, placed by the joints. */
export function posed(mesh: Mesh, joints: Float32Array, out: Float32Array<ArrayBuffer> = new Float32Array(mesh.corners.length)): Float32Array<ArrayBuffer> {
  const c = mesh.corners;
  for (let i = 0, k = 0; i < c.length; i += 8, k++) {
    const m = mesh.joints[k] * 12, [x, y, z, u, v, w] = [c[i], c[i + 1], c[i + 2], c[i + 3], c[i + 4], c[i + 5]];
    for (let j = 0; j < 3; j++) {
      out[i + j] = x * joints[m + j] + y * joints[m + 3 + j] + z * joints[m + 6 + j] + joints[m + 9 + j];
      out[i + 3 + j] = u * joints[m + j] + v * joints[m + 3 + j] + w * joints[m + 6 + j];
    }
    out[i + 6] = c[i + 6]; out[i + 7] = c[i + 7];
  }
  return out;
}

/** The joints of a figure, this long after a movement began. What is done once comes back after a moment of waiting. */
export function jointsAt(f: Figure, kind: number, seconds: number): Float32Array {
  const wait = f.motions[0], size = f.joints * 12;
  let m = f.motions.find((x) => x.kind === kind) ?? wait;
  if (!goesOn(m.kind)) {
    const long = (m.frames - 1) / m.rate;
    seconds %= long + PAUSE;
    if (seconds > long) { seconds -= long; m = wait; }
  }
  const [a, b, far] = momentOf(m, seconds), first = m.joints.subarray(a * size, (a + 1) * size);
  if (!far) return first;
  const then = m.joints.subarray(b * size, (b + 1) * size);
  return first.map((v, i) => v + (then[i] - v) * far);
}

/** The ends of a figure's corners: the lowest point, the highest, and how far it reaches from its axis. */
export function reach(all: Float32Array[]): { low: number; high: number; wide: number; middle: [number, number] } {
  let [low, high, x0, x1, z0, z1] = [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity];
  for (const c of all) for (let i = 0; i < c.length; i += 8) {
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

interface Drawn { figure: Figure; meshes: { mesh: Mesh; corners: WebGLBuffer; placed: Float32Array<ArrayBuffer>; texture: WebGLTexture }[]; origin: [number, number, number]; tall: number; wide: number }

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
        // Its size is that of its first movement, which the others do not change.
        const rest = jointsAt(f, 0, 0), r = reach(f.meshes.map((m) => posed(m, rest)));
        return { figure: f, origin: [r.middle[0], r.low, r.middle[1]], tall: r.high - r.low, wide: r.wide, meshes: f.meshes.map((m) => {
          const corners = gl.createBuffer(), texture = gl.createTexture();
          gl.bindTexture(gl.TEXTURE_2D, texture);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, m.width, m.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, m.rgba);
          for (const [i, side] of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T].entries()) gl.texParameteri(gl.TEXTURE_2D, side, !m.repeat[i] ? gl.CLAMP_TO_EDGE : m.flip[i] ? gl.MIRRORED_REPEAT : gl.REPEAT);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          return { mesh: m, corners, texture, placed: new Float32Array(m.corners.length) };
        }) };
      });
    },
    /** `angle`: how far they are turned, in radians. Magnification is for one figure only. `kind`, `seconds`: the movement, and since when. */
    draw(angle: number, magnification = 1, kind = 0, seconds = 0) {
      const ratio = Math.min(2, window.devicePixelRatio || 1), w = Math.round(canvas.clientWidth * ratio), h = Math.round(canvas.clientHeight * ratio);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!drawn.length || !w || !h) return;
      gl.useProgram(program); gl.enable(gl.DEPTH_TEST);
      const tall = Math.max(...drawn.map((f) => f.tall)), wide = Math.max(...drawn.map((f) => f.wide)), room = w / drawn.length;
      // The same size for all: the tallest fills the height, or the widest the width of a place.
      const size = Math.min((h * 0.82) / tall, (room * 0.92) / wide) * figureZoomForCount(magnification, drawn.length);
      drawn.forEach((f, i) => {
        gl.uniform2f(where.turn, Math.cos(angle), Math.sin(angle));
        gl.uniform4f(where.fit, (2 * size) / w, (2 * size) / h, (2 * (i + 0.5)) / drawn.length - 1, -(size * tall) / h - 0.06);
        gl.uniform4f(where.origin, ...f.origin, 0.12 / tall);
        const joints = jointsAt(f.figure, kind, seconds);
        for (const m of f.meshes) {
          gl.bindBuffer(gl.ARRAY_BUFFER, m.corners); gl.bufferData(gl.ARRAY_BUFFER, posed(m.mesh, joints, m.placed), gl.DYNAMIC_DRAW); gl.bindTexture(gl.TEXTURE_2D, m.texture);
          for (const [name, n, from] of inputs) { const a = gl.getAttribLocation(program, name); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, n, gl.FLOAT, false, 32, from); }
          gl.drawArrays(gl.TRIANGLES, 0, m.placed.length / 8);
        }
      });
    },
    end() { drop(); gl.getExtension("WEBGL_lose_context")?.loseContext(); },
  };
}
