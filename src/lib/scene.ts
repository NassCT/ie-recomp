// The scene of a special technique, as Rust's world/scene.rs sends it, and its drawing with WebGL: the
// players, the ball, the effects and the camera at any moment.

interface Mesh { ways: number; count: number; /** joint, place, place on the texture, colour and whether it has one */ corners: Float32Array; joints: Uint16Array }
interface Thing { flat: boolean; joints: number; meshes: Mesh[]; shown: Uint32Array; /** a state: its joints, then its meshes' looks */ states: Float32Array; pictures: Uint32Array; size: number }
interface Picture { width: number; height: number; rgba: Uint8Array; soft: boolean }
export interface Scene { parts: { from: number; frames: number; lasts: number }[]; camera: Float32Array; pictures: Picture[]; things: Thing[]; seconds: number }

const NONE = 0xffffffff, JOINT = 12, LOOK = 11, CORNER = 9, VERTEX_SIZE = 9;

export function readScene(buffer: ArrayBuffer): Scene {
  const words = new Uint32Array(buffer), reals = new Float32Array(buffer);
  let at = 0;
  const next = () => words[at++];
  let from = 0;
  const parts = Array.from({ length: next() }, () => { const frames = next(), part = { from, frames, lasts: reals[at++] }; from += frames; return part; });
  const camera = reals.subarray(at, (at += from * 9));
  const pictures = Array.from({ length: next() }, () => {
    const width = next(), height = next(), rgba = new Uint8Array(buffer, at * 4, width * height * 4);
    at += width * height;
    return { width, height, rgba, soft: rgba.some((v, i) => i % 4 === 3 && v > 0 && v < 255) };
  });
  const things = Array.from({ length: next() }, () => {
    const flat = !!next(), joints = next(), count = next(), length = next(), shown = words.subarray(at, (at += from));
    const meshes = Array.from({ length }, () => {
      const ways = next(), corners = new Float32Array(next() * CORNER), count = corners.length / CORNER, own = new Uint16Array(count);
      const bytes = new Uint8Array(buffer);
      for (let i = 0; i < count; i++, at += 7) {
        own[i] = words[at];
        corners.set(reals.subarray(at + 1, at + 6), i * CORNER);
        for (let k = 0; k < 4; k++) corners[i * CORNER + 5 + k] = k < 3 ? bytes[(at + 6) * 4 + k] / 255 : bytes[(at + 6) * 4 + 3];
      }
      return { ways, count, corners, joints: own };
    });
    const size = joints * JOINT + length * LOOK, states = reals.subarray(at, at + size * count), pictures = words.subarray(at, (at += size * count));
    return { flat, joints, meshes, shown, states, pictures, size };
  });
  return { parts, camera, pictures, things, seconds: parts.reduce((all, p) => all + (p.frames - 1) * p.lasts, 0) };
}

/** The two frames a moment is between, and how far from the first. */
export function frameAt(scene: Scene, seconds: number): [number, number, number] {
  let left = Math.max(0, seconds);
  for (const p of scene.parts) {
    const long = (p.frames - 1) * p.lasts;
    if (left < long) { const k = Math.floor(left / p.lasts); return [p.from + k, p.from + k + 1, left / p.lasts - k]; }
    left -= long;
  }
  const last = scene.camera.length / 9 - 1;
  return [last, last, 0];
}

type Three = [number, number, number];
const cross = (a: Three, b: Three): Three => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v: Three): Three => { const l = Math.hypot(...v) || 1; return [v[0] / l, v[1] / l, v[2] / l]; };
const dot = (a: Three, b: Three) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** How much the camera sees, up and down: half of it, as a slope. */
const OPEN = 0.36;
const NEAR = 1, FAR = 6000;
/** The console's screen, in its own points. */
const SCREEN = [256, 192];

const VERTEX = `attribute vec3 at; attribute vec2 uv; attribute vec4 tint;
uniform mat4 view; uniform vec4 paint; uniform vec4 put; uniform vec2 turned; varying vec2 place; varying vec4 colour;
void main() {
  gl_Position = view * vec4(at, 1.);
  vec2 p = uv * put.xy;
  place = vec2(p.x * turned.y - p.y * turned.x, p.x * turned.x + p.y * turned.y) + put.zw;
  colour = vec4(mix(paint.rgb, tint.rgb, tint.a), paint.a);
}`;
const FRAGMENT = `precision mediump float; uniform sampler2D cloth; uniform float least; varying vec2 place; varying vec4 colour;
void main() { vec4 c = texture2D(cloth, place) * colour; if (c.a <= least) discard; gl_FragColor = c; }`;

