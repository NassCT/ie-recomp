// The coloured fade of a version, drawn by the graphics card: the page is covered by the edition's element, which then
// tears away in its own way (flames burn off, ice breaks in facets, the Ogre's mist drifts, lightning strikes once).
import type { Edition } from "./cartridges";

/** How long it lasts, in milliseconds (tokens.css, --switch, for the plain fade). */
export const switchTime = 900;

const kinds: Record<Edition, number> = { ie1: 0, ice: 1, fire: 2, bomb: 3, ogre: 4, spark: 5, goLight: 5, goShadow: 4 };

const vertex = "attribute vec2 p; void main() { gl_Position = vec4(p, 0., 1.); }";
const fragment = `precision highp float;
uniform vec2 size; uniform float t; uniform int kind; uniform vec3 light, middle, dark;
float hash(vec2 p) { p = fract(p * vec2(123.34, 345.45)); p += dot(p, p + 34.345); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
float fbm(vec2 p) { float v = 0., a = .5; for (int i = 0; i < 5; i++) { v += a * noise(p); p = p * 2.03 + 7.1; a *= .5; } return v; }
// The nearest facet: its own number, and how near its edge is.
vec2 facet(vec2 p) { vec2 i = floor(p), f = fract(p); float a = 9., b = 9.; vec2 id = vec2(0);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) { vec2 g = vec2(x, y); vec2 o = vec2(hash(i + g), hash(i + g + 41.7)); float d = length(g + o - f);
    if (d < a) { b = a; a = d; id = i + g; } else if (d < b) b = d; }
  return vec2(hash(id + 3.3), b - a); }
void main() {
  vec2 uv = gl_FragCoord.xy / size; vec2 p = (gl_FragCoord.xy - .5 * size) / size.y;
  float into = smoothstep(0., .07, t);            // covers
  float off = smoothstep(.3, 1., t);              // tears away
  float n, edge = 0., heat; vec3 c;
  if (kind == 1) {                                 // ice
    vec2 q = p * mat2(.94, .34, -.34, .94); vec2 v = facet(q * vec2(5., 3.2)); vec2 w = facet(q * vec2(13., 8.) + 5.);
    n = .7 * v.x + .3 * (1. - length(p) * .8);
    heat = .35 + .4 * v.x + .25 * w.x; edge = (1. - smoothstep(0., .05, v.y)) + .4 * (1. - smoothstep(0., .04, w.y));
  } else if (kind == 2) {                          // fire
    vec2 q = vec2(p.x * 2.6, p.y * 1.5 - t * 2.6); float w = fbm(q + fbm(q * 1.7));
    n = w * .75 + (1. - uv.y) * .45; heat = w * 1.45 - .3 + (1. - uv.y) * .3;
  } else if (kind == 3) {                          // blast
    float r = length(p); vec2 q = p / (.25 + r + t * .8) * 2.6; float w = fbm(q * 1.6 + fbm(q * 2.2 - t * 2.)); float ring = r - t * 2.1 + w * .35;
    n = .25 + r * .55 + w * .3; heat = w * 1.2 - .22 + .7 * (1. - smoothstep(0., .22, abs(ring)));
  } else if (kind == 4) {                          // the Ogre's spirit
    vec2 q = p * 2.; vec2 d = vec2(fbm(q + vec2(0., -t * 1.4)), fbm(q + vec2(5.2, t * .9))); float w = fbm(q + 2.6 * d + vec2(0., -t * 1.8));
    n = w * .8 + .32; heat = smoothstep(.25, .8, w) * 1.05;
    vec2 e = vec2(abs(p.x) - .23, p.y - .06 - (abs(p.x) - .23) * .55); float eye = smoothstep(.012, -.012, max(length(e * vec2(1., 1.7)) - .13, e.y - .015));
    edge = eye * smoothstep(.12, .3, t) * (1. - smoothstep(.4, .7, t)) * 1.1;
  } else if (kind == 5) {                          // lightning
    float w = fbm(p * 2.4 + t); n = w * .7 + .22; heat = w * .9 - .05; float glow = 0.;
    for (int i = 0; i < 4; i++) { float k = float(i); float x = -.72 + k * .46 + .12 * hash(vec2(k, 2.)); float from = .06 + .05 * k;
      float path = x + p.y * .28 + (noise(vec2(p.y * 5. + k * 9., k)) - .5) * .3 + (noise(vec2(p.y * 17. + k * 4., k + 3.)) - .5) * .09;
      float reach = step(1. - (t - from) * 9., uv.y); glow += reach * .011 / (abs(p.x - path) + .004) * (1. - smoothstep(from + .25, from + .6, t)); }
    edge = min(glow, 1.6);
  } else {                                         // Inazuma Eleven: a slanted sweep
    float s = p.x + p.y * .36; float w = noise(vec2(s * 22., 1.)); n = .5 - s * .42 + w * .1; heat = .3 + .3 * w + .25 * uv.x;
  }
  c = heat < .5 ? mix(dark, middle, clamp(heat * 2., 0., 1.)) : mix(middle, light, clamp(heat * 2. - 1., 0., 1.));
  float left = n - off * 1.35 + .12;               // what is left of the cover here
  float a = smoothstep(0., .1, left);
  float rim = a * (1. - smoothstep(.03, .16, left)) * step(.001, off);
  c = mix(c, light, clamp(rim * .8 + edge * .75, 0., 1.)) + max(edge - 1., 0.) * .3;
  if (kind == 0 || kind == 4 || kind == 5) a = max(a, min(edge, 1.) * (1. - off));
  a *= into; gl_FragColor = vec4(c * a, a);
}`;

const rgb = (hex: string) => { const v = parseInt(hex.trim().slice(1), 16); return [(v >> 16) / 255, ((v >> 8) & 255) / 255, (v & 255) / 255]; };

/** Draws the fade in `canvas`; `end` once it is over. Gives how to stop it, or null when the card cannot draw it. */
export function playSwitch(canvas: HTMLCanvasElement, edition: Edition, end: () => void): (() => void) | null {
  const gl = canvas.getContext("webgl", { alpha: true, premultipliedAlpha: true, antialias: false });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, source); gl.compileShader(s); gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) { console.error("Could not draw the fade", gl.getProgramInfoLog(program)); return null; }
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const corner = gl.getAttribLocation(program, "p");
  gl.enableVertexAttribArray(corner); gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
  const at = (name: string) => gl.getUniformLocation(program, name);
  // Under a thousand lines is enough for a mist, and light for any card.
  const scale = Math.min(1, 900 / Math.max(1, canvas.clientHeight));
  canvas.width = Math.max(1, Math.round(canvas.clientWidth * scale)); canvas.height = Math.max(1, Math.round(canvas.clientHeight * scale));
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.uniform2f(at("size"), canvas.width, canvas.height); gl.uniform1i(at("kind"), kinds[edition]);
  const colours = getComputedStyle(canvas); const of = edition === "bomb" ? "fire" : edition === "goLight" ? "spark" : edition === "goShadow" ? "ogre" : edition;
  ["light", "middle", "dark"].forEach((name, i) => gl.uniform3fv(at(name), rgb(colours.getPropertyValue(`--fx-${of}-${i + 1}`))));
  const time = at("t");
  let frame = 0; let start: number | undefined;
  const draw = (now: number) => {
    start ??= now;
    const t = Math.min(1, (now - start) / switchTime);
    gl.uniform1f(time, t); gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (t < 1) frame = requestAnimationFrame(draw); else end();
  };
  frame = requestAnimationFrame(draw);
  return () => cancelAnimationFrame(frame);
}
