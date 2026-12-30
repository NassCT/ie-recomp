// The DS runtime (diag.cpp/host.cpp) and 3DS runtime (frontend/session.cpp,
// frontend/sdl.cpp) write the same final session and audio summaries. Parse
// those records, not the per-second or cumulative [pacing] debug lines.
export type SessionStatus = "closed" | "ended" | "restart" | "transition" | "interrupted" | "crash" | "unexpected" | "incomplete" | "unknown";

export type SessionSummary = {
  durationSeconds: number;
  frames: number;
  gameSaves: number;
  statesSaved: number | null;
  statesLoaded: number | null;
  fpsDropSeconds: number | null;
  hangs: number | null;
};

export type AudioSummary = {
  underruns: number;
  silenceMs: number;
  droppedFrames: number;
  deviceEvents: number;
  queueTargetMs: number;
};

export type SessionHealth = {
  status: SessionStatus;
  summary: SessionSummary | null;
  audio: AudioSummary | null;
  truncated: boolean;
};

const prefix = /^\s*\d+\s+\d{2}:\d{2}:\d{2}\|\s*/;
const endLine = /^\[session\] end  (\d+)h(\d{2})m(\d{2})s  (\d+) frames  reason: (.+?)  game saves: (\d+)(?:  savestates: (\d+) saved, (\d+) loaded)?(?:  seconds with FPS drops: (\d+))?(?:  hangs: (\d+))?  last screen:(?: .*)?$/;
const audioLine = /^\[audio\] (\d+) underruns \((\d+) ms of silence\), (\d+) frames dropped, (\d+) device events; queue target (\d+) ms$/;

function integer(raw: string | undefined): number | null {
  if (raw === undefined || !/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return Number.isSafeInteger(n) ? n : null;
}

function endStatus(reason: string): SessionStatus {
  switch (reason) {
    case "crashed": return "crash";
    case "restarted by the game":
    case "restarted from the menu": return "restart";
    case "left by train": return "transition";
    case "terminated by signal": return "interrupted";
    case "closed the window":
    case "quit from the menu":
    case "the game ended": return "closed";
    default: return "ended";
  }
}

/** A complete line has the final 'last screen:' field. Optional metrics
 * deliberately stay unknown if their number isn't present. Do not infer a
 * rate from wall-clock session length: pauses, loading and fast forward count. */
function parseEnd(line: string): { status: SessionStatus; summary: SessionSummary } | null {
  const match = endLine.exec(line);
  if (!match) return null;
  const hours = integer(match[1]), minutes = integer(match[2]), seconds = integer(match[3]);
  const frames = integer(match[4]), gameSaves = integer(match[6]);
  if (hours === null || minutes === null || seconds === null || minutes >= 60 || seconds >= 60 || frames === null || gameSaves === null) return null;
  const durationSeconds = hours * 3600 + minutes * 60 + seconds;
  if (!Number.isSafeInteger(durationSeconds)) return null;
  return { status: endStatus(match[5]), summary: {
    durationSeconds, frames, gameSaves,
    statesSaved: integer(match[7]), statesLoaded: integer(match[8]),
    fpsDropSeconds: integer(match[9]), hangs: integer(match[10]),
  } };
}

function parseAudio(line: string): AudioSummary | null {
  const m = audioLine.exec(line);
  if (!m) return null;
  const underruns = integer(m[1]), silenceMs = integer(m[2]), droppedFrames = integer(m[3]);
  const deviceEvents = integer(m[4]), queueTargetMs = integer(m[5]);
  if (underruns === null || silenceMs === null || droppedFrames === null || deviceEvents === null || queueTargetMs === null) return null;
  return { underruns, silenceMs, droppedFrames, deviceEvents, queueTargetMs };
}

/** The latest *observed* session, not the latest completed one. Both runtimes
 * write audio before their final session line; a restarted process can append
 * a new start to the same launcher log. A crash may never write a summary. */
export function sessionHealth(text: string, truncated = false): SessionHealth {
  const blank = (status: SessionStatus = "unknown"): SessionHealth => ({ status, summary: null, audio: null, truncated });
  let result = blank();
  let ended = false;
  for (const raw of text.split(/\r?\n/)) {
    // The engine's file logger adds '<frame> HH:MM:SS| '; its stdout and
    // the launcher's unexpected-end note are unprefixed.
    const line = raw.replace(prefix, "").trim();
    if (/^\[session\] start  \S/.test(line)) {
      result = blank("incomplete");
      ended = false;
      continue;
    }
    // A restart may stop before the new session start is written. Both
    // engines have a separate, earlier boot marker; never carry the old
    // session's numbers into a new process observed after restart.
    if (ended && (result.status === "restart" || result.status === "transition") && (/^\[boot\] ARM9 [0-9A-Fa-f]+\.\.[0-9A-Fa-f]+, entry [0-9A-Fa-f]+$/.test(line)
      || /^\[session\] log \d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}(?:-\d+)?$/.test(line))) {
      result = blank("incomplete");
      ended = false;
      continue;
    }
    if (line.startsWith("[session] end ")) {
      if (ended) result = blank(); // a later end without its start: don't join old audio
      ended = true;
      const parsed = parseEnd(line);
      if (parsed) {
        result = { ...result, ...parsed };
      } else {
        // report.rs appends exactly this marker on abnormal process exit
        // when there is no engine-produced session summary.
        const unexpected = line.startsWith("[session] end  reason: stopped without closing");
        result = { ...result, status: unexpected ? "unexpected" : result.status === "crash" ? "crash" : "incomplete", summary: null };
      }
      continue;
    }
    const audio = parseAudio(line);
    if (audio) {
      // The exact final record is cumulative for one process. Never sum
      // snapshots or associate an audio record after an end with that end.
      if (ended) { result = blank(); ended = false; }
      result = { ...result, audio };
      continue;
    }
    if (/^\[fatal\] .+ at frame \d+; the game stopped$/.test(line) || /^fatal: .+/.test(line)) {
      // The source explicitly terminates on these fatal notices. A summary
      // might follow, but when absent the numbers stay unknown.
      if (ended) { result = blank(); ended = false; }
      result = { ...result, status: "crash", summary: null };
    }
  }
  return result;
}

