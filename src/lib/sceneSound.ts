// The sound of a technique's scene: one sound effect of the game, as long as the scene, read when it is first heard.

/** What the scenes are heard at: the effects of the game are made for its small speakers. */
const LEVEL = 0.6;
let out: AudioContext | null = null;

/** Whether the scenes are heard: the last choice, silent at first. */
const KEY = "ie-wiki-sound";
export function heardBefore(): boolean {
  try { return localStorage.getItem(KEY) === "1"; } catch { return false; }
}
export function keepHeard(on: boolean) {
  try { localStorage.setItem(KEY, on ? "1" : "0"); } catch { /* this time only */ }
}

/** `read`: the rate (32 bits), then the samples, left and right (16 bits each); nothing for a scene without a sound. */
export function sceneSound(read: () => Promise<ArrayBuffer>) {
  let asked: Promise<AudioBuffer | null> | undefined, source: AudioBufferSourceNode | null = null, turn = 0;
  const load = () => (asked ??= read().then((b) => {
    if (b.byteLength <= 8 || !out) return null;
    const rate = new DataView(b).getUint32(0, true), samples = new Int16Array(b, 4, (b.byteLength - 4) >> 1), frames = samples.length >> 1;
    const buffer = out.createBuffer(2, frames, rate);
    for (let side = 0; side < 2; side++) { const to = buffer.getChannelData(side); for (let i = 0; i < frames; i++) to[i] = samples[2 * i + side] / 32768; }
    return buffer;
  }).catch((e) => { console.error("Could not read the sound of the scene", e); return null; }));
  // Nothing heard: the sound card is given back.
  const stop = () => { turn++; try { source?.stop(); } catch { /* already over */ } source = null; void out?.suspend().catch(() => {}); };
  return {
    /** From this moment of the scene, in seconds. */
    play(seconds: number) {
      stop();
      if (typeof AudioContext === "undefined") return;
      const mine = turn, from = performance.now();
      const context = (out ??= new AudioContext());
      void Promise.all([load(), context.resume()]).then(([buffer]) => {
        // The time it took to read it is over too.
        const at = seconds + (performance.now() - from) / 1000;
        if (!buffer || mine !== turn || at >= buffer.duration) return;
        const level = context.createGain();
        level.gain.value = LEVEL;
        level.connect(context.destination);
        source = context.createBufferSource();
        source.buffer = buffer;
        source.connect(level);
        const mineToo = source;
        source.onended = () => { if (source === mineToo) stop(); };
        source.start(0, at);
      }).catch(() => {});
    },
    stop,
    end: stop,
  };
}