/** Draws scenes on a canvas; null where WebGL is missing. */
export function theatre(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl", { alpha: false, antialias: true, powerPreference: "low-power" });
  const program = gl?.createProgram();
  if (!gl || !program) return null;
  for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const s = gl.createShader(kind);
    if (!s) return null;
    gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  const where = Object.fromEntries(["view", "paint", "put", "turned", "least"].map((n) => [n, gl.getUniformLocation(program, n)]));
  const inputs = ([["at", 3, 0], ["uv", 2, 12], ["tint", 4, 20]] as const).map(([name, n, from]) => [gl.getAttribLocation(program, name), n, from]);
  let scene: Scene | null = null, textures: WebGLTexture[][] = [], room = new Float32Array(0);
  const buffer = gl.createBuffer();
  const drop = () => { textures.flat().forEach((t) => gl.deleteTexture(t)); textures = []; scene = null; };
  // A picture repeats in the way of the mesh that shows it: one texture for each way.
  const texture = (n: number, ways: number) => {
    const key = ways & 15, known = (textures[n] ??= [])[key];
    if (known) return known;
    const { width, height, rgba } = scene!.pictures[n], made = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, made);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
    for (const [i, side] of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T].entries()) gl.texParameteri(gl.TEXTURE_2D, side, !(key >> i & 1) ? gl.CLAMP_TO_EDGE : key >> (i + 2) & 1 ? gl.MIRRORED_REPEAT : gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return (textures[n][key] = made);
  };
  const view = (a: number, b: number, far: number, wide: number) => {
    const c = scene!.camera, of = (k: number) => [0, 1, 2].map((i) => c[a * 9 + k + i] + (c[b * 9 + k + i] - c[a * 9 + k + i]) * far) as Three;
    const eye = of(0), look = of(3), back = unit([eye[0] - look[0], eye[1] - look[1], eye[2] - look[2]]), across = unit(cross(of(6), back)), up = cross(back, across);
    const x = 1 / (OPEN * wide), y = 1 / OPEN, z = (FAR + NEAR) / (NEAR - FAR), w = (2 * FAR * NEAR) / (NEAR - FAR), d = dot(back, eye);
    return new Float32Array([
      across[0] * x, up[0] * y, back[0] * z, -back[0],
      across[1] * x, up[1] * y, back[1] * z, -back[1],
      across[2] * x, up[2] * y, back[2] * z, -back[2],
      -dot(across, eye) * x, -dot(up, eye) * y, -d * z + w, d,
    ]);
  };
  return {
    show(s: Scene) {
      drop();
      scene = s;
      room = new Float32Array(Math.max(0, ...s.things.flatMap((t) => t.meshes.map((m) => m.count))) * VERTEX_SIZE);
    },
    draw(seconds: number) {
      const ratio = Math.min(2, window.devicePixelRatio || 1), w = Math.round(canvas.clientWidth * ratio), h = Math.round(canvas.clientHeight * ratio);
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h); gl.depthMask(true); gl.clearColor(0.36, 0.45, 0.52, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!scene || !w || !h) return;
      const [a, b, far] = frameAt(scene, seconds), wide = w / h;
      gl.useProgram(program); gl.enable(gl.DEPTH_TEST); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      for (const [i, n, from] of inputs) { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, VERTEX_SIZE * 4, from); }
      const world = view(a, b, far, wide), screen = new Float32Array([16 / SCREEN[0], 0, 0, 0, 0, 16 / SCREEN[1], 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
      const s = scene;
      // What hides what is behind it first, then what is seen through, then what is flat on the picture.
      for (const pass of [0, 1, 2]) for (const t of s.things) {
        if (t.flat !== (pass === 2) || t.shown[a] === NONE) continue;
        const from = t.shown[a] * t.size, to = (t.shown[b] === NONE ? t.shown[a] : t.shown[b]) * t.size;
        // The joints glide from a frame to the next; the colours and the pictures jump, as in the game.
        const joints = Float32Array.from({ length: t.joints * JOINT }, (_, i) => t.states[from + i] + (t.states[to + i] - t.states[from + i]) * far);
        t.meshes.forEach((m, k) => {
          const look = t.joints * JOINT + k * LOOK, picture = t.pictures[from + look + 10], own = (i: number) => t.states[from + look + i], clear = own(3);
          const soft = clear < 0.99 || s.pictures[picture].soft;
          if (clear <= 0 || (pass < 2 && soft !== (pass === 1))) return;
          for (let i = 0; i < m.count; i++) {
            const c = i * CORNER, j = m.joints[i] * JOINT, [x, y, z] = [m.corners[c], m.corners[c + 1], m.corners[c + 2]];
            for (let n = 0; n < 3; n++) room[c + n] = x * joints[j + n] + y * joints[j + 3 + n] + z * joints[j + 6 + n] + joints[j + 9 + n];
            for (let n = 3; n < CORNER; n++) room[c + n] = m.corners[c + n];
          }
          gl.bufferData(gl.ARRAY_BUFFER, room.subarray(0, m.count * VERTEX_SIZE), gl.DYNAMIC_DRAW);
          gl.bindTexture(gl.TEXTURE_2D, texture(picture, m.ways));
          if (soft || pass === 2) gl.enable(gl.BLEND); else gl.disable(gl.BLEND);
          gl.depthMask(!soft && pass < 2);
          if (pass === 2) gl.disable(gl.DEPTH_TEST);
          const front = m.ways >> 4 & 1, behind = m.ways >> 5 & 1;
          if (front && behind) gl.disable(gl.CULL_FACE); else { gl.enable(gl.CULL_FACE); gl.cullFace(front ? gl.BACK : gl.FRONT); }
          gl.uniformMatrix4fv(where.view, false, pass === 2 ? screen : world);
          gl.uniform4f(where.paint, own(0), own(1), own(2), clear);
          gl.uniform4f(where.put, own(4), own(5), -own(8), own(9));
          gl.uniform2f(where.turned, own(6), own(7));
          gl.uniform1f(where.least, soft ? 0.004 : 0.5);
          gl.drawArrays(gl.TRIANGLES, 0, m.count);
        });
      }
    },
    end() { drop(); gl.deleteBuffer(buffer); gl.getExtension("WEBGL_lose_context")?.loseContext(); },
  };
}
