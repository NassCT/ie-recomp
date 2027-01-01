// The scene of a special technique, as Rust's world/scene.rs sends it, and its drawing with WebGL: the
// players, the ball, the effects and the camera at any moment.

interface Mesh { ways: number; count: number; /** place, place on the texture, colour and whether it has one, normal */ corners: Float32Array; joints: Uint16Array }
interface Thing { flat: boolean; joints: number; meshes: Mesh[]; shown: Uint32Array; /** a state: its joints, then its meshes' looks */ states: Float32Array; pictures: Uint32Array; size: number }
interface Picture { width: number; height: number; rgba: Uint8Array; soft: boolean; /** without a hole */ solid: boolean }
export interface Scene { parts: { from: number; frames: number; lasts: number }[]; camera: Float32Array; pictures: Picture[]; things: Thing[]; seconds: number; /** of a 3DS game */ wide: boolean }

/** A mesh's ways: it is laid whole, it hides what comes after it, and a dark line runs around it. */
const WHOLE_LAID = 1 << 13, HIDES = 1 << 22, LINED = 1 << 23;
const NONE = 0xffffffff, JOINT = 12, LOOK = 11, CORNER = 12, VERTEX_SIZE = 12;

export function readScene(buffer: ArrayBuffer): Scene {
  // Everything is 32-bit aligned. Check each declared count against the remaining
  // payload before allocating or viewing it; a truncated scene is not an empty one.
  if (!buffer.byteLength || buffer.byteLength % 4) throw new Error("Invalid scene data");
  const words = new Uint32Array(buffer), reals = new Float32Array(buffer);
  let at = 0;
  const bad = (): never => { throw new Error("Invalid scene data"); };
  const room = (n: number) => {
    if (!Number.isSafeInteger(n) || n < 0 || n > words.length - at) bad();
  };
  const take = (n: number) => { room(n); const from = at; at += n; return from; };
  const next = () => words[take(1)];
  const count = (per: number) => { const n = next(); room(n * per); return n; };
  const finite = (values: Float32Array) => { if (!values.every(Number.isFinite)) bad(); };
  let from = 0;
  const parts = Array.from({ length: count(2) }, () => {
    const frames = next(), lasts = reals[take(1)];
    if (!frames || !Number.isFinite(lasts) || lasts < 0 || (frames > 1 && lasts === 0)) bad();
    const part = { from, frames, lasts };
    from += frames;
    return part;
  });
  if (!parts.length) bad();
  const camera = reals.subarray(take(from * 9), at);
  finite(camera);
  const pictures = Array.from({ length: count(2) }, () => {
    const width = next(), height = next();
    if (!width || !height) bad();
    const pixels = width * height, start = take(pixels), rgba = new Uint8Array(buffer, start * 4, pixels * 4);
    return { width, height, rgba, soft: rgba.some((v, i) => i % 4 === 3 && v > 0 && v < 255), solid: rgba.every((v, i) => i % 4 !== 3 || v === 255) };
  });
  const bytes = new Uint8Array(buffer);
  const things = Array.from({ length: count(4) }, () => {
    const plane = next(), joints = next(), countStates = next(), length = next();
    if (plane > 1 || joints > 0xffff) bad();
    const shown = words.subarray(take(from), at);
    if (shown.some((v) => v !== NONE && v >= countStates)) bad();
    room(length * 2);
    const meshes = Array.from({ length }, () => {
      const ways = next(), count = next(), size = ways & LINED ? 8 : 7;
      room(count * size);
      const corners = new Float32Array(count * CORNER), own = new Uint16Array(count);
      for (let i = 0; i < count; i++) {
        const start = take(size);
        if (words[start] >= joints) bad();
        own[i] = words[start];
        const positions = reals.subarray(start + 1, start + 6);
        finite(positions);
        corners.set(positions, i * CORNER);
        for (let k = 0; k < 4; k++) corners[i * CORNER + 5 + k] = k < 3 ? bytes[(start + 6) * 4 + k] / 255 : bytes[(start + 6) * 4 + 3];
        if (size === 8) for (let k = 0; k < 3; k++) corners[i * CORNER + 9 + k] = (bytes[(start + 7) * 4 + k] << 24 >> 24) / 127;
      }
      return { ways, count, corners, joints: own };
    });
    const size = joints * JOINT + length * LOOK, start = take(size * countStates);
    const states = reals.subarray(start, at), picturesAt = words.subarray(start, at);
    // Each state's joints and the ten floats of each look must be finite. The final
    // word of a look is a picture index, not a float (which may look like NaN).
    if (size === 0 && countStates > from) bad();
    for (let n = 0; n < countStates; n++) {
      const base = n * size;
      finite(states.subarray(base, base + joints * JOINT));
      for (let k = 0; k < length; k++) {
        const look = base + joints * JOINT + k * LOOK;
        finite(states.subarray(look, look + 10));
        if (picturesAt[look + 10] >= pictures.length) bad();
      }
    }
    return { flat: !!plane, joints, meshes, shown, states, pictures: picturesAt, size };
  });
  if (at !== words.length) bad();
  const seconds = parts.reduce((all, p) => all + (p.frames - 1) * p.lasts, 0);
  if (!Number.isFinite(seconds)) bad();
  return { parts, camera, pictures, things, seconds, wide: things.some((t) => t.meshes.some((m) => m.ways & (WHOLE_LAID | HIDES | LINED))) };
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

/** How much the camera sees, up and down: half of it, as a slope, on the DS and on the 3DS. */
const OPEN = 0.36, OPEN_3DS = 0.3445;
/** The 3DS draws the line as a larger copy seen from inside: how far out (for a slope of one), and its
 * colour. Ours also stands a little further away than what it goes around, or hair would be striped by its own
 * lines; much further (6 %) for what is not whole, for the folds of a cape. */
const OUT = 1 / 256, CLOSE = 8 * OUT, BEHIND = 30 * OUT, LINE = [78 / 255, 60 / 255, 44 / 255];
/** From here on a point is whole, nothing is seen through it. */
const WHOLE = 0.98;
/** Below it the 3DS draws no line. */
const ALL = 0.997;
/** Nearer than this nothing is seen, on the DS (a cloud would cover the whole screen) and on the 3DS. */
const NEAR = 5, NEAR_3DS = 1, FAR = 6000;
/** The console's screen, in its own points. */
const SCREEN = [256, 192];

const VERTEX = `attribute vec3 at; attribute vec2 uv; attribute vec4 tint; attribute vec3 normal;
uniform mat4 view; uniform vec4 paint; uniform vec4 put; uniform vec2 turned; uniform float out_; uniform float behind; varying vec2 place; varying vec4 colour;
void main() {
  gl_Position = view * vec4(at, 1.);
  gl_Position.xy += (view * vec4(normal, 0.)).xy * gl_Position.w * out_;
  gl_Position.z += behind;
  vec2 p = uv * put.xy;
  place = vec2(p.x * turned.y - p.y * turned.x, p.x * turned.x + p.y * turned.y) + put.zw;
  colour = vec4(mix(paint.rgb, tint.rgb, tint.a), paint.a);
}`;
const FINE = `#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
`;
// With a number, what is kept is not a colour but that number and how near the point is, for the DS's lines.
const FRAGMENT = `${FINE} uniform sampler2D cloth; uniform vec2 kept; uniform vec4 ink; uniform float number; varying vec2 place; varying vec4 colour;
void main() {
  vec4 c = texture2D(cloth, place) * colour;
  if (c.a <= kept.x || c.a > kept.y) discard;
  vec2 near = fract(min(gl_FragCoord.w * 4., .9999) * vec2(1., 255.));
  gl_FragColor = number > 0. ? vec4(number / 255., near.x - near.y / 255., near.y, 1.) : mix(c, vec4(ink.rgb, 1.), ink.a);
}`;
/** The DS draws a dark line, one of its points wide, inside what stands before something of another number.
 * Not inside the field, whose number is the last one (63, and one more here). */
const POINT = `attribute vec3 at; varying vec2 place; void main() { place = at.xy * .5 + .5; gl_Position = vec4(at.xy, 0., 1.); }`;
const EDGE = `${FINE} uniform sampler2D cloth; uniform vec3 reach; varying vec2 place;
float near(vec4 c) { return c.g + c.b / 255.; }
void main() {
  vec4 here = texture2D(cloth, place);
  float number = floor(here.r * 255. + .5), out_ = 0.;
  if (number < 1. || number > 63.) discard;
  for (int i = 0; i < 12; i++) {
    float turn = float(i) * .5235988;
    vec4 c = texture2D(cloth, place + vec2(cos(turn), sin(turn)) * reach.xy);
    if (abs(c.r - here.r) > .002 && near(c) < near(here)) out_ += 1.;
  }
  gl_FragColor = vec4(0., 0., 0., reach.z * min(1., out_ / 2.));
}`;
/** How dark that line is: the console mixes it half and half. */
const DARK = 17 / 32;

/** Draws scenes on a canvas; null where WebGL is missing. */
export function theatre(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl", { alpha: false, antialias: true, stencil: true, powerPreference: "low-power" });
  if (!gl) return null;
  const built = (texts: [string, string]) => {
    const made = gl.createProgram();
    for (const [i, text] of texts.entries()) {
      const s = gl.createShader(i ? gl.FRAGMENT_SHADER : gl.VERTEX_SHADER);
      if (!made || !s) return null;
      gl.shaderSource(s, text); gl.compileShader(s); gl.attachShader(made, s);
    }
    if (!made) return null;
    gl.linkProgram(made);
    return gl.getProgramParameter(made, gl.LINK_STATUS) ? made : null;
  };
  const program = built([VERTEX, FRAGMENT]), edge = built([POINT, EDGE]);
  if (!program || !edge) return null;
  const where = Object.fromEntries(["view", "paint", "put", "turned", "kept", "out_", "behind", "ink", "number"].map((n) => [n, gl.getUniformLocation(program, n)]));
  const inputs = ([["at", 3, 0], ["uv", 2, 12], ["tint", 4, 20], ["normal", 3, 36]] as const).map(([name, n, from]) => [gl.getAttribLocation(program, name), n, from]);
  let scene: Scene | null = null, open = OPEN, textures: WebGLTexture[][] = [], room = new Float32Array(0);
  const buffer = gl.createBuffer();
  const edgeAt = gl.getAttribLocation(edge, "at"), reach = gl.getUniformLocation(edge, "reach"), corners = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, corners); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), gl.STATIC_DRAW);
  // Beside the picture, the numbers of what is on it.
  const numbers = gl.createTexture(), deep = gl.createRenderbuffer(), aside = gl.createFramebuffer();
  let size = "";
  const toNumbers = (w: number, h: number) => {
    gl.bindFramebuffer(gl.FRAMEBUFFER, aside);
    if (size !== (size = `${w}x${h}`)) {
      gl.bindTexture(gl.TEXTURE_2D, numbers); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
      for (const filter of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, filter, gl.NEAREST);
      gl.bindRenderbuffer(gl.RENDERBUFFER, deep); gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, w, h);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, numbers, 0);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, deep);
    }
    gl.depthMask(true); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  };
  /** The dark lines of the DS, over what is on the picture so far. */
  const edges = (w: number, h: number) => {
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.useProgram(edge); gl.disable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE); gl.disable(gl.STENCIL_TEST); gl.enable(gl.BLEND);
    gl.bindTexture(gl.TEXTURE_2D, numbers); gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    for (const [i] of inputs) gl.disableVertexAttribArray(i);
    gl.enableVertexAttribArray(edgeAt); gl.vertexAttribPointer(edgeAt, 3, gl.FLOAT, false, 0, 0);
    // On a picture smaller than the console's the line stays one point wide, but lighter.
    const point = Math.max(1, h / SCREEN[1]);
    gl.uniform3f(reach, point / w, point / h, DARK * Math.min(1, h / SCREEN[1]));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.disableVertexAttribArray(edgeAt);
    ready();
  };
  const ready = () => {
    gl.useProgram(program); gl.enable(gl.DEPTH_TEST); gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    for (const [i, n, from] of inputs) { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, VERTEX_SIZE * 4, from); }
  };
  const sharp = gl.getExtension("EXT_texture_filter_anisotropic");
  const drop = () => { textures.flat().forEach((t) => gl.deleteTexture(t)); textures = []; scene = null; };
  // A picture repeats in the way of the mesh that shows it: one texture for each way.
  const texture = (n: number, ways: number) => {
    const key = ways & 15, known = (textures[n] ??= [])[key];
    if (known) return known;
    const { width, height, rgba, solid } = scene!.pictures[n], made = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, made);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba);
    for (const [i, side] of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T].entries()) gl.texParameteri(gl.TEXTURE_2D, side, !(key >> i & 1) ? gl.CLAMP_TO_EDGE : key >> (i + 2) & 1 ? gl.MIRRORED_REPEAT : gl.REPEAT);
    // Far stands and grass would sparkle: a smaller copy stands for what is seen small. Not for what has holes
    // (the net of a goal), which would fill up.
    const small = solid && !(width & (width - 1)) && !(height & (height - 1));
    if (small) { gl.generateMipmap(gl.TEXTURE_2D); if (sharp) gl.texParameterf(gl.TEXTURE_2D, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 4); }
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, small ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return (textures[n][key] = made);
  };
  const view = (a: number, b: number, far: number, wide: number) => {
    const c = scene!.camera, near = scene!.wide ? NEAR_3DS : NEAR, of = (k: number) => [0, 1, 2].map((i) => c[a * 9 + k + i] + (c[b * 9 + k + i] - c[a * 9 + k + i]) * far) as Three;
    const eye = of(0), look = of(3), back = unit([eye[0] - look[0], eye[1] - look[1], eye[2] - look[2]]), across = unit(cross(of(6), back)), up = cross(back, across);
    const x = 1 / (open * wide), y = 1 / open, z = (FAR + near) / (near - FAR), w = (2 * FAR * near) / (near - FAR), d = dot(back, eye);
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
      open = s.wide ? OPEN_3DS : OPEN;
      room = new Float32Array(Math.max(0, ...s.things.flatMap((t) => t.meshes.map((m) => m.count))) * VERTEX_SIZE);
    },
    /** `size`: the picture's, in points, for a canvas that is not on the page. */
    draw(seconds: number, size?: [number, number]) {
      const ratio = Math.min(2, window.devicePixelRatio || 1), [w, h] = size ?? [Math.round(canvas.clientWidth * ratio), Math.round(canvas.clientHeight * ratio)];
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h); gl.depthMask(true); gl.clearColor(0.36, 0.45, 0.52, 1); gl.clearStencil(0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
      if (!scene || !w || !h) return;
      const [a, b, far] = frameAt(scene, seconds), wide = w / h;
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      ready();
      const world = view(a, b, far, wide), screen = new Float32Array([16 / SCREEN[0], 0, 0, 0, 0, 16 / SCREEN[1], 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
      const s = scene;
      // What hides what is behind it first, then what is seen through, then what is flat on the picture.
      const turns = [...new Set(s.things.flatMap((t) => t.meshes.map((m) => m.ways >> 14 & 255)))].sort((x, y) => x - y);
      const passes = [[0, -1, 0], ...turns.map((n) => [1, n, 0]), [2, -1, 0]].flatMap((p) => s.wide && p[0] < 2 ? [p, [p[0], p[1], 1]] : [p]);
      // On the DS, the numbers of what hides what is behind it; its lines are drawn from them once they are all there.
      if (!s.wide) passes.splice(1, 0, [0, -1, 2]);
      const stances = new Map<Thing, Float32Array>();
      for (const [pass, turn, kind] of passes) {
       const line = kind === 1 ? 1 : 0, marking = kind === 2;
       if (marking) toNumbers(w, h);
       for (const t of s.things) {
        if (t.flat !== (pass === 2) || t.shown[a] === NONE) continue;
        const from = t.shown[a] * t.size, to = (t.shown[b] === NONE ? t.shown[a] : t.shown[b]) * t.size;
        // The joints glide from a frame to the next; the colours and the pictures jump, as in the game.
        const joints = stances.get(t) ?? Float32Array.from({ length: t.joints * JOINT }, (_, i) => t.states[from + i] + (t.states[to + i] - t.states[from + i]) * far);
        stances.set(t, joints);
        t.meshes.forEach((m, k) => {
          const look = t.joints * JOINT + k * LOOK, picture = t.pictures[from + look + 10], own = (i: number) => t.states[from + look + i], clear = own(3);
          // The 3DS lays what is not whole in its turn, seen through or not: a fist then covers a cloud before it.
          const soft = !(m.ways & WHOLE_LAID) && (s.wide || clear < 0.99 || s.pictures[picture].soft);
          if (clear <= 0 || (line && (!(m.ways & LINED) || (soft && clear < ALL))) || (turn >= 0 && turn !== (m.ways >> 14 & 255)) || (pass < 2 && soft !== (pass === 1))) return;
          for (let i = 0; i < m.count; i++) {
            const c = i * CORNER, j = m.joints[i] * JOINT, [x, y, z] = [m.corners[c], m.corners[c + 1], m.corners[c + 2]];
            for (let n = 0; n < 3; n++) room[c + n] = x * joints[j + n] + y * joints[j + 3 + n] + z * joints[j + 6 + n] + joints[j + 9 + n];
            for (let n = 3; n < 9; n++) room[c + n] = m.corners[c + n];
            if (!line) continue;
            const u = m.corners[c + 9], v = m.corners[c + 10], w = m.corners[c + 11];
            for (let n = 0; n < 3; n++) room[c + 9 + n] = u * joints[j + n] + v * joints[j + 3 + n] + w * joints[j + 6 + n];
            const long = Math.hypot(room[c + 9], room[c + 10], room[c + 11]) || 1;
            for (let n = 9; n < 12; n++) room[c + n] /= long;
          }
          gl.bufferData(gl.ARRAY_BUFFER, room.subarray(0, m.count * VERTEX_SIZE), gl.DYNAMIC_DRAW);
          gl.bindTexture(gl.TEXTURE_2D, texture(picture, m.ways));
          if (pass === 2) gl.disable(gl.DEPTH_TEST);
          const front = m.ways >> 4 & 1, behind = m.ways >> 5 & 1;
          if (front && behind) gl.disable(gl.CULL_FACE); else { gl.enable(gl.CULL_FACE); gl.cullFace(front ? gl.BACK : gl.FRONT); }
          gl.uniformMatrix4fv(where.view, false, pass === 2 ? screen : world);
          gl.uniform4f(where.paint, own(0), own(1), own(2), clear);
          gl.uniform4f(where.put, own(4), own(5), -own(8), own(9));
          gl.uniform2f(where.turned, own(6), own(7));
          gl.uniform1f(where.out_, line ? OUT : 0);
          gl.uniform1f(where.behind, line && (soft ? BEHIND : CLOSE));
          gl.uniform4f(where.ink, LINE[0], LINE[1], LINE[2], line);
          if (line) { gl.enable(gl.CULL_FACE); gl.cullFace(gl.FRONT); }
          const number = m.ways >> 6 & 127;
          gl.uniform1f(where.number, marking ? number : 0);
          const draw = (through: boolean, least: number, most: number, number: number) => {
            if (through) gl.enable(gl.BLEND); else gl.disable(gl.BLEND);
            gl.depthMask(pass < 2 && (s.wide && soft ? !line && !!(m.ways & HIDES) : !through));
            if (number >= 0) { gl.enable(gl.STENCIL_TEST); gl.stencilFunc(number ? gl.NOTEQUAL : gl.ALWAYS, number, 255); gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE); } else gl.disable(gl.STENCIL_TEST);
            gl.uniform2f(where.kept, least, most);
            gl.drawArrays(gl.TRIANGLES, 0, m.count);
          };
          if (line) return draw(false, soft ? ALL : 0.5, 2, -1);
          if (!soft) return draw(false, 0.5, 2, -1);
          if (!number || pass === 2) return draw(true, 0.004, 2, -1);
          // As the console does: what is whole in a surface hides what is behind it, and what is seen through is laid
          // once only over a point for each number (the rays of "Arrêt tout-puissant", yellow among the red ones).
          if (clear > 0.99) draw(false, WHOLE, 2, 0);
          draw(true, 0.004, clear > 0.99 ? WHOLE : 2, number);
        });
       }
       if (marking) edges(w, h);
      }
    },
    end() { drop(); gl.deleteBuffer(buffer); gl.deleteBuffer(corners); gl.deleteTexture(numbers); gl.deleteRenderbuffer(deep); gl.deleteFramebuffer(aside); gl.getExtension("WEBGL_lose_context")?.loseContext(); },
  };
}