/** One selected log read. Calling the returned cleanup before selecting
 * another log (or closing the dialog) makes both late success and late
 * failure inert: neither can change the new selection's summary. */
export function readWhileSelected<T>(name: string, read: (name: string) => Promise<T>,
  onRead: (name: string, value: T) => void, onError: (name: string, error: unknown) => void): () => void {
  let selected = true;
  void read(name).then((value) => { if (selected) onRead(name, value); })
    .catch((error) => { if (selected) onError(name, error); });
  return () => { selected = false; };
}

/** Comparison is by exact edition stem, never by title/region prefix. */
export function comparableLogs<T extends { name: string; game: string }>(selected: T, logs: readonly T[]): T[] {
  return logs.filter(log => log.name !== selected.name && log.game === selected.game);
}

/** Counts per wall-clock minute, not a gameplay/audio-quality score. Zero
 * duration and missing summaries are unknown; a measured zero is valid. */
export function sessionRates(health: SessionHealth) {
  const duration = health.summary?.durationSeconds ?? null;
  const rate = (count: number | null | undefined) => count == null || duration == null || duration <= 0 ? null : count / duration * 60;
  return {
    duration,
    fpsDrops: health.summary?.fpsDropSeconds ?? null,
    underruns: health.audio?.underruns ?? null,
    underrunsPerMinute: rate(health.audio?.underruns),
    silenceMs: health.audio?.silenceMs ?? null,
  };
}

/** Only explicit resolution records, not the current launcher setting or a
 * guessed x1 when no changes were logged. Restrict to the latest process. */
export function recordedResolution(text: string): { scale: number; autoObserved: boolean } | null {
  let lastScale: number | null = null;
  let autoObserved = false;
  const reset = () => { lastScale = null; autoObserved = false; };
  let ended = false;
  let started = false;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.replace(prefix, "").trim();
    if (/^\[session\] log \d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}(?:-\d+)?$/.test(line) || /^\[boot\] ARM9 [0-9A-Fa-f]+\.\.[0-9A-Fa-f]+, entry [0-9A-Fa-f]+$/.test(line)) {
      reset(); ended = false; started = false;
    }
    if (/^\[session\] start  \S/.test(line)) {
      if (ended || started) reset();
      ended = false; started = true;
    }
    if (line.startsWith("[session] end ")) { if (ended) reset(); ended = true; continue; }
    const auto = /^(?:\[video\] 3D resolution: auto, from|video: 3D resolution: auto, starting at) x(\d+)$/.exec(line)
      ?? /^(?:\[video\]|video:) 3D resolution \(auto\): x\d+ -> x(\d+) \(/.exec(line);
    const scale = auto ?? /^\[3d\] resolution: x(\d+)$/.exec(line);
    if (!scale) continue;
    const n = integer(scale[1]);
    if (n == null || n < 1 || n > 16) continue;
    if (ended) { reset(); ended = false; started = false; }
    lastScale = n;
    autoObserved ||= !!auto;
  }
  return lastScale === null ? null : { scale: lastScale, autoObserved };
}
