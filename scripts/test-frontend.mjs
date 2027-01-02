// Zero-dependency automated frontend unit test suite (roadmap 2.3.e, T.1 / LCH-T-01).
// Uses Node 22 built-in `node:test`, `node:assert/strict`, and `node:module` (`registerHooks` +
// `stripTypeScriptTypes`) to import and exercise real TypeScript modules directly from `src/`
// without external test frameworks or temporary build artifacts.
import test, { describe, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { registerHooks, stripTypeScriptTypes } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(import.meta.dirname, "..");
const srcDir = join(root, "src");

/** The text of source files, or of every file of a folder: a page split in several files is one page. */
function sources(...paths) {
  return paths.flatMap((p) => {
    const full = join(srcDir, p);
    return statSync(full).isDirectory() ? readdirSync(full).sort().map((f) => readFileSync(join(full, f), "utf8")) : [readFileSync(full, "utf8")];
  }).join("\n");
}

// ---------- Controllable browser + Tauri test harness ----------

const windowListeners = new Map();
const storageMap = new Map();
const harness = {
  invokeCalls: [],
  dialogPath: null,
  dialogConfirm: async () => false,
  invokeHandler: async (cmd) => {
    if (cmd === "music_native") return false;
    if (cmd === "music_list") return [];
    return null;
  },
  listenHandlers: new Map(),
  setItemCalls: [],
  gamepads: [],
  audioInstances: [],
  playShouldReject: false,
  dispatchWindowEvent(type, ev = {}) {
    const list = [...(windowListeners.get(type) ?? [])];
    for (const entry of list) {
      if (entry.once) windowListeners.get(type)?.delete(entry);
      entry.fn(ev);
    }
  },
  resetStorage() {
    storageMap.clear();
    this.setItemCalls.length = 0;
  },
  resetInvoke(handler) {
    this.invokeCalls.length = 0;
    this.invokeHandler = handler ?? (async (cmd) => {
      if (cmd === "music_native") return false;
      if (cmd === "music_list") return [];
      return null;
    });
  },
};
globalThis.__TEST_HARNESS__ = harness;

globalThis.localStorage = {
  getItem: (k) => (storageMap.has(k) ? storageMap.get(k) : null),
  setItem: (k, v) => {
    harness.setItemCalls.push([k, String(v)]);
    storageMap.set(k, String(v));
  },
  removeItem: (k) => { storageMap.delete(k); },
  clear: () => { storageMap.clear(); },
};

globalThis.window = {
  __TAURI_INTERNALS__: {},
  addEventListener(type, fn, opts) {
    const once = typeof opts === "object" && opts !== null ? !!opts.once : false;
    if (!windowListeners.has(type)) windowListeners.set(type, new Set());
    windowListeners.get(type).add({ fn, once });
  },
  removeEventListener(type, fn) {
    const set = windowListeners.get(type);
    if (!set) return;
    for (const entry of set) if (entry.fn === fn) set.delete(entry);
  },
  dispatchEvent(ev) {
    harness.dispatchWindowEvent(ev?.type ?? String(ev), ev);
    return true;
  },
  setInterval: globalThis.setInterval.bind(globalThis),
  clearInterval: globalThis.clearInterval.bind(globalThis),
  open() {},
};

globalThis.location = { search: "", hash: "" };

Object.defineProperty(globalThis, "navigator", {
  configurable: true,
  value: {
    getGamepads: () => harness.gamepads,
    languages: ["en-US"],
    language: "en-US",
  },
});

class MockAudio {
  constructor() {
    this.src = "";
    this.volume = 1;
    this.currentTime = 0;
    this.paused = true;
    this.playCalls = 0;
    this.pauseCalls = 0;
    this.onended = null;
    this.ontimeupdate = null;
    harness.audioInstances.push(this);
  }
  play() {
    this.playCalls++;
    if (harness.playShouldReject) return Promise.reject(harness.playShouldReject instanceof Error
      ? harness.playShouldReject : Object.assign(new Error("autoplay blocked"), { name: "NotAllowedError" }));
    this.paused = false;
    return Promise.resolve();
  }
  pause() {
    this.pauseCalls++;
    this.paused = true;
  }
}
globalThis.Audio = MockAudio;

// ---------- Node 22 built-in TypeScript + stub loader ----------

const STUBS = {
  "test-stub:tauri-core": `
    export const invoke = async (cmd, args) => {
      const h = globalThis.__TEST_HARNESS__;
      h.invokeCalls.push({ cmd, args });
      return h.invokeHandler(cmd, args);
    };
    export const convertFileSrc = (p) => "asset://" + p;
  `,
  "test-stub:tauri-event": `
    export const listen = async (name, fn) => {
      const h = globalThis.__TEST_HARNESS__;
      if (!h.listenHandlers.has(name)) h.listenHandlers.set(name, new Set());
      h.listenHandlers.get(name).add(fn);
      return () => h.listenHandlers.get(name)?.delete(fn);
    };
  `,
  "test-stub:tauri-window": `
    export const getCurrentWindow = () => ({
      minimize() {}, toggleMaximize() {}, close() {}, startDragging() {},
    });
  `,
  "test-stub:tauri-dialog": `
    export const open = async () => globalThis.__TEST_HARNESS__.dialogPath;
    export const save = async () => globalThis.__TEST_HARNESS__.dialogSavePath ?? null;
    export const confirm = async (text, options) => globalThis.__TEST_HARNESS__.dialogConfirm(text, options);
  `,
  "test-stub:react": `
    export const useState = (init) => [typeof init === "function" ? init() : init, () => {}];
    export const useEffect = () => {};
    export const useCallback = (fn) => fn;
    export const useRef = (v) => ({ current: v });
    export const useMemo = (fn) => fn();
    export const useSyncExternalStore = (_sub, get) => get();
  `,
  "test-stub:i18next": `export default { t: (k) => k };`,
  "test-stub:react-i18next": `export const useTranslation = () => ({ t: (k) => k, i18n: { language: "en" } });`,
  "test-stub:i18n": `
    export const fullLanguages = ["en", "fr", "it", "ja", "es", "de"];
    export default { t: (k) => k };
  `,
  "test-stub:asset": `export default "stub-asset";`,
};

const EXACT_STUBS = new Map([
  ["@tauri-apps/api/core", "test-stub:tauri-core"],
  ["@tauri-apps/api/event", "test-stub:tauri-event"],
  ["@tauri-apps/api/window", "test-stub:tauri-window"],
  ["@tauri-apps/plugin-dialog", "test-stub:tauri-dialog"],
  ["react", "test-stub:react"],
  ["i18next", "test-stub:i18next"],
  ["react-i18next", "test-stub:react-i18next"],
]);

const i18nEntry = join(srcDir, "i18n", "index.ts");

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (EXACT_STUBS.has(specifier)) {
      return { url: EXACT_STUBS.get(specifier), shortCircuit: true };
    }
    if (/\.(webp|png|jpg|svg|css)$/.test(specifier)) {
      return { url: "test-stub:asset", shortCircuit: true };
    }
    if (specifier.startsWith(".") && context.parentURL?.startsWith("file:")) {
      const baseDir = dirname(fileURLToPath(context.parentURL));
      const basePath = resolve(baseDir, specifier);
      const candidates = [basePath, `${basePath}.ts`, `${basePath}.tsx`, join(basePath, "index.ts"), join(basePath, "index.tsx")];
      for (const candidate of candidates) {
        if (existsSync(candidate) && statSync(candidate).isFile()) {
          if (candidate === i18nEntry) {
            return { url: "test-stub:i18n", shortCircuit: true };
          }
          return { url: pathToFileURL(candidate).href, shortCircuit: true };
        }
      }
    }
    return nextResolve(specifier, context);
  },
  load(url, context, nextLoad) {
    if (url in STUBS) {
      return { format: "module", shortCircuit: true, source: STUBS[url] };
    }
    if (url.startsWith("file:") && (url.endsWith(".ts") || url.endsWith(".tsx"))) {
      const raw = readFileSync(fileURLToPath(url), "utf8");
      const source = stripTypeScriptTypes(raw, { mode: "strip" });
      return { format: "module", shortCircuit: true, source };
    }
    return nextLoad(url, context);
  },
});

// Load real en.json catalog so our fake `t` renders authentic launcher translations.
const enCatalog = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "en.json"), "utf8"));
function lookupEn(key, params = {}) {
  const resolveKey = (k) => {
    let cur = enCatalog;
    for (const part of k.split(".")) {
      if (cur && typeof cur === "object" && part in cur) cur = cur[part];
      else return undefined;
    }
    return typeof cur === "string" ? cur : undefined;
  };
  let val = resolveKey(key);
  if (val === undefined && typeof params.count === "number") {
    val = resolveKey(`${key}_${params.count === 1 ? "one" : "other"}`);
  }
  if (val === undefined) return params.defaultValue !== undefined ? String(params.defaultValue) : key;
  return val.replace(/\{\{\s*(\w+)\s*\}\}/g, (_, k) => (k in params ? String(params[k]) : `{{${k}}}`));
}
const t = (key, params) => lookupEn(key, params);

// Import real TypeScript modules under test!
const format = await import("../src/lib/format.ts");
const firstLanguage = await import("../src/lib/firstLanguage.ts");
const errors = await import("../src/lib/errors.ts");
const mobileSettings = await import("../src/lib/mobileSettings.ts");
const prepPolicy = await import("../src/lib/preparation.ts");
const originPolicy = await import("../src/lib/preparationOrigin.ts");
const scale = await import("../src/lib/scale.ts");
const pad = await import("../src/lib/pad.ts");
const nav = await import("../src/lib/nav.ts");
const musicMod = await import("../src/lib/music.ts");
const updates = await import("../src/lib/updates.ts");
const source = await import("../src/data/source.ts");
const achievements = await import("../src/data/achievements.ts");
const virtualList = await import("../src/lib/virtualList.ts");
const cartridges = await import("../src/lib/cartridges.ts");
const search = await import("../src/lib/search.ts");
const keys = await import("../src/lib/keys.ts");
const editorRules = await import("../src/lib/editorRules.ts");
const randomizerLib = await import("../src/lib/randomizer.ts");
const editor3dsLib = await import("../src/lib/editor3ds.ts");
const editorBook = await import("../src/lib/editorBook.ts");
const editorDiff = await import("../src/lib/editorDiff.ts");
const nativeModsLib = await import("../src/lib/nativeMods.ts");
const logHygiene = await import("./check-log-hygiene.mjs");
const i18nCheck = await import("./check-i18n.mjs");
const i18nCatalog = await import("../src/i18n/catalog.ts");
const notesCheck = await import("./check-version-notes.mjs");

// ---------- 1. src/lib/format.ts ----------

describe("src/lib/format.ts", () => {
  test("ago formats just now, minutes, hours, yesterday, and older dates", () => {
    const agoIso = (hours) => new Date(Date.now() - hours * 3600_000).toISOString();
    assert.equal(format.ago(t, agoIso(0.01), "en"), lookupEn("time.now"));
    assert.equal(format.ago(t, agoIso(0.21), "en"), lookupEn("time.minutes", { count: 12 }));
    assert.equal(format.ago(t, agoIso(5.4), "en"), lookupEn("time.hours", { count: 5 }));
    assert.equal(format.ago(t, agoIso(30), "en"), lookupEn("time.yesterday"));
    const old = format.ago(t, "2026-03-05T12:00:00Z", "en-GB");
    assert.match(old, /05\/03/);
  });

  test("playTime pads minutes to two digits", () => {
    assert.equal(format.playTime(t, 0), lookupEn("time.play", { h: 0, m: "00" }));
    assert.equal(format.playTime(t, 65), lookupEn("time.play", { h: 1, m: "05" }));
    assert.equal(format.playTime(t, 760), lookupEn("time.play", { h: 12, m: "40" }));
  });

  test("saveName and saveNameParts handle custom names, new games, chapters, and copies", () => {
    const baseSave = {
      id: "1", player: "Mark", team: "Raimon", chapter: 3, finished: false,
      level: 18, members: 16, playMinutes: 120, lastPlayed: new Date().toISOString(), art: "a18",
    };
    assert.deepEqual(format.saveNameParts(t, baseSave), ["Mark · Chapter 3", null]);
    assert.equal(format.saveName(t, { ...baseSave, name: "Main Run" }), "Main Run");
    assert.equal(format.saveName(t, { ...baseSave, chapter: 1, level: 1 }), lookupEn("saves.newGame"));
    assert.equal(format.saveName(t, { ...baseSave, chapter: 0 }), "Mark");
    assert.deepEqual(format.saveNameParts(t, { ...baseSave, copy: 1 }), ["Mark · Chapter 3", `(${lookupEn("saves.copy")})`]);
    assert.deepEqual(format.saveNameParts(t, { ...baseSave, copy: 3 }), ["Mark · Chapter 3", `(${lookupEn("saves.copyN", { n: 3 })})`]);
  });

  test("size formats KB, decimal/integer MB, and GB", () => {
    assert.equal(format.size(t, 64 * 1024, "en"), "64 KB");
    assert.equal(format.size(t, Math.round(2.5 * 1024 * 1024), "en"), "2.5 MB");
    assert.equal(format.size(t, 25 * 1024 * 1024, "en"), "25 MB");
    assert.equal(format.size(t, 2 * 1024 ** 3, "en"), "2 GB");
  });

  test("saveOrigin identifies foreign cartridge saves and returns null for current cartridge", () => {
    assert.equal(format.saveOrigin(t, "BEEF", "BEEF"), null);
    assert.equal(format.saveOrigin(t, undefined, "BEEF"), null);
    assert.equal(format.saveOrigin(t, "SHORT", "BEEF"), null);
    assert.equal(format.saveOrigin(t, "BEEP", "BEEF"), "Firestorm · EU");
    assert.equal(format.saveOrigin(t, "BEBS", "BEEF"), "Blizzard · ES", "in the launcher's language");
    assert.equal(format.saveOrigin(t, "BEBD", "BEEF"), "Blizzard · DE");
    assert.equal(format.saveOrigin(t, "YEEI", "YEEF"), "Inazuma Eleven · IT");
    assert.equal(format.saveOrigin(t, "ZZZZ", "BEEF"), "ZZZZ");
  });

  test("cartridgeLanguages and cartridgeLanguagesCompact format single and multi-language labels", () => {
    assert.equal(format.languageName("fr"), "Français");
    assert.equal(format.languageName("xx"), "xx");
    assert.equal(format.cartridgeLanguages(["fr"]), "Français");
    assert.equal(format.cartridgeLanguages(["en", "fr", "de"]), "English, Français, Deutsch");
    assert.equal(format.cartridgeLanguagesCompact(["fr"]), "Français");
    assert.equal(format.cartridgeLanguagesCompact(["en", "fr", "de"]), "EN/FR/DE");
    assert.equal(format.cartridgeLanguagesCompact([]), "");
    assert.equal(format.cartridgeLanguagesCompact(undefined), "");
  });
});

// ---------- 2. src/lib/errors.ts ----------

describe("src/lib/errors.ts", () => {
  test("built-in labels are available before inventory without pretending to own or select cartridges", () => {
    const identity = source.gameOfCode("BEEP");
    assert.equal(identity?.region, "EU");
    assert.equal(identity?.ready, false);
    assert.equal(identity?.current, undefined);
    assert.equal(identity?.icon, undefined);
    assert.equal(source.currentGame(), undefined);
    assert.equal(source.musicSource("ie2"), undefined);
    assert.deepEqual(source.knownCodes(), []);
    // Caller edits cannot turn the private identity catalog into owned games.
    identity.ready = true;
    assert.equal(source.gameOfCode("BEEP")?.ready, false);
  });

  test("errorCode extracts Rust Fail codes from strings, Error instances, and ignores plain text", () => {
    const raw = JSON.stringify({ code: "prepare.alreadyRunning", params: {}, message: "The preparation is already running" });
    assert.equal(errors.errorCode(raw), "prepare.alreadyRunning");
    assert.equal(errors.errorCode(new Error(raw)), "prepare.alreadyRunning");
    assert.equal(errors.errorCode(`Error: ${raw}`), "prepare.alreadyRunning");
    assert.equal(errors.errorCode("plain network timeout"), null);
    assert.equal(errors.errorCode("{not valid json"), null);
    assert.equal(errors.errorCode(JSON.stringify({ message: "no code field" })), null);
  });

  test("unlinked cartridge errors identify the actual native code, not translated or unrelated text", () => {
    const raw = JSON.stringify({ code: "editor.cartridgeNotLinked", message: "Associate cartridge" });
    assert.equal(errors.isUnlinkedCartridgeError(raw), true);
    assert.equal(errors.isUnlinkedCartridgeError(new Error(raw)), true);
    assert.equal(errors.isUnlinkedCartridgeError("editor.cartridgeNotLinked"), false);
    assert.equal(errors.isUnlinkedCartridgeError(JSON.stringify({ code: "editor.noCartridge" })), false);
    assert.equal(errors.isUnlinkedCartridgeError(null), false);
    for (const loc of ["en", "fr", "it", "es", "de", "ja"]) {
      const words = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      // The unsupported randomizer and character-rendering failures are distinct messages.
      assert.match(words.randomizer.unavailable, /3/);
      assert.doesNotMatch(words.online.avatar.unavailable, /randomizer|randomizador|ランダマイザー/i);
      assert.notEqual(words.online.avatar.unavailable, words.randomizer.unavailable);
      assert.equal(typeof words.errors.editor.cartridgeNotLinked, "string");
    }
  });

  test("errorText translates Rust error codes, maps given/wanted version ids, and falls back cleanly", () => {
    const otherVersion = JSON.stringify({
      code: "cartridge.otherVersion",
      params: { given: "fireEu", wanted: "fire" },
      message: "fallback",
    });
    const rendered = errors.errorText(otherVersion, t);
    assert.match(rendered, /Firestorm · EU/);
    assert.match(rendered, /Firestorm · FR/);

    // A save of another version names it exactly: original title, region · language, code.
    const otherSave = JSON.stringify({
      code: "saves.otherGame",
      params: { game: "Inazuma Eleven", region: "ES", code: "YEES", version: "YEES" },
      message: "fallback",
    });
    const save = errors.errorText(otherSave, t);
    assert.match(save, /Inazuma Eleven — Spain · Español \(YEES\)/);

    const unknownWithFallback = JSON.stringify({
      code: "future.untranslated",
      params: {},
      message: "English fallback from Rust",
    });
    assert.equal(errors.errorText(unknownWithFallback, t), "English fallback from Rust");

    const unknownCodeOnly = JSON.stringify({ code: "future.onlyCode" });
    assert.equal(errors.errorText(unknownCodeOnly, t), "future.onlyCode");

    assert.equal(errors.errorText(new Error("Raw browser error"), t), "Raw browser error");
  });

  test("a mod of another game is named with its games, never with codes, and goes to a cartridge the player has", async () => {
    const mock = await import("../src/data/mock.ts");
    const err = (game) => JSON.stringify({ code: "mods.otherGame", params: { name: "Élite", game, fits: game, current: "YEEF" }, message: "" });
    const said = errors.errorText(err("BEEF, BEBF"), t);
    assert.match(said, /Élite/);
    assert.match(said, /Inazuma Eleven 2/);
    assert.doesNotMatch(said, /BEEF|BEBF/);
    assert.doesNotMatch(errors.errorText(err("BOEJ"), t), /BOEJ/);

    const has = (...ids) => mock.games.map((g) => ({ ...g, ready: ids.includes(g.id), current: g.id === ids[0] }));
    const pair = ["BEEF", "BEBF"];
    assert.equal(cartridges.modTarget(has("YEEF", "BEBF"), pair, pair)?.id, "BEBF");
    assert.equal(cartridges.modTarget(has("YEEF", "BEBF"), ["BEEF"], pair)?.id, "BEBF", "one half's mod fits the other");
    assert.equal(cartridges.modTarget(has("YEEF", "BEEF", "BEBF"), ["BEBF"], pair)?.id, "BEBF", "the half it names first");
    assert.equal(cartridges.modTarget(has("YEEF", "BEEP"), pair, pair), undefined, "another region is another game");
    assert.deepEqual(cartridges.madeFor(mock.games, pair).versions.map((g) => g.id).sort(), ["BEBF", "BEEF"]);
    const ie3 = mock.games.filter((g) => g.game === "ie3").map((g) => g.id);
    assert.deepEqual(cartridges.madeFor(mock.games, ie3), { all: ["ie3"], versions: [] });
  });
});

// ---------- 3. src/lib/scale.ts ----------

describe("src/lib/scale.ts", () => {
  test("DS scales start with Auto, keep native DS key for 1x, and compute exact 256x192 multiples", () => {
    assert.equal(scale.scales[0].value, "auto");
    assert.equal(scale.scales[0].key, true);
    assert.equal(scale.scales[1].value, "1");
    assert.equal(scale.scales[1].name, "settings.resolution3d.ds");
    assert.deepEqual(
      scale.scales.slice(2).map((s) => [s.n, s.name]),
      [
        [2, "512 × 384"],
        [3, "768 × 576"],
        [4, "1024 × 768"],
        [6, "1536 × 1152"],
        [8, "2048 × 1536"],
      ],
    );
  });

  test("3DS scales start with Auto, keep native 3DS key for 1x, and compute exact 400x240 multiples", () => {
    assert.equal(scale.scales3ds[0].value, "auto");
    assert.equal(scale.scales3ds[1].value, "1");
    assert.equal(scale.scales3ds[1].name, "settings.resolution3d.ctr");
    assert.deepEqual(
      scale.scales3ds.slice(2).map((s) => [s.n, s.name]),
      [
        [2, "800 × 480"],
        [3, "1200 × 720"],
        [4, "1600 × 960"],
        [6, "2400 × 1440"],
        [8, "3200 × 1920"],
      ],
    );
  });

  test("the 3D resolution stops at ×8 in the three games: an older higher value shows as ×8", () => {
    for (const ctr of [false, true]) {
      for (const saved of ["8", "10", "16"]) {
        const { list, value } = scale.resolutionChoices(ctr, saved);
        assert.equal(value, "8", `${saved} ctr=${ctr}`);
        assert.deepEqual(list.map((s) => s.value), ["auto", "1", "2", "3", "4", "6", "8"]);
      }
      // ×5 and ×7 only come from the file: listed while in use.
      assert.deepEqual(scale.resolutionChoices(ctr, "5").list.map((s) => s.value), ["auto", "1", "2", "3", "4", "5", "6", "8"]);
      assert.equal(scale.resolutionChoices(ctr, "auto").value, "auto");
    }
  });

  test("Pictures per second is one choice over interpolate_3d and fps_cap", () => {
    const g = (interpolate, cap, res = "2") => ({ "video.interpolate_3d": interpolate, "video.fps_cap": cap, "video.resolution_3d": res });
    assert.equal(scale.frameRate(g("false", "60")), "original");
    assert.equal(scale.frameRate(g("true", "60")), "unlimited", "an older file's Smooth");
    assert.equal(scale.frameRate(g("true", "30")), "cap30");
    assert.equal(scale.frameRate(g("true", "60", "1")), "original", "a DS game draws none between at its own size");
    assert.equal(scale.frameRate(g("true", "60", "1"), true), "60");
    assert.equal(scale.frameRate(g("true", "unlimited")), "unlimited");
    assert.equal(scale.frameRate(g("false", "unlimited")), "original");
    assert.equal(scale.frameRate(g("true", "unlimited", "1"), true), "unlimited");
    assert.deepEqual(scale.frameRates(true), ["original", "60", "unlimited"]);
    assert.deepEqual(scale.frameRates(true, false), ["original"], "the processor draws no pictures between");
    assert.equal(scale.frameRate(g("true", "unlimited"), true, false), "original");
    assert.equal(scale.frameRate(g("true", "30"), true), "original", "30 stays in the 3DS game's file, without a choice of its own");
    assert.deepEqual(scale.frameRateChanges("60", g("false", "60", "1"), true), { "video.interpolate_3d": "true", "video.fps_cap": "60" });
    assert.deepEqual(scale.frameRateChanges("unlimited", g("false", "60", "1")), { "video.interpolate_3d": "true", "video.fps_cap": "unlimited", "video.resolution_3d": "2" });
    assert.deepEqual(scale.frameRateChanges("original", g("true", "30")), { "video.interpolate_3d": "false", "video.fps_cap": "60" });
    assert.deepEqual(scale.frameRateChanges("cap30", g("true", "60")), { "video.interpolate_3d": "false", "video.fps_cap": "30" });
    assert.equal(scale.frameRateChanges("unlimited", g("false", "60", "1"), true)["video.resolution_3d"], undefined);
  });
});

// ---------- 4. src/lib/pad.ts ----------

describe("src/lib/pad.ts", () => {
  beforeEach(() => {
    harness.resetStorage();
    harness.resetInvoke();
    harness.gamepads = [];
    pad.setPadChoice("auto", false);
  });

  test("styleOf identifies Xbox, PlayStation, Nintendo, and defaults to Xbox", () => {
    assert.equal(pad.styleOf("Xbox Wireless Controller (Vendor: 045e)"), "xbox");
    assert.equal(pad.styleOf("DualSense Wireless Controller (054c)"), "playstation");
    assert.equal(pad.styleOf("Nintendo Switch Pro Controller (057e)"), "nintendo");
    assert.equal(pad.styleOf("Joy-Con (L/R)"), "nintendo");
    assert.equal(pad.styleOf("Generic USB Gamepad"), "xbox");
  });

  test("getPadChoice / setPadChoice / takeGameChoice persist valid choices and ignore invalid ones", () => {
    assert.equal(pad.getPadChoice(), "auto");
    pad.setPadChoice("playstation", false);
    assert.equal(pad.getPadChoice(), "playstation");
    assert.equal(harness.invokeCalls.length, 0);

    pad.takeGameChoice("not-a-valid-style");
    assert.equal(pad.getPadChoice(), "playstation");

    pad.takeGameChoice("nintendo");
    assert.equal(pad.getPadChoice(), "nintendo");
  });

  test("Auto icon mode switches live between keyboard and controller styles via noteInputDevice", () => {
    // No gamepad connected -> always keyboard in auto mode.
    assert.equal(pad.getEffectivePadStyle(), "keyboard");

    // Connect a DualSense controller -> switches to PlayStation.
    harness.gamepads = [{ id: "Sony DualSense Wireless Controller (054c)", mapping: "standard" }];
    pad.noteInputDevice("gamepad", harness.gamepads[0].id);
    assert.equal(pad.getEffectivePadStyle(), "playstation");

    // Pressing keyboard or mouse switches icons live to keyboard even while controller stays plugged in.
    pad.noteInputDevice("keyboard");
    assert.equal(pad.getEffectivePadStyle(), "keyboard");

    // Gamepad input switches back to the active controller's icon style.
    pad.noteInputDevice("gamepad");
    assert.equal(pad.getEffectivePadStyle(), "playstation");

    // Switching to a Nintendo controller updates live.
    harness.gamepads = [{ id: "Nintendo Switch Pro Controller (057e)", mapping: "standard" }];
    pad.noteInputDevice("gamepad", harness.gamepads[0].id);
    assert.equal(pad.getEffectivePadStyle(), "nintendo");

    // Explicit fixed choice overrides auto detection.
    pad.setPadChoice("xbox", false);
    assert.equal(pad.getEffectivePadStyle(), "xbox");
    pad.noteInputDevice("keyboard");
    assert.equal(pad.getEffectivePadStyle(), "xbox");
  });
});

// ---------- 5. src/lib/music.ts ----------

describe("src/lib/music.ts", () => {
  const sampleTracks = [
    { id: "TITLE", seconds: 50, game: "ie2", name: "TITLE" },
    { id: "op00", seconds: 97, game: "ie2", name: "op00" },
    { id: "bg_end", seconds: 219, game: "ie2", name: "bg_end" },
  ];

  beforeEach(() => {
    harness.resetStorage();
    harness.resetInvoke();
    harness.playShouldReject = false;
  });

  test("wrapIndex always returns a safe index in [0, length - 1] for negative offsets", () => {
    assert.equal(musicMod.wrapIndex(0, 3), 0);
    assert.equal(musicMod.wrapIndex(3, 3), 0);
    assert.equal(musicMod.wrapIndex(-1, 3), 2);
    assert.equal(musicMod.wrapIndex(-2, 3), 1);
    assert.equal(musicMod.wrapIndex(-7, 3), 2);
  });

  test("pickNextTrack handles negative wraparound, missing current track, off tracks, and loop=none", () => {
    // Stepping backwards from track 0 wraps to last track (never all[-1]).
    assert.equal(musicMod.pickNextTrack(sampleTracks, [], "TITLE", "all", false, false, true)?.id, "bg_end");
    // Stepping backwards when current is missing (findIndex === -1 -> j === -2) still wraps safely.
    assert.equal(musicMod.pickNextTrack(sampleTracks, [], "UNKNOWN", "all", false, false, true)?.id, "op00");
    // Skips unchecked tracks.
    assert.equal(musicMod.pickNextTrack(sampleTracks, ["op00"], "TITLE", "all", false, false, false)?.id, "bg_end");
    // Loop none stops at the end of the queue when a track finishes naturally.
    assert.equal(musicMod.pickNextTrack(sampleTracks, [], "bg_end", "none", false, true, false), undefined);
    // Shuffle avoids repeating current when multiple tracks are queued.
    assert.equal(musicMod.pickNextTrack(sampleTracks, [], "TITLE", "all", true, false, false, () => 0)?.id, "op00");
  });

  test("localStorage writes are debounced on rapid updates and flushed immediately on pause / beforeunload", () => {
    const { music } = musicMod;
    music.flush();
    harness.setItemCalls.length = 0;

    // Rapid volume slider drags should NOT hit localStorage synchronously on every tick.
    music.setVolume(0.2);
    music.setVolume(0.4);
    music.setVolume(0.6);
    assert.equal(harness.setItemCalls.length, 0);

    // Firing beforeunload flushes exactly once with the latest volume.
    harness.dispatchWindowEvent("beforeunload");
    assert.equal(harness.setItemCalls.length, 1);
    assert.equal(JSON.parse(harness.setItemCalls[0][1]).volume, 0.6);

    // Second flush with no dirty changes does not write redundantly.
    harness.dispatchWindowEvent("beforeunload");
    assert.equal(harness.setItemCalls.length, 1);

    // Firing pagehide also flushes debounced writes cleanly.
    music.setVolume(0.45);
    assert.equal(harness.setItemCalls.length, 1);
    harness.dispatchWindowEvent("pagehide");
    assert.equal(harness.setItemCalls.length, 2);
    assert.equal(JSON.parse(harness.setItemCalls[1][1]).volume, 0.45);

    // Suspending (pausing for game launch) flushes pending preference changes immediately.
    music.setVolume(0.35);
    assert.equal(harness.setItemCalls.length, 2);
    music.suspend(true);
    assert.equal(harness.setItemCalls.length, 3);
    assert.equal(JSON.parse(harness.setItemCalls[2][1]).volume, 0.35);
    music.suspend(false);
  });

  test("debounced localStorage write fires once after quiet period and ignores playback time updates", async () => {
    const { music } = musicMod;
    music.flush();
    harness.setItemCalls.length = 0;

    music.setVolume(0.25);
    music.setVolume(0.5);
    // Simulate playback progress updates while volume write is pending: must not force extra writes.
    const audio = harness.audioInstances.at(-1);
    if (audio?.ontimeupdate) {
      audio.currentTime = 12;
      audio.ontimeupdate();
      audio.currentTime = 13;
      audio.ontimeupdate();
    }
    assert.equal(harness.setItemCalls.length, 0);

    await new Promise((r) => setTimeout(r, 300));
    assert.equal(harness.setItemCalls.length, 1);
    assert.equal(JSON.parse(harness.setItemCalls[0][1]).volume, 0.5);

    // Pure playback time tick after flush must never touch localStorage at all.
    if (audio?.ontimeupdate) {
      audio.currentTime = 20;
      audio.ontimeupdate();
    }
    await new Promise((r) => setTimeout(r, 300));
    assert.equal(harness.setItemCalls.length, 1);
  });

  test("generation guard ignores stale async music_track resolution after track switch or suspend", async () => {
    const { music } = musicMod;
    let resolveSlowTrack;
    harness.resetInvoke((cmd, args) => {
      if (cmd === "music_native") return Promise.resolve(false);
      if (cmd === "music_list") return Promise.resolve(sampleTracks);
      if (cmd === "music_track" && args?.id === "TITLE") {
        return new Promise((resolve) => { resolveSlowTrack = resolve; });
      }
      if (cmd === "music_track" && args?.id === "op00") {
        return Promise.resolve("/tmp/op00.ogg");
      }
      return Promise.resolve(null);
    });

    await music.load();
    music.suspend(false);
    music.play("TITLE");
    // Wait for `await isNative()` to settle and enter `invoke("music_track", { id: "TITLE" })`.
    await new Promise((r) => setTimeout(r, 10));
    assert.ok(resolveSlowTrack, "expected TITLE track request to be in flight");

    // Before TITLE resolves, switch to op00 and suspend (pause).
    music.play("op00");
    music.suspend(true);
    const audio = harness.audioInstances.at(-1);
    const playsBefore = audio?.playCalls ?? 0;

    // Now the stale TITLE load resolves: generation guard must drop it without playing TITLE.
    resolveSlowTrack("/tmp/TITLE.ogg");
    await new Promise((r) => setTimeout(r, 10));

    assert.equal(music.get().current, "op00");
    assert.notEqual(audio?.src, "asset:///tmp/TITLE.ogg");
    assert.equal(audio?.playCalls ?? 0, playsBefore);
    music.suspend(false);
    music.flush();
  });

  test("only a NotAllowedError gets a gesture retry; real media and read failures stay explicit", async () => {
    const { music, musicPlaybackFailure } = musicMod;
    const wait = () => new Promise(resolve => setTimeout(resolve, 10));
    assert.equal(musicPlaybackFailure(Object.assign(new Error("policy"), { name: "NotAllowedError" })), "gesture");
    assert.equal(musicPlaybackFailure(Object.assign(new Error("bad format"), { name: "NotSupportedError" })), "error");
    assert.equal(musicPlaybackFailure(new Error("not allowed in text only")), "error");
    assert.equal(musicPlaybackFailure(null), "error");
    harness.resetInvoke((cmd, args) => {
      if (cmd === "music_native") return false;
      if (cmd === "music_list") return sampleTracks;
      if (cmd === "music_track") return `/tmp/synthetic-${args?.id}.wav`;
      return null;
    });
    await music.load("synthetic-policy");
    music.suspend(false);
    harness.playShouldReject = Object.assign(new Error("policy"), { name: "NotAllowedError" });
    music.play("TITLE"); await wait();
    assert.equal(music.get().playback, "gesture");
    assert.equal(music.get().playing, true);
    assert.ok((windowListeners.get("pointerdown")?.size ?? 0) > 0);
    harness.playShouldReject = false;
    harness.dispatchWindowEvent("pointerdown"); await wait();
    assert.equal(music.get().playback, "playing");

    harness.playShouldReject = Object.assign(new Error("invalid file"), { name: "NotSupportedError" });
    music.play("op00"); await wait();
    assert.equal(music.get().playback, "error");
    assert.equal(music.get().playing, true); // preference remains unchanged
    const a = harness.audioInstances.at(-1), before = a.playCalls;
    harness.dispatchWindowEvent("pointerdown"); await wait();
    assert.equal(a.playCalls, before); // no magic first-click retry for a bad file

    harness.playShouldReject = false;
    music.retry(); await wait();
    assert.equal(music.get().playback, "playing");
    const previousError = harness.audioInstances.at(-1).onerror;
    music.play("bg_end"); await wait();
    assert.equal(music.get().playback, "playing");
    previousError(); // stale media error from previous element
    assert.equal(music.get().playback, "playing");
    harness.audioInstances.at(-1).onerror();
    assert.equal(music.get().playback, "error");

    harness.resetInvoke((cmd) => {
      if (cmd === "music_list") return sampleTracks;
      if (cmd === "music_track") throw new Error("asset unavailable");
      return false;
    });
    music.retry(); await wait();
    assert.equal(music.get().playback, "error");
    music.suspend(true); music.flush();
  });

  test("Android music waits for verified linked sources and grants only the exact validated cache file", () => {
    const app = sources("App.tsx"), player = sources("lib/music.ts"), menu = sources("components/MusicMenu.tsx");
    const listening = readFileSync(join(root, "src-tauri/src/commands/listening.rs"), "utf8");
    const asset = readFileSync(join(root, "src-tauri/src/music_asset.rs"), "utf8");
    const mobile = readFileSync(join(root, "src-tauri/src/mobile.rs"), "utf8");
    assert.match(app, /picker.reload\(\).then\(\(verified\) => \{\s*if \(android && verified\)/);
    assert.ok(app.includes("void musicPlayer.load(key)"));
    assert.ok(player.includes("verifiedMusicInventory"));
    assert.match(sources("data/source.ts"), /android \? g.cartridgeLinked === true : g.ready/);
    assert.ok(listening.includes("crate::mobile::cartridge_source(v)?"));
    assert.match(listening, /music_asset::exact_file[\s\S]*?let scope = app.asset_protocol_scope\(\)[\s\S]*?scope.allow_file\(&path\)[\s\S]*?scope.is_allowed\(&path\)/);
    assert.ok(listening.includes("grants.revoked.get"));
    assert.ok(listening.includes("asset_protocol_scope().forbid_file(file)"));
    assert.ok(!listening.includes("allow_directory("));
    assert.ok(mobile.includes("revoke_changed_mobile_music(app)"));
    assert.ok(asset.includes('["mobile-ui", "music-cache", source_stem, stamp]'));
    assert.ok(asset.includes("file.read_exact(&mut h)"));
    assert.ok(asset.includes("single_link"));
    assert.ok(menu.includes('m.playback === "playing"'));
    assert.ok(menu.includes('m.playback === "error"'));
  });

  test("music list failure preserves the verified list and stale results cannot override a newer snapshot", async () => {
    const { music } = musicMod;
    music.suspend(true);
    harness.resetInvoke(cmd => cmd === "music_list" ? sampleTracks : false);
    await music.load("synthetic-list");
    assert.equal(music.get().listError, false);
    harness.resetInvoke(cmd => { if (cmd === "music_list") throw new Error("not available"); return false; });
    await music.load("synthetic-list");
    assert.equal(music.get().listError, true);
    assert.deepEqual(music.get().tracks, sampleTracks);
    const pending = [];
    harness.resetInvoke(cmd => cmd === "music_list" ? new Promise(resolve => pending.push(resolve)) : false);
    const stale = music.load("synthetic-old"), latest = music.load("synthetic-new");
    pending[1]([sampleTracks[1]]); await latest;
    pending[0](sampleTracks); await stale;
    assert.deepEqual(music.get().tracks, [sampleTracks[1]]);
    assert.equal(music.get().listError, false);
    music.flush();
  });

  test("IE3 3DS tracks integrate cleanly alongside IE2 and IE1 with preserved bare IE2 IDs", async () => {
    const { music } = musicMod;
    const allGamesTracks = [
      ...sampleTracks,
      { id: "ie1:TITLE", seconds: 42.0, game: "ie1", name: "TITLE" },
      { id: "ie1:op00", seconds: 88.2, game: "ie1", name: "op00" },
      { id: "ie1:bg_end", seconds: 191.0, game: "ie1", name: "bg_end" },
      { id: "ie3:TITLE", seconds: 49.9, game: "ie3", name: "TITLE" },
      { id: "ie3:op00", seconds: 96.0, game: "ie3", name: "op00" },
      { id: "ie3:bg_end", seconds: 287.4, game: "ie3", name: "bg_end" },
    ];
    const requested = [];
    harness.resetInvoke((cmd, args) => {
      if (cmd === "music_native") return Promise.resolve(false);
      if (cmd === "music_list") return Promise.resolve(allGamesTracks);
      if (cmd === "music_track") {
        requested.push(args?.id);
        return Promise.resolve(`/tmp/${String(args?.id).replace(":", "-")}-axgp-en.wav`);
      }
      return Promise.resolve(null);
    });

    await music.load();
    assert.equal(music.get().tracks?.length, 9);
    // Stepping backwards from bare IE2 TITLE wraps around to IE3 ending credits.
    assert.equal(musicMod.pickNextTrack(allGamesTracks, [], "TITLE", "all", false, false, true)?.id, "ie3:bg_end");
    // Stepping forward from IE1 ending credits moves into IE3 title theme.
    assert.equal(musicMod.pickNextTrack(allGamesTracks, [], "ie1:bg_end", "all", false, false, false)?.id, "ie3:TITLE");
    // Playing an IE3 track requests music_track with its exact prefixed ID.
    music.suspend(false);
    music.play("ie3:op00");
    await new Promise((r) => setTimeout(r, 10));
    assert.equal(music.get().current, "ie3:op00");
    assert.ok(requested.includes("ie3:op00"), `expected ie3:op00 request, got ${JSON.stringify(requested)}`);
    music.suspend(true);
    music.flush();
  });
});

describe("Launcher deferred route manifest", () => {
  test("initial closure counts static shared chunks once; dynamic routes stay deferred", async () => {
    const { startupGraph, routeProblems, deferredRouteEntries } = await import("./startup-bundle.mjs");
    const manifest = {
      "index.html": { file: "index.js", isEntry: true, imports: ["common", "also-common"], dynamicImports: deferredRouteEntries },
      common: { file: "common.js", imports: ["also-common"] },
      "also-common": { file: "shared.js" },
      ...Object.fromEntries(deferredRouteEntries.map((key, i) => [key, { file: `page-${i}.js`, isDynamicEntry: true, imports: ["common"] }])),
    };
    const graph = startupGraph(manifest);
    assert.deepEqual([...graph.initial].sort(), ["common.js", "index.js", "shared.js"]);
    assert.equal(graph.deferred.size, 8);
    assert.deepEqual(routeProblems(manifest, '<script src="index.js"></script>', graph), []);
    assert.equal(routeProblems(manifest, '<link rel="modulepreload" href="page-0.js">', graph).length, 1);
    manifest["index.html"].imports.push(deferredRouteEntries[1]);
    assert.equal(routeProblems(manifest, "", startupGraph(manifest)).length, 1);
  });
  test("only the chosen route suspends and a hidden wiki search reads neither code nor data", () => {
    const app = sources("App.tsx");
    for (const page of ["Achievements", "Editor", "Gallery", "Mods", "Multiplayer", "Saves", "Settings", "Wiki"]) {
      assert.ok(app.includes(`lazy(() => import("./pages/${page}")`));
      assert.ok(!app.includes(`from "./pages/${page}"`), `${page} still imported eagerly`);
    }
    assert.ok(app.includes("{prepping && <Preparation"), "ongoing preparation is outside suspense");
    assert.ok(app.includes('{!solo && <LazyPage quiet={page === "settings"}><Multiplayer'));
    assert.ok(app.includes("wikiOffered && search && mode ==="));
    const search = sources("app/useWikiItems.ts");
    assert.ok(search.indexOf("if (!game) return") < search.indexOf('import("./wikiSearch")'));
    assert.ok(search.includes("if (!alive) return") && search.includes("if (alive) setRead"));
    const fallback = sources("app/LazyPage.tsx");
    assert.ok(fallback.includes('role={failed ? "alert" : "status"}'));
    assert.ok(!/autoFocus|tabIndex|\.focus\(/.test(fallback));
  });
});

describe("Android storage snapshot", () => {
  test("concurrent Settings readers share one read-only IPC; refresh makes a new request", async () => {
    const report = { freeBytes: 240_000, categories: [{ id: "data", bytes: 42, partial: true }] };
    let resolveScan;
    harness.resetInvoke(() => new Promise(resolve => { resolveScan = resolve; }));
    const first = source.mobileStorageSnapshot();
    const second = source.mobileStorageSnapshot();
    assert.equal(first, second);
    assert.deepEqual(harness.invokeCalls, [{ cmd: "mobile_storage_snapshot", args: undefined }]);
    resolveScan(report);
    assert.deepEqual(await first, report);
    harness.resetInvoke(async () => null);
    assert.equal(await source.mobileStorageSnapshot(), null);
    assert.equal(harness.invokeCalls.length, 1);
  });
  test("failed storage scans can be retried without cached or fabricated bytes", async () => {
    harness.resetInvoke(async () => { throw new Error("unavailable"); });
    await assert.rejects(source.mobileStorageSnapshot(), /unavailable/);
    const report = { freeBytes: null, categories: [{ id: "cache", bytes: 0, partial: true }] };
    harness.resetInvoke(async () => report);
    assert.deepEqual(await source.mobileStorageSnapshot(), report);
    assert.deepEqual(harness.invokeCalls, [{ cmd: "mobile_storage_snapshot", args: undefined }]);
  });
});

// ---------- 6. src/lib/updates.ts & src/data/source.ts ----------

describe("Android game settings match the two phone engines", () => {
  test("DS phone layout and 3DS phone mode use real separate keys", () => {
    const ds = mobileSettings.phoneDisplay({ "video.layout": "phone", "video.phone_screens": "stacked" }, false);
    assert.equal(ds.phone, true);
    assert.equal(ds.arrangement, "stacked");
    assert.deepEqual(ds.dsLayouts, ["phone", "stacked", "side-by-side", "single"]);
    assert.equal(mobileSettings.phoneDisplay({ "video.layout": "single" }, false).phone, false);
    assert.equal(mobileSettings.phoneDisplay({ "video.layout": "hybrid" }, true).phone, true);
    assert.equal(mobileSettings.phoneDisplay({ "touch.controls": "off" }, true).controls, "off");
  });
  test("a non-phone DS choice clears desktop screen overrides", () => {
    assert.deepEqual(mobileSettings.mobileLayoutChanges("phone"), { "video.layout": "phone" });
    for (const layout of ["stacked", "side-by-side", "single"]) {
      assert.deepEqual(mobileSettings.mobileLayoutChanges(layout), {
        "video.layout": layout, "video.widescreen": "off", "video.second_window": "false",
      });
    }
  });
  test("search excludes unavailable desktop and console-specific Android rows", () => {
    for (const key of ["mode", "layout", "secondWindow", "windowScale", "integerScale", "wideSide", "pip"]) {
      assert.equal(mobileSettings.androidSettingVisible(key, false), false);
      assert.equal(mobileSettings.androidSettingVisible(key, true), false);
    }
    assert.equal(mobileSettings.androidSettingVisible("widescreen", false), false);
    assert.equal(mobileSettings.androidSettingVisible("widescreen", true), true);
    assert.equal(mobileSettings.androidSettingVisible("vsync", false), false);
    assert.equal(mobileSettings.androidSettingVisible("vsync", true), true);
    assert.equal(mobileSettings.androidSettingVisible("textFont", false), false);
    assert.equal(mobileSettings.androidSettingVisible("textFont", true), true);
    assert.equal(mobileSettings.androidSettingVisible("mobile.layout", false), true);
    assert.equal(mobileSettings.androidSettingVisible("mobile.layout", true), false);
    assert.equal(mobileSettings.androidSettingVisible("mobile.suspendState", true), false);
    assert.equal(mobileSettings.androidSettingVisible("mobile.touchMode", true), true);
  });
  test("native-only controls are wired and hidden trials stay hidden", () => {
    const display = sources("pages/settings/Display.tsx");
    const controls = sources("pages/settings/Controls.tsx");
    const play = sources("pages/settings/Play.tsx");
    assert.match(display, /isAndroidLauncher\(\)/);
    assert.match(display, /mobileLayoutChanges\(v\)/);
    assert.match(display, /"video.phone_screens"/);
    assert.match(display, /values=\{\["ds", "game_hd", "sharp"\]\}/);
    assert.match(controls, /"touch.controls"/);
    for (const key of ["opacity", "size", "autohide"]) assert.match(controls, new RegExp(`slider\\("${key}"`));
    assert.match(controls, /trialsOffered && !multi/);
    assert.doesNotMatch(controls, /"touch.haptic"/);
    assert.doesNotMatch(play, /"photo.replay_offer"/);
    assert.match(play, /isAndroidLauncher\(\) && !ctr/);
  });
});

describe("trustworthy preparation state and progress", () => {
  const snapshot = (extra = {}) => ({ jobId: null, running: false, cancelling: false, unknown: false,
    step: null, detected: null, terminal: null, elapsedMs: null, observedOnly: false, nativeRecovered: false, nativeInterrupted: false, ...extra });
  test("stale jobs and repeated terminal events never end the next preparation", () => {
    const order = new prepPolicy.PreparationOrder();
    assert.equal(order.accept(1), true);
    assert.equal(order.finish(1), true);
    assert.equal(order.finish(1), false);
    assert.equal(order.accept(2), true);
    assert.equal(order.accept(1), false);
    assert.equal(order.finish(1), false);
    const current = { jobId: 2, busy: true };
    assert.equal(prepPolicy.prepStatusAction(snapshot({ jobId: 1, running: true }), current, false, order), "ignore");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ jobId: 1, terminal: { jobId: 1, ok: true, error: null } }), current, false, order), "ignore");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ jobId: 2, terminal: { jobId: 2, ok: false, cancelled: true, error: null } }), current, false, order), "terminal");
  });
  test("lost status, local reservation, and recovered native preparation are distinct", () => {
    const order = new prepPolicy.PreparationOrder();
    const pending = { jobId: null, busy: true };
    assert.equal(prepPolicy.prepStatusAction(snapshot(), pending, true, order), "ignore");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ running: true, unknown: true }), pending, false, order), "unattached");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ unknown: true }), pending, false, order), "unknown");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ jobId: 4, running: true, observedOnly: true }), pending, false, order), "attach");
    assert.equal(prepPolicy.prepStatusAction(snapshot(), pending, false, order), "recovered");
    assert.equal(prepPolicy.prepStatusAction(snapshot({ nativeRecovered: true }), { jobId: null, busy: false }, false, order), "recovered");
  });
  test("only real PC byte/file steps have measured progress; Android and final checks never claim percent", () => {
    assert.deepEqual(prepPolicy.measuredPreparation({ step: "compile", detail: "10|3", progress: 0.3 }, false),
      { fraction: 0.3, files: { done: 3, total: 10, threads: 3, reused: 0 } });
    assert.equal(prepPolicy.measuredPreparation({ step: "compile", detail: "10|3|2", progress: 0.3 }, false).files.reused, 2);
    assert.deepEqual(prepPolicy.measuredPreparation({ step: "compile", detail: "10|3|2|4", progress: 0.7 }, false), { fraction: 0.7, files: { done: 4, total: 10, threads: 3, reused: 2 } });
    for (const step of [
      { step: "compile", detail: "10|3", progress: 0.99 },
      { step: "link", detail: "", progress: 1 },
      { step: "done", detail: "", progress: 1 },
    ]) assert.deepEqual(prepPolicy.measuredPreparation(step, true), { fraction: null, files: null });
    for (const step of [
      { step: "compile", detail: "", progress: 0.5 }, { step: "compile", detail: "0|0", progress: 0.5 },
      { step: "read", detail: "", progress: -1 }, { step: "done", detail: "", progress: 1 },
      { step: "verify", detail: "", progress: NaN }, { step: "pack", detail: "", progress: 2 },
    ]) assert.deepEqual(prepPolicy.measuredPreparation(step, false), { fraction: null, files: null });
    assert.equal(prepPolicy.measuredPreparation({ step: "verify", detail: "", progress: 0.2 }, false).fraction, 0.2);
  });
  test("Android exact compile units are strictly optional and never become a game percentage", () => {
    const sample = { attempt: 1, completed: 3, total: 10, reused: 2, sourceBytesDone: 400, sourceBytesTotal: 1000, cacheVerified: true };
    const step = { step: "compile", detail: "", progress: -1, compileMeasurement: sample };
    assert.deepEqual(prepPolicy.androidCompileMeasurement(step, true, false), sample);
    assert.deepEqual(prepPolicy.measuredPreparation(step, true), { fraction: null, files: null });
    assert.equal(prepPolicy.androidCompileMeasurement(step, true, true), null, "lost status hides live counters");
    assert.equal(prepPolicy.androidCompileMeasurement(step, false, false), null);
    assert.equal(prepPolicy.androidCompileMeasurement({ step: "compile", detail: "", progress: 0.9 }, true, false), null, "legacy kit has no denominator");
    assert.equal(prepPolicy.androidCompileMeasurement({ ...step, step: "link" }, true, false), null);
    for (const bad of [
      { attempt: 0 }, { attempt: 3 }, { completed: 11 }, { reused: 4 }, { total: 0 },
      { total: 0x80000000 }, { sourceBytesDone: 1001 }, { sourceBytesTotal: Infinity },
      { completed: 0, reused: 0 }, { completed: 10 }, { cacheVerified: "yes" },
      { sourceBytesDone: -1 }, { sourceBytesDone: 3.5 }, { sourceBytesTotal: Number.MAX_SAFE_INTEGER + 1 },
    ]) assert.equal(prepPolicy.androidCompileMeasurement({ ...step, compileMeasurement: { ...sample, ...bad } }, true, false), null);
    const retry = { ...sample, attempt: 2, completed: 0, reused: 0, sourceBytesDone: 0, cacheVerified: false };
    assert.deepEqual(prepPolicy.androidCompileMeasurement({ ...step, compileMeasurement: retry }, true, false), retry);
    const ready = { ...sample, completed: 10, sourceBytesDone: 1000 };
    assert.deepEqual(prepPolicy.androidCompileMeasurement({ ...step, compileMeasurement: ready }, true, false), ready);
    assert.equal(prepPolicy.measuredPreparation({ ...step, compileMeasurement: ready }, true).fraction, null);
  });
  test("actual service elapsed samples are finite, monotone and never extrapolated", () => {
    const clock = prepPolicy.nativeClock(1234, 100);
    assert.deepEqual(clock, { baseMs: 1234, at: 100, observedOnly: false, native: true });
    assert.equal(prepPolicy.elapsedMs(clock, 99999), 1234, "actual last service report, not timer estimate");
    assert.equal(prepPolicy.nativeClock(1200, 200, clock), null, "stale sample");
    assert.equal(prepPolicy.nativeClock(1500, 200, clock).baseMs, 1500);
    for (const bad of [null, undefined, -1, NaN, Infinity, 1.5, "12", Number.MAX_SAFE_INTEGER + 1]) {
      assert.equal(prepPolicy.nativeClock(bad, 100), null);
    }
    assert.equal(prepPolicy.nativeClock(12, Infinity), null);
  });
  test("elapsed time is monotone and phase selection never fills skipped steps", () => {
    assert.equal(prepPolicy.elapsedMs({ baseMs: 1000, at: 20, observedOnly: true }, 10), 1000);
    assert.equal(prepPolicy.elapsedMs({ baseMs: 1000, at: 20, observedOnly: true }, 1020), 2000);
    assert.equal(prepPolicy.elapsedLabel(0), "00:00");
    assert.equal(prepPolicy.elapsedLabel(3661000), "1:01:01");
    assert.equal(prepPolicy.preparationPhase(null), -1);
    assert.equal(prepPolicy.preparationPhase({ step: "unreported", detail: "", progress: -1 }), -1);
    assert.equal(prepPolicy.preparationPhase({ step: "link", detail: "", progress: -1 }), 3);
  });
  test("the time left comes from the pace seen, and from nothing else", () => {
    const s = 1000, pace = new prepPolicy.CompilePace(), left = (done, total, at, reused = 0) => pace.left(done, total, done, reused, at);
    assert.equal(left(0, 100, 0), null);
    assert.equal(left(10, 100, 10 * s), null, "too early to tell");
    assert.equal(left(20, 100, 40 * s), 160 * s);
    assert.equal(left(50, 100, 100 * s), 100 * s);
    assert.equal(left(50, 100, 110 * s), 50 * 70 / 30 * s, "a long file slows the pace");
    assert.equal(left(100, 100, 200 * s), null, "nothing left");
    // A retry, another game, the phone asleep, a clock gone back: measured again.
    assert.equal(left(0, 100, 201 * s), null);
    assert.equal(left(50, 100, 251 * s), 50 * s);
    assert.equal(left(60, 200, 252 * s), null);
    assert.equal(left(100, 200, 292 * s), 100 * s);
    assert.equal(left(110, 200, 500 * s), null);
    assert.equal(left(120, 200, 400 * s), null);
    for (const bad of [[1, 0], [-1, 10], [11, 10], [NaN, 10], [1, NaN]]) assert.equal(pace.left(bad[0], bad[1], 1, 0, 0), null);
    assert.equal(pace.left(1, 10, 1, 0, NaN), null);
    assert.equal(pace.left(1, 10, 1, 2, 0), null);

    // 230 files taken from before in ten seconds, then 30 to compile, ten seconds each: it says
    // nothing while that minute is in sight, then the truth.
    const kept = new prepPolicy.CompilePace();
    for (let t = 0; t <= 10; t++) assert.equal(kept.left(23 * t, 260, 23 * t, 23 * t, t * s), null);
    for (let t = 11; t < 310; t++) {
      const done = 230 + Math.floor((t - 10) / 10), said = kept.left(done, 260, done, 230, t * s), real = (310 - t) * s;
      if (t < 70) assert.equal(said, null);
      else assert.ok(Math.abs(said - real) <= 0.25 * real + 15 * s, `${t}: ${said} for ${real}`);
    }
  });
  test("UI connects recovery, real status and selection guards to the backend", () => {
    const hook = sources("lib/preparation.ts"), ui = sources("components/Preparation.tsx"), app = sources("App.tsx");
    assert.match(hook, /seen === revision.current/);
    assert.match(hook, /prepareStatus\(\)/);
    assert.match(hook, /visibilitychange/);
    assert.match(ui, /now.shown !== askedVersion/);
    assert.match(ui, /disabled=\{cancelling \|\| prep.jobId === null\}/);
    assert.doesNotMatch(ui, /Math.round\(value \* 100\)/);
    assert.match(ui, /androidCompileMeasurement\(step, android, unknown \|\| cancelling\)/);
    assert.match(ui, /nativeCacheVerified.*nativeCacheAccepted/);
    const nativeBridge = readFileSync(join(root, "src-tauri/mobile/android/MobileHostPlugin.kt"), "utf8");
    const nativeAdapter = readFileSync(join(root, "src-tauri/src/commands/preparing.rs"), "utf8");
    assert.match(nativeBridge, /put\("compileMeasurement"/);
    assert.match(nativeAdapter, /stage_label\(status.stage\)/);
    assert.doesNotMatch(nativeAdapter, /percent < 4/);

    assert.doesNotMatch(app, /setReady\("ready"\)/);
    assert.match(app, /ready !== "ready" \|\| prep.busy \|\| prep.unknown/);
  });
});

describe("Android inventory IPC freshness", () => {
  const versions = code => [
    { code: "BEEF", id: "fire", ready: true, current: code === "BEEF" },
    { code: "BEBF", id: "ice", ready: true, current: code === "BEBF" },
  ];
  test("a failed inventory IPC and older delayed response leave the last confirmed edition intact", async () => {
    harness.resetInvoke(async () => versions("BEEF"));
    await source.loadGames();
    assert.equal(source.currentGame()?.id, "BEEF");
    const pending = [];
    harness.resetInvoke(() => new Promise((resolve, reject) => pending.push({ resolve, reject })));
    const old = source.loadGames(), latest = source.loadGames();
    pending[1].resolve(versions("BEBF")); await latest;
    pending[0].resolve(versions("BEEF")); await old;
    assert.equal(source.currentGame()?.id, "BEBF");
    harness.resetInvoke(async () => { throw Error("game.inventoryUnavailable"); });
    await assert.rejects(source.loadGames(), /inventoryUnavailable/);
    assert.equal(source.currentGame()?.id, "BEBF");
    // Restore a verified fixture for unrelated source tests.
    harness.resetInvoke(async () => versions("BEEF")); await source.loadGames(); harness.resetInvoke();
  });
});

describe("Android preparation origin and explicit replacement", () => {
  test("unknown or different origin never changes compatible readiness", async () => {
    harness.resetInvoke(async (cmd) => cmd === "versions" ? [
      { code: "AXGP", id: "ogre", game: "ie3", platform: "3ds", built: true, playable: true, ready: true, current: true, preparationOrigin: "different" },
      { code: "BEEF", id: "fire", built: true, playable: true, ready: true, current: false, preparationOrigin: "unknown" },
      { code: "BEBF", id: "ice", built: true, ready: true, current: false, preparationOrigin: "invalid" },
      { code: "YEEP", id: "ie1Eu", built: false, ready: false, current: false },
    ] : null);
    try {
      const games = await source.loadGames();
      assert.equal(games[0].ready, true);
      assert.equal(games[0].preparationOrigin, "different");
      assert.equal(games[1].ready, true);
      assert.equal(games[1].preparationOrigin, "unknown");
      assert.equal(games[2].preparationOrigin, "unknown");
      assert.equal(games[3].preparationOrigin, undefined);
      assert.equal(originPolicy.canReprepare(games[0], true), true);
      assert.equal(originPolicy.canReprepare(games[0], false), false);
      assert.equal(originPolicy.canReprepare(games[3], true), false);
      assert.equal(originPolicy.canReprepare({ ...games[0], playable: false }, true), false);
    } finally { harness.resetInvoke(); }
  });
  test("selected edition must still match after the picker, and IPC carries the exact confirmation", async () => {
    assert.equal(originPolicy.reprepareSelectionMatches("AXGP", "AXGP", false), true);
    assert.equal(originPolicy.reprepareSelectionMatches("AXGP", "AXGZ", false), false);
    assert.equal(originPolicy.reprepareSelectionMatches("BEEF", "BEBF", false), false);
    assert.equal(originPolicy.reprepareSelectionMatches("BEEF", "BEEF", true), false);
    assert.equal(originPolicy.reprepareSelectionMatches("BEEF", undefined, false), false);
    harness.resetInvoke(async (cmd) => cmd === "prepare_game" ? 7 : null);
    try {
      assert.equal(await source.prepareGame("content://fixture/cart", false, "AXGP"), 7);
      const call = harness.invokeCalls.find((entry) => entry.cmd === "prepare_game");
      assert.ok(call);
      assert.deepEqual(call.args, { cartridge: "content://fixture/cart", any: false, reprepareCode: "AXGP" });
    } finally { harness.resetInvoke(); }
  });
  test("UI uses explicit safe confirmation and six languages describe archival", () => {
    const app = sources("App.tsx"), card = sources("components/MobileLibrary.tsx");
    assert.match(app, /<Confirm safe title=\{t\("prep.reprepareTitle"\)\}/);
    assert.match(app, /reprepareSelectionMatches\(target.id, picker.shown\(\)/);
    assert.match(app, /start\(path, \{ any: false, reprepareCode: target.id \}\)/);
    assert.match(card, /onReprepare/);
    for (const language of ["en", "fr", "it", "es", "de", "ja"]) {
      const locale = JSON.parse(readFileSync(join(srcDir, "i18n/locales", language + ".json"), "utf8"));
      assert.ok(locale.prep.reprepareWarning.includes("{{game}}") && locale.prep.reprepareWarning.includes("{{code}}"));
      assert.ok(locale.errors.prepare.reprepareConfirmAgain);
    }
  });
});

describe("read-only runtime root audit", () => {
  test("desktop verifier exits before kit or migration and does not expose names or writes", () => {
    const cli = readFileSync(join(root, "src-tauri/src/cli.rs"), "utf8");
    const audit = readFileSync(join(root, "src-tauri/src/runtime_audit.rs"), "utf8").split("#[cfg(test)]")[0];
    const launcher = readFileSync(join(root, "src-tauri/src/commands/launcher.rs"), "utf8");
    const handler = cli.slice(cli.indexOf("pub fn main()"), cli.indexOf("// ---------- --send-to-phone"));
    assert.ok(handler.indexOf("if args.audit_layout") < handler.indexOf("let sdk = Sdk::open"));
    assert.match(handler, /audit_runtime\(&Paths::system\(\)\)[\s\S]*?return Some\(EXIT_OK\)/);
    assert.match(audit, /MAX_ENTRIES[\s\S]*?MAX_BYTES[\s\S]*?MAX_TIME/);
    assert.match(audit, /O_NOFOLLOW/);
    assert.doesNotMatch(audit, /remove_(file|dir)|create_dir|\.write\(true\)/);
    assert.match(audit, /if !known\(&name, names\)[\s\S]*?continue;/);
    assert.match(launcher, /audit_runtime_layout[\s\S]*?try_lock\(\)[\s\S]*?audit_runtime\(&dirs\(\)\)/);
  });
  test("desktop settings report a real explicit audit, not fabricated preview data", () => {
    const view = sources("pages/settings/RuntimeLayoutAudit.tsx");
    const settings = sources("pages/settings/Saves.tsx");
    const source = sources("data/source.ts");
    assert.match(settings, /!android && <RuntimeLayoutAudit/);
    assert.match(view, /onClick=\{check\}/);
    assert.match(view, /auditRuntimeLayout\(\)\.then/);
    assert.match(view, /row.partial[\s\S]*?settings.layoutAudit.keep/);
    assert.match(source, /function auditRuntimeLayout[\s\S]*?if \(!inTauri\) return null;[\s\S]*?invoke<RuntimeAudit \| null>\("audit_runtime_layout"\)/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.settings.layoutAudit.keep, "string");
      assert.equal(typeof cat.settings.layoutAudit.comparison, "string");
      assert.equal(typeof cat.settings.layoutAudit.roles.combined, "string");
    }
  });
});

describe("edition-bound backup settings and quota", () => {
  const conf = { enabled: true, maxMb: 100 };
  const usage = { bytes: 190_000_000, copies: 5, maxMb: 100, protectedCopies: 1 };
  test("asynchronous backup writes carry the originally selected edition and acknowledge actual usage", async () => {
    let finish;
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "backup_settings") return [conf, usage];
      assert.equal(cmd, "set_backup_settings");
      assert.equal(args.expectedCode, "BEEF");
      return new Promise(resolve => { finish = resolve; });
    });
    try {
      assert.deepEqual(await source.backupSettings("BEEF"), [conf, usage]);
      const pending = source.setBackupSettings(conf, "BEEF");
      await new Promise(resolve => setImmediate(resolve));
      // Another edition's settings read may finish before the original write.
      await source.backupSettings("BEBF");
      finish({ conf, usage, rotationDeferred: true });
      assert.deepEqual(await pending, { conf, usage, rotationDeferred: true });
      assert.deepEqual(harness.invokeCalls, [
        { cmd: "backup_settings", args: { expectedCode: "BEEF" } },
        { cmd: "set_backup_settings", args: { conf, expectedCode: "BEEF" } },
        { cmd: "backup_settings", args: { expectedCode: "BEBF" } },
      ]);
      harness.resetInvoke(async () => { throw Error("game.editionChanged"); });
      await assert.rejects(() => source.setBackupSettings(conf, "BEEF"), /editionChanged/);
      await assert.rejects(() => source.backupSettings("BEEF"), /editionChanged/);
    } finally { harness.resetInvoke(); }
  });
  test("settings UI remounts per edition, waits for current ACK, and prevents duplicate writes", () => {
    const parent = sources("pages/Settings.tsx"), view = sources("pages/settings/Saves.tsx");
    assert.match(parent, /SavesSection key=\{.*game\?\.id.*game\?\.ready.*gameCode=\{game\?\.id \?\? null\}/);
    assert.match(view, /available = !android \|\| \(!!gameCode && gameReady\)/);
    assert.match(view, /if \(available\) void read\(mine\)/);
    assert.match(view, /revision.current === mine/);
    assert.match(view, /mounted.current = false; revision.current\+\+/);
    assert.match(view, /if \(!gate.enter\(\)\) return;[\s\S]*?const ack = await setBackupSettings\(c, gameCode\);\s*if \(current\(mine\)\) \{ setConf\(ack.conf\)/);
    assert.doesNotMatch(view, /setConf\(c\); setBackupSettings/);
    assert.match(view, /disabled=\{writing \|\| importing\}/);
    assert.match(view, /rotationDeferred && [^\n]*settings.backups.deferred/);
    assert.match(view, /await read\(mine\).catch/);
  });
  test("native quota snapshot never falls back to another edition and requires idle Android lease before rotation", () => {
    const commands = readFileSync(join(root, "src-tauri/src/commands/save_files.rs"), "utf8");
    const mobile = readFileSync(join(root, "src-tauri/src/mobile.rs"), "utf8");
    const setting = commands.slice(commands.indexOf("fn set_backup_settings("), commands.indexOf("mod backup_policy_tests"));
    assert.match(setting, /edition_paths\(expected_code.as_deref\(\)\)\?[\s\S]*?reserve_edition_policy\(code\)\?[\s\S]*?d.data != snapshot.data[\s\S]*?apply_backup_settings\(&d, conf, idle\)/);
    assert.doesNotMatch(setting, /dirs\(\)|root\(\)/);
    assert.match(commands, /let can_rotate = needs_rotation && may_rotate && cloud::check_pending_bundle[\s\S]*?if needs_rotation && can_rotate \{\s*backups::recycle/);
    assert.match(mobile, /fn reserve_edition_policy[\s\S]*?OPS.start_prepare\(\)[\s\S]*?mobile_lease::game_running\(&lease\)[\s\S]*?data_edition_locked\(expected\)\?[\s\S]*?!running/);
    assert.match(mobile, /fn reserve_edition_data[\s\S]*?if !idle \{ return Err/);
  });
});

describe("edition-bound save picker operations", () => {
  const versions = (code) => [
    { code: "BEEF", id: "fire", current: code === "BEEF", ready: true },
    { code: "BEBF", id: "ice", current: code === "BEBF", ready: true },
  ];
  let selected = "BEEF";
  beforeEach(async () => {
    selected = "BEEF";
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "versions") return versions(selected);
      if (args?.expectedCode !== selected) throw Error("game.editionChanged");
      return "synthetic.sav";
    });
    await source.loadGames();
  });
  test("switching while the import picker is open cannot import into the other edition", async () => {
    let finish;
    harness.dialogPath = new Promise(resolve => { finish = resolve; });
    const pending = source.importSave();
    selected = "BEBF";
    await source.loadGames();
    finish("content://synthetic/save");
    await assert.rejects(pending, /game.editionChanged/);
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "import_save", args: { path: "content://synthetic/save", force: false, expectedCode: "BEEF" } });
    // The warning retry likewise carries the original edition, even if force was chosen.
    await assert.rejects(() => source.importSaveFrom("content://synthetic/save", true, "BEEF"), /game.editionChanged/);
    harness.dialogPath = null;
  });
  test("switching while the export picker is open cannot export a same-name save from the other edition", async () => {
    let finish;
    harness.dialogSavePath = new Promise(resolve => { finish = resolve; });
    const pending = source.exportSave("synthetic.sav", "BEEF", "BEEF");
    selected = "BEBF";
    await source.loadGames();
    finish("content://synthetic/export");
    await assert.rejects(pending, /game.editionChanged/);
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "export_save", args: { id: "synthetic.sav", path: "content://synthetic/export", expectedCode: "BEEF" } });
    harness.dialogSavePath = null;
  });
  test("Android document operations cannot bypass the granted SAF URI with a raw filesystem path", () => {
    const mobile = readFileSync(join(root, "src-tauri/src/mobile.rs"), "utf8");
    const bridge = readFileSync(join(root, "src-tauri/mobile/android/MobileHostPlugin.kt"), "utf8");
    const guard = readFileSync(join(root, "src-tauri/src/saf_document.rs"), "utf8");
    const body = (source, name) => source.slice(source.indexOf("fn " + name + "(")).split("#[tauri::command]")[0];
    const read = mobile.slice(mobile.indexOf("pub async fn read_document("), mobile.indexOf("pub async fn export_document("));
    const stage = mobile.slice(mobile.indexOf("pub async fn export_document("), mobile.indexOf("pub async fn write_document("));
    const write = mobile.slice(mobile.indexOf("pub async fn write_document("), mobile.indexOf("pub async fn install_update("));
    assert.match(read, /document_uri\(uri\)\?[\s\S]*?run_mobile_plugin_async\("readDocument"[\s\S]*?staged_file/);
    assert.doesNotMatch(read, /uri.into\(\)|temporary: false/);
    assert.match(stage, /document_uri\(uri\)\?[\s\S]*?run_mobile_plugin_async::<\(\)>\("checkDocument"[\s\S]*?document_root\(app\)\?[\s\S]*?create_dir/);
    assert.match(write, /document_uri\(uri\)\?[\s\S]*?staged_file[\s\S]*?run_mobile_plugin_async::<\(\)>\("writeDocument"/);
    assert.match(guard, /strip_prefix\("content:\/\/"\)\?/);
    for (const [file, names] of [
      ["save_files.rs", ["export_save", "export_shared_team"]],
      ["mod_files.rs", ["export_mod"]],
      ["reporting.rs", ["export_log", "save_report"]],
    ]) {
      const rust = readFileSync(join(root, "src-tauri/src/commands", file), "utf8");
      for (const name of names) {
        const cmd = body(rust, name);
        assert.doesNotMatch(cmd, /if path.starts_with\("content:\/\/"\)/, name);
        assert.match(cmd, /#\[cfg\(target_os = "android"\)\]\s*\{[\s\S]*?export_document\(&app, &path, [^)]*\)\.await\?[\s\S]*?return crate::mobile::write_document[\s\S]*?#\[cfg\(not\(target_os = "android"\)\)\]\s*\{[\s\S]*?Path::new\(&path\)/, name);
      }
    }
    assert.match(bridge, /fun grantedDocument[\s\S]*?activity.checkUriPermission\(uri[\s\S]*?PackageManager.PERMISSION_GRANTED/);
    assert.match(bridge, /fun readDocument[\s\S]*?grantedDocument\(args.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION\)[\s\S]*?openInputStream\(uri\)/);
    assert.match(bridge, /fun writeDocument[\s\S]*?grantedDocument\(args.uri, Intent.FLAG_GRANT_WRITE_URI_PERMISSION\)[\s\S]*?openOutputStream\(uri, "wt"\)/);
    assert.match(bridge, /fun checkDocument[\s\S]*?grantedDocument\(args.uri, flag\)/);
  });

  test("native import validates after staging; ordinary writes use the selected path", () => {
    const rust = readFileSync(join(root, "src-tauri/src/commands/save_files.rs"), "utf8");
    const importCmd = rust.slice(rust.indexOf("fn import_save("), rust.indexOf("fn duplicate_save("));
    assert.match(importCmd, /edition_paths\(expected_code.as_deref\(\)\)\?[\s\S]*?read_document[\s\S]*?reserve_edition_paths\(expected\)\?[\s\S]*?import_checked/);
    assert.match(rust, /fn export_save\([\s\S]*?edition_paths\(expected_code.as_deref\(\)\)\?[\s\S]*?export_save_to\(&d, v/);
    for (const command of ["duplicate_save", "rename_save", "delete_save", "restore_save", "repair_save", "delete_state"]) {
      const body = rust.slice(rust.indexOf("fn " + command + "(")).split("#[tauri::command]")[0];
      assert.match(body, /reserve_edition_paths\(expected_code.as_deref\(\)\)\?/);
      assert.doesNotMatch(body, /root\(\)|game::version\(\)/);
    }
  });
});

describe("edition-bound gallery snapshots", () => {
  test("late reads cannot replace another edition or a newer read after returning", async () => {
    const { galleryReadGate } = await import("../src/lib/galleryScope.ts");
    const gate = galleryReadGate("BEEF");
    const earlier = gate.begin("BEEF");
    gate.select("BEBF");
    const newer = gate.begin("BEBF");
    assert.equal(gate.current(earlier), false);
    assert.equal(gate.begin("BEEF"), null); // a stale mutation's refresh cannot cancel B's read
    assert.equal(gate.current(newer), true);
    gate.select("BEEF");
    assert.equal(gate.current(earlier), false);
    const fresh = gate.begin("BEEF");
    const latest = gate.begin("BEEF");
    assert.equal(gate.current(fresh), false);
    assert.equal(gate.current(latest), true);
  });
  test("save-aside, restore, share and lists carry the exact Android edition and displayed timestamp", async () => {
    const lib = source;
    harness.resetInvoke((cmd, args) => {
      if (cmd === "list_shots" || cmd === "list_deleted_shots") {
        assert.equal(args.expectedCode, "BEEF");
        return [{ id: "synthetic.png", path: "/tmp/fixture.png", modified: 1234 }];
      }
      if (cmd === "restore_shot") return args.id;
      return null;
    });
    const [shot] = await lib.loadShots("BEEF");
    assert.equal(shot.modified, 1234);
    await lib.loadDeletedShots("BEEF");
    await lib.copyShot(shot.id, "BEEF", shot.modified);
    await lib.deleteShot(shot.id, "BEEF", shot.modified);
    await lib.restoreShot(shot.id, "BEEF", shot.modified);
    for (const cmd of ["copy_shot", "delete_shot", "restore_shot"]) {
      assert.deepEqual(harness.invokeCalls.find(call => call.cmd === cmd)?.args,
        { id: "synthetic.png", expectedCode: "BEEF", expectedModified: 1234 });
    }
  });
  test("Android set-aside and restore use one atomic no-replace rename, never a hard-link fallback", () => {
    const file = readFileSync(join(root, "src-tauri/src/mobile_gallery.rs"), "utf8");
    const production = file.split("#[cfg(test)]")[0];
    assert.match(production, /libc::syscall\(libc::SYS_renameat2[\s\S]*?libc::RENAME_NOREPLACE/);
    assert.match(production, /libc::O_DIRECTORY \| libc::O_NOFOLLOW/);
    assert.match(production, /libc::openat\(dir.as_raw_fd\(\), name.as_ptr\(\)[\s\S]*?single_link\(&m\)/);
    assert.match(production, /picture\(source_dir, source_name, expected_modified\)\?[\s\S]*?verify_dir\(source_dir, &source_fd\)\?[\s\S]*?verify_source[\s\S]*?match rename\(/);
    assert.match(production, /Err\(e\) if e.kind\(\) == io::ErrorKind::AlreadyExists => continue,\s*Err\(e\) => return Err\(e\)/);
    assert.doesNotMatch(production, /fs::hard_link\(|fs::remove_file\(|fs::rename\(/);
    const commands = readFileSync(join(root, "src-tauri/src/commands/screenshots.rs"), "utf8");
    assert.match(commands, /io::ErrorKind::Unsupported[\s\S]*?shots.atomicUnavailable/);
  });
  test("Android checks private edition, timestamp, and exact file grants; PC keeps the shared folder", () => {
    const native = readFileSync(join(root, "src-tauri/src/commands/screenshots.rs"), "utf8");
    const mobile = readFileSync(join(root, "src-tauri/src/mobile.rs"), "utf8");
    const bridge = readFileSync(join(root, "src-tauri/mobile/android/MobileHostPlugin.kt"), "utf8");
    const app = sources("App.tsx"), gallery = sources("pages/Gallery.tsx");
    assert.match(native, /fn gallery_edition[\s\S]*?expected.ok_or_else/);
    assert.match(native, /fn delete_shot[\s\S]*?reserve_edition_paths\(Some\(expected\)\)\?[\s\S]*?gallery_picture[\s\S]*?mobile_gallery::set_aside/);
    assert.match(native, /fn restore_shot[\s\S]*?reserve_edition_paths\(Some\(expected\)\)\?[\s\S]*?gallery_picture[\s\S]*?mobile_gallery::put_back/);
    assert.match(native, /fn copy_shot[\s\S]*?edition_paths\(Some\(expected\)\)\?[\s\S]*?gallery_picture[\s\S]*?share_shot\(&app, &path, v.stem, stamp\)/);
    assert.match(native, /asset_protocol_scope\(\).allow_file\(&path\)/);
    assert.doesNotMatch(mobile, /allow_directory\(data.join\("screenshots/);
    assert.match(native, /shots::delete\(&dirs\(\).shots, &id\)/);
    assert.match(native, /shots::restore\(&dirs\(\).shots, &id\)/);
    assert.match(bridge, /source.parentFile == screenshots && source.isFile && source.lastModified\(\) == args.modified/);
    assert.match(app, /<Gallery key=\{galleryScope\} gameCode=\{game.id\}/);
    assert.match(app, /galleryReads.begin\(scope\)/);
    assert.match(gallery, /const target = asking;[\s\S]*?deleteShot\(target.id, gameCode, stamp\(target\)\)/);
    assert.match(gallery, /copyShot\(target.id, gameCode, stamp\(target\)\)/);
    assert.match(gallery, /restoreShot\(s.id, gameCode, stamp\(s\)\)/);
  });
});

describe("reviewed legacy installation import", () => {
  const report = { saves: 1, mods: 0, shots: 0, settings: false, settingsCount: 0, backups: 0, states: 0,
    duplicates: 2, conflicts: 3, skipped: 0, failed: 0, bytes: 65536 };
  beforeEach(() => {
    harness.dialogPath = null;
    harness.dialogConfirm = async () => false;
    harness.resetInvoke();
  });
  test("cancelling the folder picker makes no backend call", async () => {
    assert.equal(await source.importInstall(), null);
    assert.deepEqual(harness.invokeCalls, []);
  });
  test("declining the inventory never invokes the copy", async () => {
    harness.dialogPath = "/synthetic/old";
    harness.resetInvoke(async () => ({ report, token: "review-a" }));
    assert.equal(await source.importInstall(), null);
    assert.deepEqual(harness.invokeCalls, [{ cmd: "inventory_install", args: { path: "/synthetic/old" } }]);
  });
  test("confirming copies only the reviewed token and prevents re-entry", async () => {
    harness.dialogPath = "/synthetic/old";
    harness.resetInvoke(async (cmd) => cmd === "inventory_install" ? { report, token: "review-b" } : report);
    harness.dialogConfirm = async () => {
      assert.equal(await source.importInstall(), null);
      return true;
    };
    assert.deepEqual(await source.importInstall(), report);
    assert.deepEqual(harness.invokeCalls, [
      { cmd: "inventory_install", args: { path: "/synthetic/old" } },
      { cmd: "import_install", args: { path: "/synthetic/old", token: "review-b" } },
    ]);
  });
  test("a failed inventory clears the busy guard", async () => {
    harness.dialogPath = "/synthetic/old";
    harness.resetInvoke(async () => { throw Error("changed"); });
    await assert.rejects(() => source.importInstall(), /changed/);
    harness.resetInvoke(async () => ({ report, token: "review-c" }));
    assert.equal(await source.importInstall(), null);
    assert.equal(harness.invokeCalls.length, 1);
    harness.dialogPath = null;
  });
});

describe("src/lib/updates.ts", () => {
  beforeEach(() => {
    updates.clearUpdateStatusCache();
    harness.resetInvoke();
  });

  test("the save import dialog offers the emulators' saves, in capitals too (owner's IE1 .dsv, 1.7.c)", () => {
    for (const platform of [undefined, "ds"]) assert.deepEqual(source.saveImportExtensions(platform), ["sav", "dsv", "srm", "duc", "SAV", "DSV", "SRM", "DUC"]);
    assert.deepEqual(source.saveImportExtensions("3ds"), ["dat", "sav", "DAT", "SAV"]);
  });

  test("newer compares semantic versions and strips leading v", () => {
    assert.equal(source.newer({ current: "0.1.9", latest: "0.1.10" }), true);
    assert.equal(source.newer({ current: "0.1.10", latest: "0.1.9" }), false);
    assert.equal(source.newer({ current: "0.1.32", latest: "v0.1.32" }), false);
    assert.equal(source.newer({ current: null, latest: "0.1.0" }), true);
    assert.equal(source.newer({ current: "0.1.32", latest: null }), false);
  });

  test("canSelfUpdate and availableUpdate block updates for managed and portable installs (LCH-F-07)", () => {
    const withUpdates = {
      launcher: { current: "0.1.31", latest: "0.1.32" },
      kit: { current: "0.1.60", latest: "0.1.61" },
    };
    assert.equal(updates.canSelfUpdate(withUpdates), true);
    assert.equal(updates.availableUpdate(withUpdates), "0.1.32");
    assert.equal(
      updates.availableUpdate({ launcher: { current: "0.1.32", latest: "0.1.32" }, kit: { current: "0.1.60", latest: "0.1.61" } }),
      "0.1.61",
    );

    // Managed by RecompLauncher or unnamed catalog (empty string) must never advertise self-updates.
    assert.equal(updates.canSelfUpdate({ ...withUpdates, managed: "RecompLauncher" }), false);
    assert.equal(updates.availableUpdate({ ...withUpdates, managed: "RecompLauncher" }), null);
    assert.equal(updates.canSelfUpdate({ ...withUpdates, managed: "" }), false);
    assert.equal(updates.availableUpdate({ ...withUpdates, managed: "" }), null);

    // Portable copies never self-update either.
    assert.equal(updates.canSelfUpdate({ ...withUpdates, portable: true }), false);
    assert.equal(updates.availableUpdate({ ...withUpdates, portable: true }), null);
    assert.equal(updates.canSelfUpdate(null), false);
    assert.equal(updates.availableUpdate(null), null);
  });

  test("an installed Inazuma Eleven 3 kit is updated, a missing one only makes the game available", () => {
    const base = { launcher: { current: "0.1.34", latest: "0.1.34" }, kit: { current: "0.1.64", latest: "0.1.64" } };
    const old = { ...base, kit3ds: { current: "0.1.0", latest: "0.1.1" } };
    assert.equal(updates.kit3dsUpdate(old), true);
    assert.equal(updates.availableUpdate(old), "0.1.1");
    assert.equal(updates.availableUpdate({ ...old, portable: true }), null);
    assert.equal(updates.kit3dsPublished(old), false);
    // Not installed: never an update, the game's page offers the download.
    const missing = { ...base, kit3ds: { current: null, latest: "0.1.0" } };
    assert.equal(updates.availableUpdate(missing), null);
    assert.equal(updates.kit3dsPublished(missing), true);
    assert.equal(updates.kit3dsPublished(base), false);
    assert.equal(updates.availableUpdate(base), null);
  });

  test("getUpdateStatus caches online status, deduplicates inflight calls, and respects checkUpdates=false", async () => {
    let resolveOnline;
    harness.resetInvoke((cmd, args) => {
      assert.equal(cmd, "update_status");
      if (args?.localOnly) {
        return Promise.resolve({ launcher: { current: "0.1.32" }, kit: { current: "0.1.63" } });
      }
      return new Promise((resolve) => { resolveOnline = resolve; });
    });

    // When checkUpdates is false, must use localOnly and NOT populate the online session cache.
    const local = await updates.getUpdateStatusForSettings({ checkUpdates: false });
    assert.equal(local.launcher.current, "0.1.32");
    assert.equal(updates.peekUpdateStatus(), null);
    assert.deepEqual(harness.invokeCalls, [{ cmd: "update_status", args: { localOnly: true } }]);

    // Second local-only call hits localCache with zero extra IPC.
    await updates.getUpdateStatusForSettings({ checkUpdates: false });
    assert.equal(harness.invokeCalls.length, 1);

    // Concurrent online checks share a single inflight request.
    const p1 = updates.getUpdateStatus();
    const p2 = updates.getUpdateStatus();
    assert.equal(harness.invokeCalls.length, 2);
    assert.deepEqual(harness.invokeCalls[1], { cmd: "update_status", args: { localOnly: false } });
    resolveOnline({ launcher: { current: "0.1.32", latest: "0.1.33" }, kit: { current: "0.1.63", latest: "0.1.63" } });
    const [r1, r2] = await Promise.all([p1, p2]);
    assert.equal(r1, r2);
    assert.equal(updates.peekUpdateStatus()?.launcher.latest, "0.1.33");

    // Subsequent non-forced call uses session cache (no extra GitHub request).
    const cached = await updates.getUpdateStatus();
    assert.equal(cached, r1);
    assert.equal(harness.invokeCalls.length, 2);

    // force: true bypasses the session cache.
    harness.resetInvoke(async () => ({ launcher: { current: "0.1.32", latest: "0.1.34" }, kit: { current: "0.1.63", latest: "0.1.63" } }));
    const fresh = await updates.getUpdateStatus({ force: true });
    assert.equal(fresh.launcher.latest, "0.1.34");
    assert.equal(harness.invokeCalls.length, 1);
  });

  test("an unknown Android update inventory is not cached or offered as portable; retry reads it again", async () => {
    const ready = { launcher: { current: "0.1.1", latest: "0.1.2" }, kit: { current: "x" } };
    harness.resetInvoke(async () => ready);
    await updates.getUpdateStatus();
    assert.equal(updates.availableUpdate(updates.peekUpdateStatus()), "0.1.2");
    const unknown = { launcher: { current: "0.1.1" }, kit: {}, inventoryUnknown: true, portable: false, error: "inventory" };
    harness.resetInvoke(async () => unknown);
    assert.equal(await updates.getUpdateStatus({ force: true }), unknown);
    assert.equal(updates.peekUpdateStatus(), null);
    assert.equal(updates.availableUpdate(unknown), null);
    harness.resetInvoke(async () => ready);
    assert.equal(await updates.getUpdateStatus(), ready);
    assert.equal(harness.invokeCalls.length, 1);
  });

  test("notesIn and notesOf extract localized sections and strip markdown links and mentions", () => {
    const md = [
      "<!-- lang:en -->",
      "## Added",
      "- **Fast boot**: starts [faster](https://example.com) by @dev in https://github.com/x/y/pull/1",
      "**Full Changelog**: https://github.com/x/y/compare/a...b",
      "<!-- lang:fr -->",
      "## Ajouts",
      "- **Démarrage rapide** : démarre plus vite",
    ].join("\n");

    const en = updates.notesOf(md, "en");
    assert.equal(en.length, 1);
    assert.equal(en[0].title, "Added");
    assert.deepEqual(en[0].items, [{ title: "Fast boot", text: "starts faster" }]);

    const fr = updates.notesOf(md, "fr-FR");
    assert.equal(fr.length, 1);
    assert.equal(fr[0].title, "Ajouts");
    assert.deepEqual(fr[0].items, [{ title: "Démarrage rapide", text: "démarre plus vite" }]);

    // Unknown language falls back to English.
    const fallback = updates.notesOf(md, "es");
    assert.equal(fallback[0].title, "Added");
  });

  test("notesIn and notesOf handle empty blocks, underscore/regional locales, preambles, and non-English game releases (I18N-28)", () => {
    // Empty or comment-only requested language block must fall back to English (not render empty).
    const emptyJa = [
      "\uFEFF<!-- LANG:EN-US -->",
      "### Fixed",
      "- **Audio**: smoother pacing",
      "<!-- lang:ja -->",
      "<!-- pending translation -->",
      "   ",
    ].join("\n");
    const jaFallback = updates.notesOf(emptyJa, "ja_JP");
    assert.equal(jaFallback.length, 1);
    assert.equal(jaFallback[0].title, "Fixed");
    assert.deepEqual(jaFallback[0].items, [{ title: "Audio", text: "smoother pacing" }]);

    // Underscore locale (fr_FR) and duplicate markers concatenate cleanly instead of overwriting.
    const dupFr = [
      "<!-- lang:fr -->",
      "- **Premier** : un",
      "<!-- lang:fr -->",
      "- **Second** : deux",
    ].join("\n");
    const fr = updates.notesOf(dupFr, "fr_FR");
    assert.deepEqual(fr[0].items, [
      { title: "Premier", text: "un" },
      { title: "Second", text: "deux" },
    ]);

    // Multilingual release lacking an English block must pick the first non-empty block (never dump every language).
    const noEn = [
      "<!-- lang:fr -->",
      "- **Correction** : affichage 3D",
      "<!-- lang:it -->",
      "- **Correzione**: grafica 3D",
    ].join("\n");
    const jaFromNoEn = updates.notesOf(noEn, "ja");
    assert.equal(jaFromNoEn.length, 1);
    assert.deepEqual(jaFromNoEn[0].items, [{ title: "Correction", text: "affichage 3D" }]);

    // Untagged English preamble before language markers is used as fallback when requested language is absent.
    const withPreamble = [
      "### Highlights",
      "- **Kit update**: faster startup",
      "<!-- lang:fr -->",
      "### Points forts",
      "- **Mise à jour** : démarrage plus rapide",
    ].join("\n");
    assert.equal(updates.notesOf(withPreamble, "it")[0].title, "Highlights");
    assert.equal(updates.notesOf(withPreamble, "fr")[0].title, "Points forts");

    // Plain untagged GitHub release body stays intact, and Japanese fullwidth colons inside bold titles strip cleanly.
    const jaPlain = "- **コントローラー：**ポーズメニュー対応";
    assert.deepEqual(updates.notesOf(jaPlain, "ja")[0].items, [{ title: "コントローラー", text: "ポーズメニュー対応" }]);
  });
});

// ---------- 7. Hygiene script self-tests (LCH-I-02, LCH-I-07) ----------

describe("hygiene scripts", () => {
  test("check-log-hygiene flags Troubleshoot trigger words in normal logs while allowing real error paths and tests", () => {
    const badRust = `
      fn tick() {
        eprintln!("[audio] buffer underrun (0 ms missing)");
        prepare::log(paths, "cache not found, rebuilding");
      }
    `;
    const badHits = logHygiene.scanRustSource(badRust, "sample.rs");
    assert.equal(badHits.length, 2);
    assert.equal(badHits[0].word.toLowerCase(), "missing");
    assert.equal(badHits[1].word.toLowerCase(), "not found");

    const okRust = `
      fn build() -> Result<(), String> {
        if check().is_err() {
          prepare::log(paths, "[compile] compiler check failed");
          return Err("nope".into());
        }
        eprintln!("[audio] buffer ok (0 ms of silence)");
        Ok(())
      }
      #[cfg(test)]
      mod tests {
        fn t() { eprintln!("test missing error failed not found"); }
      }
    `;
    assert.deepEqual(logHygiene.scanRustSource(okRust, "ok.rs"), []);

    assert.equal(logHygiene.scanTsSource('console.info("asset missing");', "a.ts").length, 1);
    assert.equal(logHygiene.scanTsSource('console.error("Update check failed", e);', "a.ts").length, 0);
  });

  test("check-i18n extracts static t() keys from literals, i18n.t(), ternaries, and template interpolations", () => {
    const sample = `
      // t("comment.ignored")
      const a = t("app.close");
      const b = i18n.t('news.title');
      const c = t(ok ? "news.later" : "app.close");
      const d = \`prefix \${t("saves.copy")} suffix\`;
      const dyn = t(\`regions.\${code}\`, { defaultValue: code });
      const skipped = t("fallback.key", { defaultValue: "ok" });
    `;
    const keys = i18nCheck.extractStaticTKeys(sample).map((x) => x.key);
    assert.deepEqual(keys, ["app.close", "news.title", "news.later", "app.close", "saves.copy"]);
  });

  test("check-i18n parses multiline error.rs MESSAGES tuples and extracts Rust fail() codes", () => {
    const sampleRs = `
      // fail("commented.out")
      pub const MESSAGES: &[(&str, &str)] = &[
        ("fs.readFailed", "Could not read {path}: {detail}"),
        (
          "settings.badValue",
          "The setting {id} does not accept \\"{value}\\"",
        ),
      ];
      fn demo() {
        let _ = fail("fs.readFailed");
        let _ = fail("settings.badValue");
      }
    `;
    assert.deepEqual(i18nCheck.parseErrorMessages(sampleRs), [
      ["fs.readFailed", "Could not read {path}: {detail}"],
      ["settings.badValue", 'The setting {id} does not accept "{value}"'],
    ]);
    assert.deepEqual(
      i18nCheck.extractRustFailCodes(sampleRs).map((x) => x.code),
      ["fs.readFailed", "settings.badValue"],
    );
  });

  test("check-i18n findOrphanKeys flags truly unused keys while respecting dynamic namespaces, templates, and Rust lifetimes (I18N-33)", () => {
    const enKeys = [
      "app.close",
      "saves.count_one",
      "saves.count_other",
      "settings.mode.name",
      "settings.stylus.stick.name",
      "errors.fs.readFailed",
      "achievements.list.first_save.name",
      "keys.escape",
      "cloud.errors.conflict",
      "unused.deadKey",
    ];
    const tsSources = [
      `
        const x = t("app.close");
        const c = t("saves.count", { count: 2 });
        const s = t(\`settings.\${k}.name\`);
        // t("unused.deadKey")
      `,
    ];
    const rustSources = [
      `
        fn helper<'a>(s: &'a str) -> Result<(), &'static str> {
          let _ = api_err("cloud.errors.conflict", s);
          Ok(())
        }
      `,
    ];
    assert.deepEqual(
      i18nCheck.findOrphanKeys({ enKeys, tsSources, rustSources }),
      ["unused.deadKey"],
    );
  });

  test("check-version-notes verifies bullet and subsection parity across languages (I18N-32)", () => {
    const dir = mkdtempSync(join(tmpdir(), "ie-notes-test-"));
    try {
      const enOk = [
        "## 1.0.0",
        "### Added",
        "- **One**: a",
        "* **Two**: b",
        "### Fixed",
        "- **Three**: c",
      ].join("\n");
      const frOk = [
        "## 1.0.0",
        "### Ajouté",
        "- **Un** : a",
        "- **Deux** : b",
        "### Corrigé",
        "- **Trois** : c",
      ].join("\n");
      writeFileSync(join(dir, "en.md"), enOk);
      writeFileSync(join(dir, "fr.md"), frOk);
      assert.deepEqual(notesCheck.checkVersionNotes(dir, "1.0.0").problems, []);

      // Mismatched bullet count in translation must be flagged.
      writeFileSync(join(dir, "it.md"), "## 1.0.0\n### Aggiunte\n- **Uno**: a\n### Correzioni\n- **Due**: b\n");
      const mismatch = notesCheck.checkVersionNotes(dir, "1.0.0").problems;
      assert.ok(mismatch.some((p) => p.includes("it.md") && p.includes("2 bullet(s), en.md has 3")));

      // Same total bullets but different per-subsection distribution must also be flagged.
      writeFileSync(join(dir, "it.md"), "## 1.0.0\n### Aggiunte\n- **Uno**: a\n### Correzioni\n- **Due**: b\n- **Tre**: c\n");
      const subMismatch = notesCheck.checkVersionNotes(dir, "1.0.0").problems;
      assert.ok(subMismatch.some((p) => p.includes("it.md") && p.includes("subsection bullets [1,2]")));

      // Duplicate version heading and unknown version must be flagged.
      writeFileSync(join(dir, "it.md"), `${frOk}\n\n## 1.0.0\n- dup\n\n## 0.9.9\n- ghost\n`);
      const dupAndGhost = notesCheck.checkVersionNotes(dir, "1.0.0").problems;
      assert.ok(dupAndGhost.some((p) => p.includes("duplicate section ## 1.0.0")));
      assert.ok(dupAndGhost.some((p) => p.includes("section ## 0.9.9 is absent from en.md")));
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

// ---------- 8. Modal isolation, CSS escaping, and i18n regressions (LCH-F-02, LCH-F-06, LCH-F-09..10, I18N-18/25) ----------

describe("modal isolation, CSS escaping, and i18n regressions", () => {
  test("cssUrl escapes quotes, backslashes, and strips line breaks", () => {
    assert.equal(format.cssUrl("asset://C:\\Users\\a\"b\\shot.png"), 'url("asset://C:\\\\Users\\\\a\\"b\\\\shot.png")');
    assert.equal(format.cssUrl("http://x/a\nb\rc.png"), 'url("http://x/abc.png")');
  });

  test("nav.ts detects role=dialog/alertdialog layers, enforces LIFO Esc/B closing, and blocks background pageSide", () => {
    const prevDoc = globalThis.document;
    const makeEl = (...classes) => ({ classList: { contains: (c) => classes.includes(c) } });
    let activeLayers = [];
    let activeDialogs = [];
    globalThis.document = {
      querySelectorAll(sel) {
        if (sel.includes(".menu")) return activeLayers;
        return activeDialogs;
      },
    };
    try {
      // No modal open: modalOpen/blockingDialogOpen false, pageSide allowed.
      assert.equal(nav.modalOpen(), false);
      assert.equal(nav.blockingDialogOpen(), false);
      assert.equal(nav.canPageSide(), true);
      let sideCalls = 0;
      nav.setPageKeys({ side: () => { sideCalls++; return true; } });
      assert.equal(nav.pageSide(1), true);
      assert.equal(sideCalls, 1);

      // Search box opens: modalOpen true, blockingDialogOpen false (Ctrl K can still toggle search), pageSide blocked.
      const searchBox = makeEl("menu", "search-box");
      activeLayers = [searchBox];
      activeDialogs = [searchBox];
      assert.equal(nav.modalOpen(), true);
      assert.equal(nav.blockingDialogOpen(), false);
      assert.equal(nav.canPageSide(), false);
      assert.equal(nav.pageSide(1), false);
      assert.equal(sideCalls, 1);

      // Gallery lightbox (.shot-view) as topmost layer allows pageSide (previous/next photo).
      const shotView = makeEl("vp", "modal", "shot-view");
      activeLayers = [shotView];
      activeDialogs = [shotView];
      assert.equal(nav.modalOpen(), true);
      assert.equal(nav.blockingDialogOpen(), true);
      assert.equal(nav.canPageSide(), true);
      assert.equal(nav.pageSide(-1), true);
      assert.equal(sideCalls, 2);

      // Confirm dialog stacked above .shot-view blocks pageSide again.
      const confirm = makeEl("vp", "modal", "confirm");
      activeLayers = [shotView, confirm];
      activeDialogs = [shotView, confirm];
      assert.equal(nav.canPageSide(), false);
      assert.equal(nav.pageSide(1), false);
      assert.equal(sideCalls, 2);

      // LIFO modal closer stack: topmost closes first, then lower, then page.back(), then fallback.
      const order = [];
      nav.setPageKeys({ back: () => { order.push("page"); return true; } });
      const offA = nav.pushModalClose(() => { order.push("modal-a"); offA(); });
      const offB = nav.pushModalClose(() => { order.push("modal-b"); offB(); });
      assert.equal(nav.dispatchBack(() => order.push("fallback")), true);
      assert.equal(nav.dispatchBack(() => order.push("fallback")), true);
      assert.equal(nav.dispatchBack(() => order.push("fallback")), true);
      nav.setPageKeys({});
      assert.equal(nav.dispatchBack(() => order.push("fallback")), true);
      assert.deepEqual(order, ["modal-b", "modal-a", "page", "fallback"]);
    } finally {
      nav.setPageKeys({});
      globalThis.document = prevDoc;
    }
  });

  test("searchableSettings indexes widescreen, vsync, frameRate, and buttonPlay across all 6 locales (I18N-25)", () => {
    const settingsSrc = sources("pages/Settings.tsx", "pages/settings");
    const blockMatch = settingsSrc.match(/export const searchableSettings[\s\S]*?\];/);
    assert.ok(blockMatch, "searchableSettings declaration must exist in Settings.tsx");
    const block = blockMatch[0];
    for (const key of ["widescreen", "vsync", "frameRate", "buttonPlay"]) {
      assert.ok(block.includes(`"${key}"`), `searchableSettings must index ${key}`);
    }
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const key of ["widescreen", "vsync", "frameRate", "buttonPlay"]) {
        assert.equal(typeof cat.settings?.[key]?.name, "string", `${loc}.json missing settings.${key}.name`);
      }
    }
  });

  test("autoWide uses 1.68 threshold and Settings.tsx exposes 16:10 widescreen and fpsCap for 3DS", () => {
    // Matches DS widescreen.h (1.68 / 1.50 / 2.05) and 3DS ie_config.cpp.
    assert.equal(scale.autoWide(2560, 1080), "21:9");
    assert.equal(scale.autoWide(2050, 1000), "21:9");
    assert.equal(scale.autoWide(1920, 1080), "16:9");
    assert.equal(scale.autoWide(1680, 1000), "16:9");
    assert.equal(scale.autoWide(1679, 1000), "16:10");
    assert.equal(scale.autoWide(1920, 1200), "16:10");
    assert.equal(scale.autoWide(1280, 800), "16:10");
    assert.equal(scale.autoWide(1500, 1000), "16:10");
    assert.equal(scale.autoWide(1499, 1000), "off");
    assert.equal(scale.autoWide(1024, 768), "off");
    assert.equal(scale.autoWide(0, 1080), "off");
    assert.equal(scale.autoWide(1920, 0), "off");

    assert.deepEqual(scale.wides3ds, ["auto", "16:9", "16:10", "21:9", "off"]);
    assert.deepEqual(scale.wides, scale.wides3ds);

    const settingsSrc = sources("pages/Settings.tsx", "pages/settings");
    assert.ok(!settingsSrc.includes('rawPicked === "16:10"'), "Settings.tsx must not remap 3DS auto 16:10 to 16:9");
    assert.ok(!settingsSrc.includes('widescreen === "16:10"'), "Settings.tsx must not remap 3DS 16:10 to 16:9");
    assert.ok(settingsSrc.includes('<Opt k="frameRate"'), "Settings.tsx must render Pictures per second");
    assert.ok(!settingsSrc.includes('{!ctr && <Opt k="frameRate"'), "Settings.tsx must expose Pictures per second for 3DS");
  });

  test("Esc and Ctrl K shortcuts are localized in all 6 locales with no hardcoded keycaps (I18N-18)", () => {
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.keys?.escape, "string", `${loc}.json missing keys.escape`);
      assert.equal(typeof cat.keys?.ctrlK, "string", `${loc}.json missing keys.ctrlK`);
    }
    const searchSrc = readFileSync(join(srcDir, "components", "Search.tsx"), "utf8");
    const titleBarSrc = readFileSync(join(srcDir, "components", "TitleBar.tsx"), "utf8");
    const glyphSrc = readFileSync(join(srcDir, "icons", "Glyph.tsx"), "utf8");
    assert.ok(searchSrc.includes('t("keys.escape")'));
    assert.ok(!searchSrc.includes(">Esc<"));
    assert.ok(titleBarSrc.includes('t("keys.ctrlK")'));
    assert.ok(!titleBarSrc.includes(">Ctrl K<"));
    assert.ok(glyphSrc.includes('t("keys.ctrlK")'));
    assert.ok(!glyphSrc.includes('key("Ctrl K")'));
  });

  test("locales and release notes follow glossary conventions (I18N-22, I18N-23, I18N-26, I18N-27, I18N-30)", () => {
    const enJson = readFileSync(join(srcDir, "i18n", "locales", "en.json"), "utf8");
    const enNotes = readFileSync(join(srcDir, "i18n", "notes", "en.md"), "utf8");
    assert.doesNotMatch(enJson, /[«»]/, "en.json must not contain French guillemets");
    assert.doesNotMatch(enNotes, /[«»]/, "notes/en.md must not contain French guillemets");
    assert.doesNotMatch(enJson, /\bFull screen\b/i, "en.json must unify Fullscreen");
    assert.doesNotMatch(enNotes, /\bfull screen\b/i, "notes/en.md must unify fullscreen");

    const itJson = readFileSync(join(srcDir, "i18n", "locales", "it.json"), "utf8");
    const itNotes = readFileSync(join(srcDir, "i18n", "notes", "it.md"), "utf8");
    assert.doesNotMatch(itJson, /\b(Cubica|Ibrida)\b/, "it.json must use masculine Cubico/Ibrido");
    assert.doesNotMatch(itJson, /\b(la|della|alla)\s+3D\b/i, "it.json must use masculine il 3D");
    assert.doesNotMatch(itNotes, /\b(la|della|alla)\s+3D\b/i, "notes/it.md must use masculine il 3D");

    const jaJson = readFileSync(join(srcDir, "i18n", "locales", "ja.json"), "utf8");
    const jaNotes = readFileSync(join(srcDir, "i18n", "notes", "ja.md"), "utf8");
    for (const bad of ["まだ未対応", "ゲームパッド", "ワイド画面", "オートA"]) {
      assert.ok(!jaJson.includes(bad), `ja.json must not contain ${bad}`);
      assert.ok(!jaNotes.includes(bad), `notes/ja.md must not contain ${bad}`);
    }
    const jaCat = JSON.parse(jaJson);
    assert.equal(jaCat.settings.renderer.choices.auto, "自動");

    const esJson = readFileSync(join(srcDir, "i18n", "locales", "es.json"), "utf8");
    const esNotes = readFileSync(join(srcDir, "i18n", "notes", "es.md"), "utf8");
    assert.doesNotMatch(esJson, /\bAtaque del Ogro\b/i, "es.json must use ¡La amenaza del Ogro!");
    assert.doesNotMatch(esNotes, /\bAtaque del Ogro\b/i, "notes/es.md must use ¡La amenaza del Ogro!");
    assert.doesNotMatch(esJson, /\bFire Storm\b/, "es.json must not contain spaced Fire Storm");
    const esCat = JSON.parse(esJson);
    assert.equal(esCat.games.ogre, "¡La amenaza del Ogro!");
    assert.equal(esCat.games.full.fireEs, "Inazuma Eleven 2: Tormenta de Fuego");
    assert.equal(esCat.games.full.iceEs, "Inazuma Eleven 2: Ventisca Eterna");
    assert.equal(esCat.settings.mode.name, "Pantalla completa");
    assert.equal(esCat.settings.widescreen.name, "Pantalla panorámica");
    assert.equal(esCat.settings.vsync.name, "Sincronización vertical");
    assert.equal(esCat.settings.binder.devices.gamepad, "Mando");
    assert.equal(esCat.settings.binder.pressKey, "Pulsa una tecla…");

    const deJson = readFileSync(join(srcDir, "i18n", "locales", "de.json"), "utf8");
    const deNotes = readFileSync(join(srcDir, "i18n", "notes", "de.md"), "utf8");
    assert.doesNotMatch(deJson, /[«»]/, "de.json must not contain French guillemets");
    assert.doesNotMatch(deNotes, /[«»]/, "notes/de.md must not contain French guillemets");
    assert.doesNotMatch(deJson, /\bFire Storm\b/, "de.json must not contain spaced Fire Storm");
    const deCat = JSON.parse(deJson);
    assert.equal(deCat.games.full.fire, "Inazuma Eleven 2: Feuersturm");
    assert.equal(deCat.games.full.ice, "Inazuma Eleven 2: Eissturm");
    assert.equal(deCat.games.full.ogre, "Inazuma Eleven 3: Team Oger greift an!");
    assert.equal(deCat.games.full.bomb, "Inazuma Eleven 3: Explosion");
    assert.equal(deCat.games.full.spark, "Inazuma Eleven 3: Kettenblitz");
    assert.equal(deCat.settings.mode.name, "Vollbild");
    assert.equal(deCat.settings.widescreen.name, "Breitbild");
    assert.equal(deCat.settings.resolution3d.name, "3D-Auflösung");
    assert.equal(deCat.settings.binder.pressKey, "Taste drücken…");
    assert.equal(deCat.app.close, "Schließen");

    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const text = readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8");
      assert.doesNotMatch(text, /\b\d+×/, `${loc}.json must write ×N instead of N×`);
      assert.doesNotMatch(text, /\s>\s/, `${loc}.json must use › instead of > for breadcrumbs`);
    }
  });
});

// ---------- 9. Editor virtualized list: rendering window, filtering, selection, and localStorage hygiene (LCH-I-03, LCH-P-04) ----------

describe("src/lib/virtualList.ts & Editor/SaveEditor virtualization", () => {
  const players = Array.from({ length: 1500 }, (_, i) => ({
    id: i + 1,
    name: i === 1249 ? "Éclair Fulgurant" : i === 412 ? "Mark Evans" : `Player ${i + 1}`,
    short: i === 1249 ? "Éclair" : i === 412 ? "Mark" : `P${i + 1}`,
  }));
  const items = Array.from({ length: 1024 }, (_, i) => ({
    id: i + 1,
    name: i === 888 ? "Crampons Élite" : `Item ${i + 1}`,
    price: (i + 1) * 10,
  }));

  test("computeVirtualWindow mounts only visible slice + overscan and preserves exact total height across scroll positions", () => {
    const itemHeight = 48;
    const gap = 5;
    const stride = itemHeight + gap;
    const viewportHeight = 480;
    const overscan = 6;
    const expectedTotal = players.length * stride - gap;

    for (const scrollTop of [0, stride * 120, stride * 1249, expectedTotal]) {
      const win = virtualList.computeVirtualWindow({
        totalCount: players.length,
        scrollTop,
        viewportHeight,
        itemHeight,
        gap,
        overscan,
      });
      const renderedCount = win.end - win.start;
      assert.ok(renderedCount > 0 && renderedCount <= 26, `expected compact slice, got ${renderedCount}`);
      const renderedHeight = renderedCount * itemHeight + (renderedCount - 1) * gap;
      assert.equal(win.totalHeight, expectedTotal);
      assert.equal(win.paddingTop + renderedHeight + win.paddingBottom, expectedTotal);
    }

    // Deep scroll to player #1250 (index 1249) makes it directly renderable without any 300-row cap.
    const deepWin = virtualList.computeVirtualWindow({
      totalCount: players.length,
      scrollTop: 1249 * stride,
      viewportHeight,
      itemHeight,
      gap,
      overscan,
    });
    const deepSlice = players.slice(deepWin.start, deepWin.end);
    assert.ok(deepSlice.some((p) => p.id === 1250 && p.name === "Éclair Fulgurant"));

    // Empty and small lists behave cleanly without negative padding.
    assert.deepEqual(
      virtualList.computeVirtualWindow({ totalCount: 0, scrollTop: 500, viewportHeight, itemHeight, gap }),
      { start: 0, end: 0, paddingTop: 0, paddingBottom: 0, totalHeight: 0 },
    );
    const tiny = virtualList.computeVirtualWindow({ totalCount: 3, scrollTop: 5000, viewportHeight, itemHeight, gap });
    assert.equal(tiny.start, 0);
    assert.equal(tiny.end, 3);
    assert.equal(tiny.paddingTop, 0);
    assert.equal(tiny.paddingBottom, 0);

    // Zero viewportHeight before first layout measurement still paints a sane initial window.
    const preMeasure = virtualList.computeVirtualWindow({ totalCount: items.length, scrollTop: 0, viewportHeight: 0, itemHeight: 50, gap: 5 });
    assert.ok(preMeasure.end >= 12 && preMeasure.end < 40);
  });

  test("scrollOffsetForIndex keeps target rows visible without unnecessary movement", () => {
    const opts = { scrollTop: 530, viewportHeight: 480, itemHeight: 48, gap: 5 };
    assert.equal(virtualList.scrollOffsetForIndex(12, opts), 530); // already in view
    assert.equal(virtualList.scrollOffsetForIndex(2, opts), 2 * 53); // above viewport
    assert.equal(virtualList.scrollOffsetForIndex(30, opts), 30 * 53 + 48 - 480); // below viewport
  });

  test("filterByQuery supports accent- and case-insensitive search across large player and item lists", () => {
    // Blank query returns the original list reference with zero extra allocation.
    assert.equal(virtualList.filterByQuery(players, "   ", () => false), players);

    const playerHits = virtualList.filterByQuery(
      players,
      "  ECLAIR ",
      (p, q) => virtualList.foldQuery(p.name).includes(q) || virtualList.foldQuery(p.short).includes(q),
    );
    assert.deepEqual(playerHits.map((p) => p.id), [1250]);

    const itemHits = virtualList.filterByQuery(
      items,
      "crampons elite",
      (it, q) => virtualList.foldQuery(it.name).includes(q),
    );
    assert.deepEqual(itemHits.map((it) => it.id), [889]);

    const none = virtualList.filterByQuery(items, "nonexistent-item", (it, q) => virtualList.foldQuery(it.name).includes(q));
    assert.equal(none.length, 0);
  });

  test("resolveSelectedItem defaults to first filtered hit, selects deep rows, and preserves active edits under search", () => {
    // Default selection picks first filtered item.
    assert.equal(virtualList.resolveSelectedItem(players, players, null)?.id, 1);

    // Selecting row #1250 directly works on the full 1500-player dataset.
    assert.equal(virtualList.resolveSelectedItem(players, players, 1250)?.name, "Éclair Fulgurant");

    // Searching with cleared selection immediately highlights the first search match.
    const markHits = virtualList.filterByQuery(players, "mark", (p, q) => virtualList.foldQuery(p.name).includes(q));
    assert.equal(virtualList.resolveSelectedItem(players, markHits, null)?.id, 413);

    // Renaming the explicitly selected player while search is still active keeps that player open in detail view.
    const renamed = players.map((p) => (p.id === 413 ? { ...p, name: "Mamoru Endou", short: "Endou" } : p));
    const filteredAfterRename = virtualList.filterByQuery(renamed, "mark", (p, q) => virtualList.foldQuery(p.name).includes(q));
    assert.equal(filteredAfterRename.length, 0);
    assert.equal(virtualList.resolveSelectedItem(renamed, filteredAfterRename, 413)?.name, "Mamoru Endou");

    // Empty results with no selection returns undefined.
    assert.equal(virtualList.resolveSelectedItem(players, [], null), undefined);
  });

  test("Editor.tsx and SaveEditor.tsx wire VirtualList without the old 300-row cutoff", () => {
    const editorSrc = sources("pages/Editor.tsx", "pages/editor");
    const saveEditorSrc = readFileSync(join(srcDir, "components", "SaveEditor.tsx"), "utf8");
    const vlistSrc = readFileSync(join(srcDir, "components", "VirtualList.tsx"), "utf8");
    assert.ok(editorSrc.includes("<VirtualList"), "Editor.tsx must render lists through VirtualList");
    assert.ok(!editorSrc.includes("const LIMIT = 300"), "Editor.tsx must not hard-cap lists at 300 rows");
    assert.ok(saveEditorSrc.includes("<VirtualList"), "SaveEditor.tsx must render long item/team lists through VirtualList");
    assert.ok(vlistSrc.includes("computeVirtualWindow"), "VirtualList.tsx must compute windowed slices");
  });

  test("rememberRegion avoids redundant localStorage.setItem writes when unchanged (LCH-P-04)", () => {
    harness.resetStorage();
    const fire = { id: "BEEF", game: "ie2", region: "FR", title: "Fire", stem: "ie2firestorm", ready: true, current: true };
    cartridges.rememberRegion(fire);
    cartridges.rememberRegion(fire);
    assert.equal(harness.setItemCalls.length, 2, "the region and the version, once");
    cartridges.rememberRegion({ ...fire, id: "BEEP", region: "EU" });
    assert.equal(harness.setItemCalls.length, 4);
  });

  test("the home page's card of a game: the version played last, and every cartridge given to choose from", () => {
    harness.resetStorage();
    const v = (id, game, over = {}) => ({ id, game, platform: game === "ie3" ? "3ds" : "nds", region: "FR", languages: ["fr"], ready: true, nameKey: "", ...over });
    const games = [v("YEEF", "ie1", { current: true }), v("BEBF", "ie2"), v("BEEF", "ie2"), v("BEEP", "ie2", { region: "EU", ready: false }),
      v("AXGZ", "ie3", { region: "EU", languages: ["en", "es", "it"] }), v("AXGP", "ie3", { region: "EU", languages: ["en", "fr", "de"] })];
    assert.deepEqual(cartridges.versionsOf(games, "ie2").map((g) => g.id), ["BEEF", "BEBF"], "Firestorm then Blizzard, only what was given");
    assert.deepEqual(cartridges.versionsOf(games, "ie3").map((g) => g.id), ["AXGZ", "AXGP"]);
    assert.equal(cartridges.versionInUse(games, "ie1").id, "YEEF");
    cartridges.rememberRegion(games[1]);
    assert.equal(cartridges.versionInUse(games, "ie2").id, "BEBF", "the half played last");
    cartridges.rememberRegion(games[5]);
    assert.equal(cartridges.versionInUse(games, "ie3").id, "AXGP", "the language pack played last");
    assert.equal(cartridges.versionInUse(games.filter((g) => g.game !== "ie3"), "ie3"), undefined);
  });

  test("every way to start a game gives it the launcher's theme", () => {
    const playing = readFileSync(new URL("../src-tauri/src/commands/playing.rs", import.meta.url), "utf8");
    for (const start of ["fn ds_spawner(", "fn play_3ds("]) {
      const body = playing.slice(playing.indexOf(start)).split("\n}\n")[0];
      assert.match(body, /settings::theme_to_game\(&d\.data, v\)/, start);
    }
  });

  test("Home comes first on both sides, and three tabs hold the other Solo pages but Settings, in the order of Q / E", async () => {
    const nav = sources("components/Nav.tsx");
    const held = [...nav.matchAll(/label: "tabs\.\w+", icon: "\w+", pages: \[([^\]]*)\]/g)].map((m) => m[1].match(/\w+/g));
    assert.equal(held.length, 3);
    assert.equal(nav.match(/<nav className="nav">\s*<HomeTab /g)?.length, 2);
    assert.match(sources("components/TitleBar.tsx"), /<button className="brand"[\s\S]*?onClick=\{\(\) => onPage\(home\)\}/);
    const order = [...nav.match(/export const pages[^=]*=\s*\[([\s\S]*?)\n\];/)[1].matchAll(/\["(\w+)"/g)].map((m) => m[1]);
    assert.deepEqual(["home", ...held.flat(), "settings"], order);
  });

  test("launcher takes the PC's language at the very first start only, ships no non-MIT backgrounds, shows public bug notice, and pins third-party CI actions", () => {
    const full = ["en", "fr", "it", "ja", "es", "de"], known = (c) => [...full, "pl", "pt-BR"].includes(c);
    const at = (saved, first, pc) => firstLanguage.startLanguage(saved, known, first, pc, full);
    assert.equal(at(null, true, "fr-CA"), "fr");
    assert.equal(at(null, true, "ja"), "ja");
    assert.equal(at(null, true, "pl-PL"), "en");
    assert.equal(at(null, true, undefined), "en");
    assert.equal(at(null, false, "fr-FR"), "en", "an installation from before keeps English");
    assert.equal(at("de", true, "fr-FR"), "de");
    assert.equal(at("pl", false, "fr-FR"), "pl");
    const i18nSrc = readFileSync(join(srcDir, "i18n", "index.ts"), "utf8");
    assert.ok(!i18nSrc.includes("systemLanguage"), "src/i18n/index.ts must not use systemLanguage");

    // No bundled fire.webp / ice.webp official backgrounds remain.
    assert.equal(existsSync(join(srcDir, "assets", "backgrounds", "fire.webp")), false);
    assert.equal(existsSync(join(srcDir, "assets", "backgrounds", "ice.webp")), false);
    const artSrc = readFileSync(join(srcDir, "lib", "art.tsx"), "utf8");
    // The home page's picture: never the title card (a00), another than the last time, among those that are there.
    const pickScene = new Function(`${artSrc.match(/const scenes[^\n]*/)[0].replace(": ArtId[]", "")}
      ${artSrc.match(/export function pickScene[\s\S]*?\n}/)[0].replace("export ", "").replace("missing: (id: ArtId) => boolean, last: string | null", "missing, last").replace("): ArtId {", ") {")}
      return pickScene;`)();
    const all = new Set(Array.from({ length: 100 }, (_, i) => pickScene(() => false, "a07", i / 100)));
    assert.equal(all.size, 24);
    assert.ok(!all.has("a00") && !all.has("a07"));
    assert.equal(pickScene((id) => id !== "a03", "a03", 0.5), "a03", "the only one there");
    const mockSrc = readFileSync(join(srcDir, "data", "mock.ts"), "utf8");
    assert.ok(!artSrc.includes("fire.webp") && !artSrc.includes("ice.webp") && !artSrc.includes("versionBackgrounds"));
    assert.ok(!mockSrc.includes("fire.webp") && !mockSrc.includes("ice.webp"));

    // BugReport form renders the public #bugs visibility notice across all 6 locales.
    const dialogsSrc = readFileSync(join(srcDir, "components", "Dialogs.tsx"), "utf8");
    assert.ok(dialogsSrc.includes('t("report.publicNotice")'));
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.report?.publicNotice, "string", `${loc}.json missing report.publicNotice`);
      assert.ok(cat.report.publicNotice.includes("#bugs"), `${loc}.json report.publicNotice must mention #bugs`);
    }

    // Third-party GitHub Actions in ci.yml and version.yml are pinned by 40-char commit SHA.
    for (const wf of ["ci.yml", "version.yml"]) {
      const yml = readFileSync(join(root, ".github", "workflows", wf), "utf8");
      assert.ok(!yml.includes("dtolnay/rust-toolchain@stable"), `${wf} must pin dtolnay/rust-toolchain by SHA`);
      assert.ok(!yml.includes("Swatinem/rust-cache@v2"), `${wf} must pin Swatinem/rust-cache by SHA`);
      assert.ok(yml.includes("dtolnay/rust-toolchain@e3de266d830a87de7ef0d2a8fd0427848d6e58f1"));
      assert.ok(yml.includes("Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0"));
    }
  });
});

// ---------- 10. Nintendo 3DS controls binder diagram (roadmap 7.1) ----------

describe("Nintendo 3DS console diagram & Binder.tsx spots3ds", () => {
  test("src/assets/console/3ds.svg exists, is well-formed 600x660 SVG, and contains zero external URLs or scripts", () => {
    const svgPath = join(srcDir, "assets", "console", "3ds.svg");
    assert.equal(existsSync(svgPath), true, "src/assets/console/3ds.svg must exist");
    const svg = readFileSync(svgPath, "utf8");
    const trimmed = svg.trim();

    assert.ok(trimmed.startsWith('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 660">'), "3ds.svg must declare SVG namespace and 600x660 viewBox");
    assert.ok(trimmed.endsWith("</svg>"), "3ds.svg must close with </svg>");

    // Zero scripts, foreignObject, javascript:/data: URIs, inline event handlers, or external URLs.
    const withoutXmlns = svg.replaceAll('xmlns="http://www.w3.org/2000/svg"', "");
    assert.doesNotMatch(withoutXmlns, /https?:\/\//i, "3ds.svg must not reference external http(s) URLs");
    assert.doesNotMatch(withoutXmlns, /\b(?:xlink:)?href\s*=/i, "3ds.svg must not contain href/xlink:href attributes");
    assert.doesNotMatch(withoutXmlns, /\burl\(\s*['"]?(?!#)/i, "3ds.svg url() references must be internal fragment IDs only");
    assert.doesNotMatch(withoutXmlns, /<script\b/i, "3ds.svg must not contain <script> tags");
    assert.doesNotMatch(withoutXmlns, /<foreignObject\b/i, "3ds.svg must not contain <foreignObject> tags");
    assert.doesNotMatch(withoutXmlns, /\bjavascript:|data:/i, "3ds.svg must not contain javascript: or data: URIs");
    assert.doesNotMatch(withoutXmlns, /\son[a-z]+\s*=/i, "3ds.svg must not contain inline event handlers");

    // Verify balanced XML tags (ignoring comments).
    const noComments = trimmed.replace(/<!--[\s\S]*?-->/g, "");
    const stack = [];
    const tagRe = /<\/?([a-zA-Z][\w:-]*)(?:\s[^<>]*?)?(\/?)>/g;
    let m;
    while ((m = tagRe.exec(noComments)) !== null) {
      const [full, tag, selfClose] = m;
      if (full.startsWith("</")) {
        assert.equal(stack.pop(), tag, `mismatched closing tag </${tag}> in 3ds.svg`);
      } else if (!selfClose) {
        stack.push(tag);
      }
    }
    assert.deepEqual(stack, [], "all tags in 3ds.svg must be cleanly closed");

    // Verify key 3DS hardware features: 5:3 top screen, 4:3 bottom screen, shoulders, Circle Pad, ABXY, SELECT/START.
    assert.ok(svg.includes('width="330" height="198"'), "3ds.svg must draw a 5:3 top screen (330x198)");
    assert.ok(svg.includes('width="240" height="180"'), "3ds.svg must draw a 4:3 bottom touchscreen (240x180)");
    for (const label of [">L<", ">ZL<", ">ZR<", ">R<", ">X<", ">A<", ">B<", ">Y<", ">SELECT<", ">START<"]) {
      assert.ok(svg.includes(label), `3ds.svg must render ${label} control marking`);
    }
  });

  test("Binder.tsx maps every 3DS button (including all buttons3ds) in spots3ds with valid hotspots and non-crossing leader lines", () => {
    const binderSrc = readFileSync(join(srcDir, "components", "Binder.tsx"), "utf8");
    assert.ok(binderSrc.includes('import dsArt from "../assets/console/ds.svg";'), "Binder.tsx must keep ds.svg import");
    assert.ok(binderSrc.includes('import ctrArt from "../assets/console/3ds.svg";'), "Binder.tsx must import 3ds.svg");
    assert.ok(binderSrc.includes("src={is3ds ? ctrArt : dsArt}"), "Binder.tsx must switch console SVG on is3ds");

    const spots3dsMatch = binderSrc.match(/const spots3ds:[\s\S]*?=\s*\{([\s\S]*?)\n\};/);
    assert.ok(spots3dsMatch, "spots3ds table must exist in Binder.tsx");
    const block = spots3dsMatch[1];

    const DX = 200;
    const evalCoord = (expr) => {
      const trimmed = expr.trim();
      const plus = /^DX\s*\+\s*(\d+)$/.exec(trimmed);
      if (plus) return DX + Number(plus[1]);
      if (/^\d+$/.test(trimmed)) return Number(trimmed);
      throw new Error(`unexpected coordinate expression: ${expr}`);
    };
    const expandLine = (raw) => raw.replace(/\$\{DX\s*\+\s*(\d+)\}/g, (_, n) => String(DX + Number(n)));

    const parsed = new Map();
    const rowRe = /^\s*([A-Z0-9_]+):\s*\{\s*x:\s*([^,]+),\s*y:\s*([^,]+),\s*w:\s*(\d+),\s*h:\s*(\d+),\s*r:\s*(\d+),\s*side:\s*"([lr])",\s*row:\s*(\d+),\s*line:\s*`([^`]+)`\s*\},?\s*$/gm;
    let m;
    while ((m = rowRe.exec(block)) !== null) {
      const [, id, xExpr, yExpr, wStr, hStr, rStr, side, rowStr, lineTpl] = m;
      parsed.set(id, {
        x: evalCoord(xExpr),
        y: evalCoord(yExpr),
        w: Number(wStr),
        h: Number(hStr),
        r: Number(rStr),
        side,
        row: Number(rowStr),
        line: expandLine(lineTpl),
      });
    }

    const expectedAll = [...keys.dsButtons, ...keys.buttons3ds];
    for (const btn of keys.buttons3ds) {
      assert.ok(parsed.has(btn), `spots3ds missing 3DS button ${btn}`);
    }
    for (const btn of expectedAll) {
      assert.ok(parsed.has(btn), `spots3ds missing button ${btn}`);
    }
    assert.equal(parsed.size, expectedAll.length, "spots3ds must cover exactly all DS + 3DS console buttons");

    const segmentsByButton = [];
    for (const [id, spot] of parsed) {
      assert.ok(spot.w > 0 && spot.h > 0 && spot.r >= 0, `${id} must have positive hotspot dimensions`);
      assert.ok(spot.x - spot.w / 2 >= 200 && spot.x + spot.w / 2 <= 800, `${id} hotspot x must stay within 600px console width`);
      assert.ok(spot.y - spot.h / 2 >= 0 && spot.y + spot.h / 2 <= 660, `${id} hotspot y must stay within 660px stage height`);
      assert.ok(spot.row > 0 && spot.row < 660, `${id} label row must stay within stage height`);

      // Parse orthogonal SVG path M x y (H x | V y)+ and verify anchor start & hotspot boundary end.
      const tokens = [...spot.line.matchAll(/([MHV])(\d+(?:\s+\d+)?)/g)];
      assert.ok(tokens.length >= 2 && tokens[0][1] === "M", `${id} leader line must be a valid orthogonal SVG path`);
      const [startX, startY] = tokens[0][2].split(/\s+/).map(Number);
      assert.equal(startX, spot.side === "l" ? 184 : 816, `${id} leader line must start at its column edge`);
      assert.equal(startY, spot.row, `${id} leader line must start at its label row`);

      let cx = startX;
      let cy = startY;
      const segs = [];
      for (const [, cmd, val] of tokens.slice(1)) {
        const n = Number(val);
        const nx = cmd === "H" ? n : cx;
        const ny = cmd === "V" ? n : cy;
        segs.push({ x1: cx, y1: cy, x2: nx, y2: ny });
        cx = nx;
        cy = ny;
      }
      const left = spot.x - spot.w / 2;
      const right = spot.x + spot.w / 2;
      const top = spot.y - spot.h / 2;
      const bottom = spot.y + spot.h / 2;
      const onEdge =
        ((cx === left || cx === right) && cy >= top && cy <= bottom) ||
        ((cy === top || cy === bottom) && cx >= left && cx <= right);
      assert.ok(onEdge, `${id} leader line endpoint (${cx},${cy}) must land on hotspot edge [${left}..${right}, ${top}..${bottom}]`);
      segmentsByButton.push([id, segs]);
    }

    // Verify no two 3DS leader lines cross each other.
    const segsIntersect = (a, b) => {
      const aHoriz = a.y1 === a.y2;
      const bHoriz = b.y1 === b.y2;
      const axMin = Math.min(a.x1, a.x2), axMax = Math.max(a.x1, a.x2);
      const ayMin = Math.min(a.y1, a.y2), ayMax = Math.max(a.y1, a.y2);
      const bxMin = Math.min(b.x1, b.x2), bxMax = Math.max(b.x1, b.x2);
      const byMin = Math.min(b.y1, b.y2), byMax = Math.max(b.y1, b.y2);
      if (aHoriz && bHoriz) return a.y1 === b.y1 && axMin <= bxMax && bxMin <= axMax;
      if (!aHoriz && !bHoriz) return a.x1 === b.x1 && ayMin <= byMax && byMin <= ayMax;
      const h = aHoriz ? { xMin: axMin, xMax: axMax, y: a.y1 } : { xMin: bxMin, xMax: bxMax, y: b.y1 };
      const v = aHoriz ? { x: b.x1, yMin: byMin, yMax: byMax } : { x: a.x1, yMin: ayMin, yMax: ayMax };
      return v.x >= h.xMin && v.x <= h.xMax && h.y >= v.yMin && h.y <= v.yMax;
    };
    for (let i = 0; i < segmentsByButton.length; i++) {
      for (let j = i + 1; j < segmentsByButton.length; j++) {
        const [idA, segsA] = segmentsByButton[i];
        const [idB, segsB] = segmentsByButton[j];
        for (const sa of segsA) {
          for (const sb of segsB) {
            assert.equal(segsIntersect(sa, sb), false, `leader lines for ${idA} and ${idB} must not cross`);
          }
        }
      }
    }

    // Localized 3DS binder strings exist across all six locales.
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.settings?.binder?.howTo3ds, "string", `${loc}.json missing settings.binder.howTo3ds`);
      assert.equal(typeof cat.settings?.binder?.chosenNote3ds, "string", `${loc}.json missing settings.binder.chosenNote3ds`);
    }
  });
});

// ---------- 11. All 19 retail cartridges & dual EU 3DS language packs ----------

describe("all 19 retail cartridges & region grouping", () => {
  test("mock catalog lists all 19 supported retail cartridges with distinct EU 3DS language packs", async () => {
    const mock = await import("../src/data/mock.ts");
    assert.equal(mock.games.length, 19);
    assert.equal(mock.games.every((g) => g.supported !== false), true);
    assert.deepEqual(
      mock.games.map((g) => g.id),
      [
        "BEEF", "BEBF", "BEEP", "BEBP", "BEES", "BEBS", "BEEI", "BEBI",
        "YEEF", "YEEP", "YEEI", "YEES", "YEEJ",
        "AXGP", "AXGZ", "AXBP", "AXBZ", "AXSP", "AXSZ",
      ],
    );

    // Every game's short and full title resolves cleanly in en.json.
    for (const g of mock.games) {
      assert.notEqual(lookupEn(g.nameKey), g.nameKey, `missing i18n key ${g.nameKey}`);
      const fullKey = g.nameKey.replace("games.", "games.full.");
      assert.notEqual(lookupEn(fullKey), fullKey, `missing i18n key ${fullKey}`);
    }

    // Region code mapping covers Spain (S), Italy (I), Japan (J), and EU-2 (Z).
    assert.equal(source.regionOfCode("BEES"), "ES");
    assert.equal(source.regionOfCode("BEEI"), "IT");
    assert.equal(source.regionOfCode("YEES"), "ES");
    assert.equal(source.regionOfCode("YEEJ"), "JP");
    assert.equal(source.regionOfCode("AXGP"), "EU");
    assert.equal(source.regionOfCode("AXGZ"), "EU");

    // IE1 has 5 regions (FR, EU, IT, ES, JP), IE2 has 4 (FR, EU, ES, IT), IE3 splits EU into 2 language packs.
    assert.deepEqual(cartridges.regionsOf(mock.games, "ie1").map((r) => r.key), ["FR", "EU", "IT", "ES", "JP"]);
    assert.deepEqual(cartridges.regionsOf(mock.games, "ie2").map((r) => r.key), ["FR", "EU", "ES", "IT"]);
    const ie3Regions = cartridges.regionsOf(mock.games, "ie3");
    assert.deepEqual(ie3Regions.map((r) => r.key), ["EU:en,fr,de", "EU:en,es,it"]);
    assert.deepEqual(ie3Regions[0].versions.map((v) => v.id), ["AXGP", "AXBP", "AXSP"]);
    assert.deepEqual(ie3Regions[1].versions.map((v) => v.id), ["AXGZ", "AXBZ", "AXSZ"]);
  });

  test("regionInUse, rememberRegion, and switchTo preserve 3DS edition across EU language packs and support legacy EU storage", async () => {
    const mock = await import("../src/data/mock.ts");
    harness.resetStorage();
    const allReady = mock.games.map((g) => ({ ...g, ready: true, current: g.id === "AXBP" }));

    assert.equal(cartridges.regionKey(allReady.find((g) => g.id === "AXBP")), "EU:en,fr,de");
    assert.equal(cartridges.regionKey(allReady.find((g) => g.id === "AXBZ")), "EU:en,es,it");
    assert.equal(cartridges.regionKey(allReady.find((g) => g.id === "BEES")), "ES");
    assert.equal(cartridges.regionInUse(allReady, "ie3"), "EU:en,fr,de");

    // Switching from Bomb Blast (En,Fr,De) to the En,Es,It pack lands on Bomb Blast (AXBZ), not Team Ogre.
    assert.equal(cartridges.switchTo(allReady, "ie3", "EU:en,es,it")?.id, "AXBZ");
    // Switching from Ogre (En,Es,It) to En,Fr,De lands on AXGP.
    const onOgreEsIt = allReady.map((g) => ({ ...g, current: g.id === "AXGZ" }));
    assert.equal(cartridges.switchTo(onOgreEsIt, "ie3", "EU:en,fr,de")?.id, "AXGP");

    // Remembered 3DS pack persists across games; legacy "EU" storage falls back to first owned EU pack.
    cartridges.rememberRegion(onOgreEsIt.find((g) => g.id === "AXGZ"));
    const onIe2 = allReady.map((g) => ({ ...g, current: g.id === "BEEF" }));
    assert.equal(cartridges.regionInUse(onIe2, "ie3"), "EU:en,es,it");

    localStorage.setItem("ie.region.ie3", "EU");
    assert.equal(cartridges.regionInUse(onIe2, "ie3"), "EU:en,fr,de");
  });
});

// ---------- 12. Spanish (es) & German (de) first-class language parity ----------

describe("Spanish (es) and German (de) full language parity", () => {
  test("src/i18n/index.ts registers es and de in fullLanguages and keeps the PC's language to the first start", () => {
    const i18nSrc = readFileSync(join(srcDir, "i18n", "index.ts"), "utf8");
    const parseArray = (name) =>
      (i18nSrc.match(new RegExp(`export\\s+const\\s+${name}\\s*=\\s*\\[([^\\]]*)\\]`))?.[1] ?? "")
        .match(/["']([\w-]+)["']/g)?.map((s) => s.slice(1, -1)) ?? [];
    assert.deepEqual(parseArray("fullLanguages"), ["en", "fr", "it", "ja", "es", "de"]);
    // The pause menu gets the launcher's language as it is; the game has English for the others.
    assert.match(i18nSrc, /gameLanguageOf = \(code: string\) => code\.toLowerCase\(\)/);
    assert.match(i18nSrc, /startLanguage\(saved, [^;]*firstStart/);

    // DisplayNames for es and de capitalize cleanly to Español and Deutsch.
    const display = (code) => {
      const n = new Intl.DisplayNames([code], { type: "language" }).of(code) ?? code;
      return n.charAt(0).toUpperCase() + n.slice(1);
    };
    assert.equal(display("es"), "Español");
    assert.equal(display("de"), "Deutsch");
  });

  test("es.json and de.json load cleanly with full key parity, and es.md / de.md release notes resolve via notesOf", async () => {
    const leaves = (o, p = "") =>
      typeof o !== "object" || o === null ? [[p, o]] : Object.entries(o).flatMap(([k, v]) => leaves(v, p ? `${p}.${k}` : k));
    const enLeaves = new Map(leaves(enCatalog));

    for (const code of ["es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${code}.json`), "utf8"));
      const got = new Map(leaves(cat));
      assert.equal(got.size, enLeaves.size, `${code}.json leaf key count must match en.json`);
      for (const [k, v] of got) {
        assert.ok(enLeaves.has(k), `${code}.json has unknown key ${k}`);
        assert.equal(typeof v, "string", `${code}.json key ${k} must be a string`);
      }
    }

    const { releaseText } = await import("./notes-lib.mjs");
    const ver = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8").match(/^version = "([^"]+)"/m)[1];
    const combined = releaseText(ver);
    assert.ok(combined.includes("<!-- lang:es -->"), "combined release text must include es block");
    assert.ok(combined.includes("<!-- lang:de -->"), "combined release text must include de block");

    const esSections = updates.notesOf(combined, "es-ES");
    assert.equal(esSections[0].title, "Añadido");
    assert.ok(esSections[0].items.length > 0);

    const deSections = updates.notesOf(combined, "de-DE");
    assert.equal(deSections[0].title, "Hinzugefügt");
    assert.ok(deSections[0].items.length > 0);
  });

  test("Spanish and German docs exist, include accurate iOS FAQ, and contain zero direct .exe links", () => {
    const docPaths = [
      join(root, "docs", "faq.es.md"),
      join(root, "docs", "faq.de.md"),
      join(root, "docs", "player-guide.es.md"),
      join(root, "docs", "player-guide.de.md"),
      join(root, "docs", "lang", "README.es.md"),
      join(root, "docs", "lang", "README.de.md"),
    ];
    for (const p of docPaths) {
      assert.equal(existsSync(p), true, `missing documentation file ${p}`);
      const md = readFileSync(p, "utf8");
      assert.doesNotMatch(md, /href=["'][^"']*\.exe["']/i, `${p} must not link directly to an .exe`);
      assert.doesNotMatch(md, /\]\([^)]*\.exe\)/i, `${p} must not link directly to an .exe`);
    }
    for (const faq of [join(root, "docs", "faq.es.md"), join(root, "docs", "faq.de.md")]) {
      const md = readFileSync(faq, "utf8");
      assert.match(md, /iOS/i, `${faq} must include iOS FAQ`);
      assert.match(md, /App Store/i, `${faq} must mention App Store`);
      assert.match(md, /sideloading/i, `${faq} must mention sideloading`);
    }
  });
});

// ---------- 13. Decision 0014 Jalon B/C: legal consents, DSA sanctions/appeals, Accept-Language & reports ----------

describe("Decision 0014 Jalon B/C account legal & moderation client", () => {
  test("Android account server is opt-in only, with local controls and no multiplayer exposure", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    harness.resetInvoke(async (cmd, args) => cmd === "mobile_account_consent" ? { available: true, enabled: false }
      : cmd === "set_mobile_account_consent" ? { available: true, enabled: args.enabled } : null);
    try {
      assert.deepEqual(await cloud.mobileAccountConsent(), { available: true, enabled: false });
      assert.deepEqual(await cloud.setMobileAccountConsent(true), { available: true, enabled: true });
      assert.deepEqual(await cloud.setMobileAccountConsent(false), { available: true, enabled: false });
      assert.deepEqual(harness.invokeCalls.map(c => [c.cmd, c.args]), [["mobile_account_consent", undefined], ["set_mobile_account_consent", { enabled: true }], ["set_mobile_account_consent", { enabled: false }]]);
    } finally { harness.resetInvoke(); }
    const settings = sources("pages/settings/Launcher.tsx");
    assert.match(settings, /!multi && isAndroidLauncher\(\) && <MobileAccountOption/);
    assert.match(settings, /if \(!consent\?\.available\) return null/);
    assert.match(settings, /if \(claimed.current \|\| enable === consent.enabled\) return/);
    assert.match(settings, /setMobileAccountConsent\(enable\)/);
    const api = sources("lib/cloud.ts");
    assert.match(api, /return inTauri \? invoke<MobileAccountConsent>\("mobile_account_consent"\) : \{ available: false, enabled: false \}/);
    assert.match(api, /const state = await invoke<MobileAccountConsent>\("set_mobile_account_consent", \{ enabled \}\);\s*notifyCloudChanged\(\)/);
    const app = sources("App.tsx");
    assert.match(app, /!!account\?\.configured && !isAndroidLauncher\(\)/);
    assert.match(app, /c.mode !== "multi" \|\| isAndroidLauncher\(\)/);
    assert.match(sources("data/source.ts"), /multiplayerOffered: boolean = false/);
    assert.match(app, /const online = multiplayerOffered && !!account\?\.configured/);
    assert.match(app, /c.mode !== "multi" \|\| isAndroidLauncher\(\) \|\| !multiplayerOffered/);
    assert.match(app, /m === "multi" && \(isAndroidLauncher\(\) \|\| !multiplayerOffered\)/);
    assert.match(app, /const allowed = multiplayerOffered && !isAndroidLauncher\(\) \? \[\.\.\.pages, \.\.\.multiPages\] : pages/);
    assert.match(app, /allowed.some\(\(\[id\]\) => id === p\) \? p : "home"/);
    assert.match(app, /const toggleMode = useCallback\(\(\) => \{ if \(online\) setMode/);
    assert.match(app, /if \(\(!multiplayerOffered \|\| isAndroidLauncher\(\)\) && !pages.some\(\(\[id\]\) => id === p\)\) return/);
    const server = readFileSync(join(root, "src-tauri/src/account/server.rs"), "utf8");
    assert.match(server, /return option_env!\("IE_SERVER_URL"\)/, "Android reads only the build-time server");
    assert.match(server, /if !mobile_allowed\(&base\) \{ return Err\(not_configured\(\)\); \}/);
    assert.match(server, /NETWORK_PERMISSION.permit\(&dir, &base\)/, "captured URLs remain gated at the network boundary");
    const tokens = readFileSync(join(root, "src-tauri/src/account/tokens.rs"), "utf8");
    assert.match(tokens, /fn send_once[\s\S]*?let _permission = network_request_permit\(\)\?;[\s\S]*?resp.bytes\(\)/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      for (const key of ["name", "desc", "off", "on"]) assert.equal(typeof cat.settings.mobileAccount[key], "string");
    }
  });

  test("account status coalesces only overlapping reads and invalidates before change listeners", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const unsigned = { configured: false, signedIn: false, profile: null, policy: null, offline: false };
    const old = { ...unsigned, configured: true, signedIn: true };
    const deferred = [];
    harness.resetInvoke((cmd) => {
      assert.equal(cmd, "account_status");
      return new Promise((resolve, reject) => deferred.push({ resolve, reject }));
    });
    let next, nextAgain;
    const changed = () => { next = cloud.accountStatus(); nextAgain = cloud.accountStatus(); };
    try {
      const first = cloud.accountStatus(), firstAgain = cloud.accountStatus();
      assert.equal(harness.invokeCalls.length, 1, "concurrent App, badge and cloud readers share a single IPC");
      window.addEventListener(cloud.CLOUD_CHANGED, changed);
      cloud.notifyCloudChanged();
      assert.equal(harness.invokeCalls.length, 2, "change discards old flight before listeners read");
      deferred[0].resolve(old);
      assert.deepEqual(await Promise.all([first, firstAgain]), [old, old]);
      const third = cloud.accountStatus();
      assert.equal(harness.invokeCalls.length, 2, "old completion did not clear the new flight");
      deferred[1].resolve(unsigned);
      assert.deepEqual(await Promise.all([next, nextAgain, third]), [unsigned, unsigned, unsigned]);
      const fresh = cloud.accountStatus();
      assert.equal(harness.invokeCalls.length, 3, "settled private response is never cached");
      deferred[2].reject(new Error("network unavailable"));
      await assert.rejects(fresh, /network unavailable/);
      const retry = cloud.accountStatus();
      assert.equal(harness.invokeCalls.length, 4, "network failure does not poison future reads");
      deferred[3].resolve(unsigned);
      assert.deepEqual(await retry, unsigned);
    } finally { window.removeEventListener(cloud.CLOUD_CHANGED, changed); cloud.notifyCloudChanged(); harness.resetInvoke(); }
  });

  test("cloud interrupted uploads refresh the slot list and unknown empty slots are not downloadable", () => {
    const cloud = sources("components/account/CloudSaves.tsx");
    assert.match(cloud, /const push = [\s\S]*?catch \(e\) \{ refresh\(\); throw e; \}/);
    assert.match(cloud, /!slot.headVersionId \? \(slot.localId \? "cloud.status.pendingUpload" : "cloud.status.emptyRemote"\)/);
    assert.match(cloud, /slot.headVersionId && \(slot.status === "remote_ahead" \|\| slot.status === "remote_only"\)/);
    assert.match(sources("components/account/AccountPanel.tsx"), /s.status === "remote_only" && !!s.headVersionId/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.cloud.status.emptyRemote, "string");
      assert.equal(typeof cat.cloud.status.pendingUpload, "string");
      assert.equal(typeof cat.cloud.errors.emptySlot, "string");
    }
  });

  test("cloud conflict review carries both exact sidecar hashes and explains remote absence", () => {
    const api = sources("lib/cloud.ts");
    for (const key of ["reviewBundle", "localAchievementsSha256", "remoteAchievementsSha256", "localLabelSha256", "remoteLabelSha256"]) assert.ok(api.includes(key));
    const modal = sources("components/account/ConflictWindow.tsx");
    assert.match(modal, /conflict.localAchievementsSha256 !== conflict.remoteAchievementsSha256/);
    assert.match(modal, /conflict.localLabelSha256 !== conflict.remoteLabelSha256/);
    assert.match(modal, /conflict.localLabelSha256 && !conflict.remoteLabelSha256/);
    assert.match(modal, /conflict.reviewBundle && absentRemote[\s\S]*?cloud.conflictRemoteAbsence/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      for (const key of ["conflictDataGame", "conflictDataAchievements", "conflictDataLabel", "conflictDataChanged", "conflictRemoteAbsence"]) assert.equal(typeof cat.cloud[key], "string");
      assert.equal(typeof cat.cloud.errors.invalidSidecar, "string");
    }
  });

  test("cloud interrupted bundle publication has an explicit recovery state before play or mutations", () => {
    const pull = readFileSync(join(root, "src-tauri/src/cloud/pull.rs"), "utf8");
    const resolve = readFileSync(join(root, "src-tauri/src/cloud/resolve.rs"), "utf8");
    const playing = readFileSync(join(root, "src-tauri/src/commands/playing.rs"), "utf8");
    assert.match(pull, /transaction::apply\(saves_dir, changes, anchor\)\?/);
    assert.match(resolve, /write_prepared_save\([\s\S]*?\)\?;\s*state.upsert_link/);
    assert.equal((playing.match(/recover_pending_bundle\(&d.saves\(\)\)\?/g) ?? []).length, 3, "desktop DS, desktop 3DS and Android all guard play");
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.cloud.errors.applyRecovery, "string");
    }
  });

  test("protected recovery archives are shown honestly and backup operations use the game lease", () => {
    const settings = sources("pages/settings/Saves.tsx");
    const dialog = sources("components/Dialogs.tsx");
    const commands = readFileSync(join(root, "src-tauri/src/commands/save_files.rs"), "utf8");
    const cli = readFileSync(join(root, "src-tauri/src/cli.rs"), "utf8");
    assert.match(settings, /usage.protectedCopies[\s\S]*?settings.used.protectedDetail/);
    assert.match(dialog, /b.protected && `[^`]*backups.protected/);
    assert.match(commands, /apply_backup_settings[\s\S]*?may_rotate && cloud::check_pending_bundle[\s\S]*?backups::recycle/);
    assert.match(commands, /set_backup_settings[\s\S]*?mobile::reserve_edition_policy\(code\)\?[\s\S]*?apply_backup_settings\(&d, conf, idle\)/);
    assert.match(commands, /restore_backup[\s\S]*?reserve_edition_paths\(expected_code.as_deref\(\)\)[\s\S]*?recover_pending_bundle[\s\S]*?backups::restore/);
    assert.match(cli, /fn play_with[\s\S]*?recover_pending_bundle[\s\S]*?return EXIT_FAILED/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.settings.used.protected_other, "string");
      assert.equal(typeof cat.settings.used.protectedDetail, "string");
      assert.equal(typeof cat.backups.protected, "string");
    }
  });

  test("local backup restores use the same recoverable save journal, with translated pending recovery", () => {
    const backups = readFileSync(join(root, "src-tauri/src/backups.rs"), "utf8");
    const journal = readFileSync(join(root, "src-tauri/src/cloud/transaction.rs"), "utf8");
    const restore = backups.slice(backups.indexOf("pub fn restore("), backups.indexOf("#[cfg(test)]"));
    assert.match(restore, /manifest::check[\s\S]*?apply_restore/);
    assert.match(restore, /RestoreContent::Directory[\s\S]*?apply_restore/);
    assert.doesNotMatch(restore, /remove_dir_all\(&target\)/);
    assert.match(journal, /verify_published\(saves, &journal\)\?;\s*finish_marker/);
    assert.match(journal, /rollback\(saves, &dir, &journal\)/);
    for (const loc of ["de", "en", "es", "fr", "it", "ja"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.errors.backups.recoveryPending, "string");
    }
  });

  test("normalizeServerLang and legalDocUrl enforce 6 server languages and safe URLs", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    assert.equal(cloud.normalizeServerLang(undefined), "en");
    assert.equal(cloud.normalizeServerLang(""), "en");
    assert.equal(cloud.normalizeServerLang("pt-BR"), "en");
    assert.equal(cloud.normalizeServerLang("fr-FR"), "fr");
    assert.equal(cloud.normalizeServerLang("IT"), "it");
    assert.equal(cloud.normalizeServerLang("ja_JP"), "ja");
    assert.equal(cloud.normalizeServerLang("es-ES"), "es");
    assert.equal(cloud.normalizeServerLang("de-AT"), "de");

    assert.equal(
      cloud.legalDocUrl("https://api.ierecomp.com/", "terms", "fr-FR"),
      "https://api.ierecomp.com/terms?lang=fr",
    );
    assert.equal(
      cloud.legalDocUrl("http://127.0.0.1:8080/", "privacy", "de-DE"),
      "http://127.0.0.1:8080/privacy?lang=de",
    );
    assert.equal(
      cloud.legalDocUrl("http://localhost:3000", "terms", "unknown"),
      "http://localhost:3000/terms?lang=en",
    );
    // Reject non-loopback HTTP, query/fragment injection, empty URLs, and unknown doc kinds.
    assert.equal(cloud.legalDocUrl("http://api.ierecomp.com", "terms", "en"), null);
    assert.equal(cloud.legalDocUrl("http://localhost.evil.example", "terms", "en"), null);
    assert.equal(cloud.legalDocUrl("https://api.ierecomp.com?x=1", "terms", "en"), null);
    assert.equal(cloud.legalDocUrl(null, "terms", "en"), null);
    assert.equal(cloud.legalDocUrl("https://api.ierecomp.com", "cookies", "en"), null);
  });

  test("pendingLegalConsents detects missing and outdated versions without false positives before load", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    assert.deepEqual(cloud.pendingLegalConsents(null, { terms: "2026-12-16", privacy: "2026-12-16" }), []);

    const noneAccepted = cloud.pendingLegalConsents({
      currentVersions: { terms: "2026-12-16", privacy: "2026-12-17" },
      consents: [],
    });
    assert.deepEqual(noneAccepted, [
      { kind: "terms", requiredVersion: "2026-12-16", acceptedVersion: null },
      { kind: "privacy", requiredVersion: "2026-12-17", acceptedVersion: null },
    ]);

    const partial = cloud.pendingLegalConsents({
      currentVersions: { terms: "2026-12-16", privacy: "2026-12-17" },
      consents: [
        { id: "c1", docKind: "terms", docVersion: "2026-12-16", acceptedAt: "2026-12-16T10:00:00Z", ipTruncated: "192.0.2.0/24" },
        { id: "c2", docKind: "privacy", docVersion: "2026-10-01", acceptedAt: "2026-10-01T10:00:00Z", ipTruncated: "192.0.2.0/24" },
      ],
    });
    assert.deepEqual(partial, [
      { kind: "privacy", requiredVersion: "2026-12-17", acceptedVersion: "2026-10-01" },
    ]);

    // Falls back to policy.legalVersions when currentVersions fields are empty.
    const fromPolicy = cloud.pendingLegalConsents(
      { currentVersions: { terms: "", privacy: "" }, consents: [] },
      { terms: "2026-12-16", privacy: "" },
    );
    assert.deepEqual(fromPolicy, [
      { kind: "terms", requiredVersion: "2026-12-16", acceptedVersion: null },
    ]);
  });

  test("legalNotices uses the server's notices, or the documents by name from an older server", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const versions = { terms: "2026-12-22", privacy: "2026-12-22.2" };
    const notice = { docKind: "terms", docVersion: "2026-12-22", previousVersion: "2026-12-16", summary: ["What changed"] };
    assert.deepEqual(cloud.legalNotices({ currentVersions: versions, consents: [], pending: [notice] }), [notice]);
    // The server says that nothing is left: nothing is asked, whatever the versions say.
    assert.deepEqual(cloud.legalNotices({ currentVersions: versions, consents: [], pending: [] }), []);
    assert.deepEqual(cloud.legalNotices({ currentVersions: versions, consents: [], pending: null }), [
      { docKind: "terms", docVersion: "2026-12-22", previousVersion: null, summary: [] },
      { docKind: "privacy", docVersion: "2026-12-22.2", previousVersion: null, summary: [] },
    ]);
    assert.deepEqual(cloud.legalNotices(null), []);
    assert.equal(cloud.isTermsNotAccepted('{"code":"online.errors.termsNotAccepted","params":{},"message":""}'), true);
    assert.equal(cloud.isTermsNotAccepted(new Error("online.errors.banned")), false);
  });

  test("sanctionLifecycleState, canAppealSanction, validateAppealText, and applyAppealToSanctions match DSA Art. 17 rules", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    const activeMute = {
      id: "s-1", kind: "mute", scope: "online", reasonCode: "chat_abuse", reasonText: "Spam",
      issuedAt: "2026-12-15T10:00:00Z", expiresAt: "2026-12-22T10:00:00Z", revokedAt: null,
      active: true, appealStatus: "none", appealText: null, appealedAt: null, decidedAt: null, decidedNote: null,
    };
    const revokedWarn = { ...activeMute, id: "s-2", active: false, revokedAt: "2026-12-16T08:00:00Z", appealStatus: "overturned" };
    const expiredMute = { ...activeMute, id: "s-3", active: false, revokedAt: null, appealStatus: "none" };
    const pendingAppeal = { ...activeMute, id: "s-4", appealStatus: "pending" };

    assert.equal(cloud.sanctionLifecycleState(activeMute), "active");
    assert.equal(cloud.sanctionLifecycleState(revokedWarn), "revoked");
    assert.equal(cloud.sanctionLifecycleState(expiredMute), "expired");

    assert.equal(cloud.canAppealSanction(activeMute), true);
    assert.equal(cloud.canAppealSanction(expiredMute), true);
    assert.equal(cloud.canAppealSanction(revokedWarn), false);
    assert.equal(cloud.canAppealSanction(pendingAppeal), false);

    assert.deepEqual(cloud.validateAppealText("   "), { ok: false, code: "account.badAppealText" });
    assert.deepEqual(cloud.validateAppealText("a".repeat(2001)), { ok: false, code: "account.badAppealText" });
    assert.deepEqual(cloud.validateAppealText("bell\x07char"), { ok: false, code: "account.badAppealText" });
    assert.deepEqual(cloud.validateAppealText("  Line 1\nLine 2\t😊  "), { ok: true, text: "Line 1\nLine 2\t😊" });
    assert.equal(cloud.validateAppealText("😀".repeat(2000)).ok, true);

    const updated = cloud.applyAppealToSanctions([activeMute, revokedWarn], {
      id: "s-1",
      appealStatus: "pending",
      appealText: "Please review",
      appealedAt: "2026-12-16T19:00:00Z",
    });
    assert.equal(activeMute.appealStatus, "none", "must not mutate original sanction");
    assert.equal(updated[0].appealStatus, "pending");
    assert.equal(updated[0].appealText, "Please review");
    assert.equal(updated[1].appealStatus, "overturned");
  });

  test("sanctionReason and sanctionRemaining explain the automatic chat mute in the player's language", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const autoMute = {
      id: "s-9", kind: "mute", scope: "online", reasonCode: "chat_filter_repeated",
      reasonText: "Automatic mute for 60 minutes: 5 messages blocked by the chat filter within 10 minutes.",
      issuedAt: "2026-12-21T10:00:00Z", expiresAt: "2026-12-21T11:00:00Z", revokedAt: null,
      active: true, appealStatus: "none", appealText: null, appealedAt: null, decidedAt: null, decidedNote: null,
    };
    assert.deepEqual(cloud.sanctionReason(autoMute), {
      key: "account.sanctions.reasons.chat_filter_repeated",
      values: { minutes: 60 },
    });
    assert.deepEqual(cloud.sanctionReason({ ...autoMute, expiresAt: null }), {
      key: "account.sanctions.reasons.chat_filter_repeated_open",
      values: {},
    });
    assert.equal(cloud.sanctionReason({ ...autoMute, reasonCode: "chat_abuse" }), null, "moderator reasons keep the server text");

    const at = (iso) => Date.parse(iso);
    assert.deepEqual(cloud.sanctionRemaining(autoMute, at("2026-12-21T10:15:30Z")), { hours: 0, minutes: 45 });
    assert.deepEqual(
      cloud.sanctionRemaining({ ...autoMute, expiresAt: "2026-12-22T10:00:00Z" }, at("2026-12-21T10:00:00Z")),
      { hours: 24, minutes: 0 },
    );
    assert.equal(cloud.sanctionRemaining(autoMute, at("2026-12-21T11:00:00Z")), null, "over");
    assert.equal(cloud.sanctionRemaining({ ...autoMute, active: false }, at("2026-12-21T10:00:00Z")), null);
    assert.equal(cloud.sanctionRemaining({ ...autoMute, revokedAt: "2026-12-21T10:05:00Z" }, at("2026-12-21T10:10:00Z")), null);
    assert.equal(cloud.sanctionRemaining({ ...autoMute, expiresAt: null }, at("2026-12-21T10:10:00Z")), null);

    const en = JSON.parse(readFileSync(join(srcDir, "i18n/locales/en.json"), "utf8"));
    assert.ok(en.account.sanctions.reasons.chat_filter_repeated.includes("{{minutes}}"));
    assert.ok(en.online.errors.muted && en.online.errors.profanityBlocked && en.online.errors.linksNotAllowed);
  });

  test("cloudErrorText translates both account.errors.* and error.rs errors.account.* codes", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    const apiErr = JSON.stringify({ code: "account.errors.sessionExpired", params: {}, message: "fallback" });
    assert.equal(cloud.cloudErrorText(apiErr, t), lookupEn("account.errors.sessionExpired"));

    const failErr = JSON.stringify({ code: "account.appealAlreadySubmitted", params: {}, message: "English fallback" });
    const frCatalog = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "fr.json"), "utf8"));
    const tFr = (key) => key.split(".").reduce((acc, k) => (acc && typeof acc === "object" ? acc[k] : undefined), frCatalog) ?? "";
    assert.equal(cloud.cloudErrorText(failErr, tFr), frCatalog.errors.account.appealAlreadySubmitted);
  });

  test("Tauri IPC commands pass exact camelCase payloads and Account UI stays strictly gated behind configured", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "account_consents") {
        return { currentVersions: { terms: "2026-12-16", privacy: "2026-12-16" }, consents: [] };
      }
      if (cmd === "account_accept_consent") {
        return { id: "c-1", docKind: args.docKind, docVersion: args.docVersion, acceptedAt: "2026-12-16T20:00:00Z", ipTruncated: "192.0.2.0/24" };
      }
      if (cmd === "account_sanctions") return [];
      if (cmd === "account_appeal_sanction") {
        return { id: args.sanctionId, appealStatus: "pending", appealText: args.reason, appealedAt: "2026-12-16T20:05:00Z" };
      }
      if (cmd === "account_open_legal") return null;
      if (cmd === "online_submit_report") {
        return { id: "rep-1", targetAccountId: args.targetId, category: args.category, status: "open", createdAt: "2026-12-16T20:10:00Z" };
      }
      if (cmd === "online_live_matches") {
        return {
          activeCount: 1,
          totalSpectators: 2,
          matches: [
            {
              matchId: "m-1",
              mode: "friendly",
              rated: false,
              phase: "first_half",
              home: { characterId: "c-fr", name: "Mark", cartridge: "YEEF" },
              away: { characterId: "c-es", name: "Axel", cartridge: "YEES" },
              scoreHome: 1,
              scoreAway: 0,
              tick: 120,
              spectatorCount: 2,
              maxSpectators: 20,
              spectatable: true,
              startedAtMs: 1765929600000,
            },
          ],
        };
      }
      return null;
    });

    const consents = await cloud.accountConsents();
    assert.equal(consents.currentVersions.terms, "2026-12-16");
    await cloud.accountAcceptConsent("terms", "2026-12-16");
    await cloud.accountSanctions();
    await assert.rejects(() => cloud.accountAppealSanction("s-1", "   "), /account\.badAppealText/);
    await cloud.accountAppealSanction("s-1", "  My appeal explanation  ");
    await cloud.accountOpenLegal("privacy", "es-ES");
    await cloud.onlineSubmitReport("chat", "acc-target", "Abusive message", { channel: "room" });
    const live = await cloud.onlineLiveMatches();
    assert.equal(live.activeCount, 1);
    assert.equal(live.totalSpectators, 2);
    assert.equal(live.matches[0].away.cartridge, "YEES");

    assert.deepEqual(
      harness.invokeCalls.map((c) => [c.cmd, c.args]),
      [
        ["account_consents", undefined],
        ["account_accept_consent", { docKind: "terms", docVersion: "2026-12-16" }],
        ["account_sanctions", undefined],
        ["account_appeal_sanction", { sanctionId: "s-1", reason: "My appeal explanation" }],
        ["account_open_legal", { docKind: "privacy", lang: "es" }],
        ["online_submit_report", { category: "chat", targetId: "acc-target", reason: "Abusive message", context: { channel: "room" } }],
        ["online_live_matches", undefined],
      ],
    );

    // Strict offline-by-default UI gating: AccountBadge and CloudSaves show nothing
    // without a configured server.
    const accountCloudSrc = sources("components/account", "components/online");
    const settingsSrc = sources("pages/Settings.tsx", "pages/settings");
    assert.equal(accountCloudSrc.match(/if \(!status\?\.configured\) return null;/g)?.length, 2, "the account button and the cloud saves show nothing without a server");
    assert.ok(!settingsSrc.includes("AccountPanel"), "the account has its window and its page, not a third place in Settings");
  });

  test("active online save ownership is protected by the native close request and a safe confirmation", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    harness.resetInvoke(async () => null);
    await cloud.onlineCloseApproved();
    assert.deepEqual(harness.invokeCalls.map(c => [c.cmd,c.args]), [["online_close_approved", undefined]]);
    const app = sources("App.tsx");
    assert.match(app, /listen\("online-close-requested"/);
    assert.match(app, /<Confirm safe title=\{t\("online.play.closeTitle"\)\}/);
    const native = readFileSync(join(srcDir, "../src-tauri/src/lib.rs"), "utf8");
    assert.match(native, /WindowEvent::CloseRequested/);
    assert.match(native, /api.prevent_close\(\)/);
    assert.match(native, /online_close_approved/);
  });

  test("account and social request claims ignore repeated clicks and unlock after failure", async () => {
    const { singleFlight } = await import("../src/lib/singleFlight.ts");
    const run = singleFlight();
    let answer, calls = 0;
    const pending = run(async () => { calls++; await new Promise(resolve => { answer = resolve; }); });
    await run(async () => { calls++; });
    assert.equal(calls, 1, "duplicate call never sent before the button renders disabled");
    answer(); await pending;
    await assert.rejects(run(async () => { throw new Error("offline"); }), /offline/);
    await run(async () => { calls++; });
    assert.equal(calls, 2);
    assert.match(sources("components/account/useRequest.ts"), /scope\?\.\(-1\)/, "request scope is released in finally even after unmount");
    assert.match(sources("components/online/OnlineClubPage.tsx"), /membership\.run\(async \(\) => \{ await onlineJoinClub/, "join and create share one claim");
  });

  test("match center shows the server's leading ranks and the player's returned rank without inventing entries", async () => {
    const { arenaRanks, arenaLive } = await import("../src/lib/onlineArena.ts");
    const entries = [{ rank: 7, characterId: "mine" }, { rank: 3, characterId: "c" }, { rank: 1, characterId: "a" }, { rank: 2, characterId: "b" }];
    assert.deepEqual(arenaRanks(entries, "mine", 2).map(e => e.rank), [1, 2, 7]);
    assert.deepEqual(arenaRanks(entries, "absent", 2).map(e => e.rank), [1, 2]);
    assert.deepEqual(entries.map(e => e.rank), [7, 3, 1, 2], "no mutation of server list");
    const games = [
      { matchId: "older", startedAtMs: 1, home: { cartridge: "YEEF" }, away: { cartridge: "YEEP" } },
      { matchId: "other", startedAtMs: 3, home: { cartridge: "BEEF" }, away: { cartridge: "BEBF" } },
      { matchId: "newer", startedAtMs: 2, home: { cartridge: "yees" }, away: { cartridge: "YEEI" } },
    ];
    assert.deepEqual(arenaLive(games, ["YEEF", "YEEP", "YEEI", "YEES"]).map(m => m.matchId), ["newer", "older"]);
    const src = sources("components/online/OnlineArena.tsx");
    assert.match(src, /if \(!open\) return;/, "collapsed board does not call the server");
    assert.match(src, /if \(!alive \|\| busy \|\| document.hidden\) return;/);
    assert.doesNotMatch(src, /onlineRequestTicket|onlinePlay\(|onlineQueueJoin/, "read only, cannot join or alter a match");
    assert.match(src, /setLive\(\{ data: response, at: Date.now\(\) \}\)/, "timestamp only a successful response");
    assert.match(src, /setRanks\(\{ data: response, at: Date.now\(\) \}\)/);
    assert.match(src, /error != null \? "multi.arena.cached"/, "a failed refresh explicitly labels the previous response");
    assert.match(src, /loading \? "multi.arena.noCachedLive"/, "a cached empty board must not claim there are no live matches now");
  });

  test("online privacy list reports failed reads and unblocking does not regress after refresh failure", () => {
    const src = sources("components/online/OnlineFriendsPage.tsx");
    assert.match(src, /useState<OnlineBlock\[\] \| null>\(null\)/);
    assert.match(src, /const reload = useCallback\(\(\) => run/);
    assert.match(src, /req.error && <div[^>]*><Sk[^>]*onClick=\{\(\) => void reload\(\)\}/);
    assert.match(src, /await onlineUnblock\(b.accountId\);[\s\S]*?setBlocks\(\(current\) => current\?\.filter[\s\S]*?const next = await onlineBlocks\(\)/);
    assert.match(src, /friends === null \? "multi.loading" : "online.social.friendsEmpty"/);
    const home = sources("components/online/OnlineHome.tsx");
    assert.match(home, /friends === null \? "multi.loading" : "multi.home.noFriend"/);
    assert.match(home, /club === undefined \? t\("multi.loading"\)/);
  });

  test("online polling is single-flight and a mutation invalidates older reads before rendering", async () => {
    const { refreshGate } = await import("../src/lib/refreshGate.ts");
    const gate = refreshGate();
    const first = gate.begin();
    assert.ok(first.current()); assert.equal(gate.begin(), null, "focus and timer do not overlap");
    assert.equal(gate.mutation(1), 1); assert.equal(first.current(), false);
    assert.equal(gate.begin(), null, "an action owns the snapshot");
    assert.equal(gate.mutation(1), 2);
    assert.equal(gate.mutation(-1), 1); assert.equal(gate.begin(), null);
    assert.equal(gate.mutation(-1), 0);
    const second = gate.begin(); first.finish(); assert.ok(second.current(), "old completion cannot release new read");
    gate.invalidate(); assert.equal(second.current(), false);
    const third = gate.begin(); second.finish(); assert.ok(third.current()); third.finish();
    assert.ok(gate.begin(), "completion allows the next scheduled read");
    const hub = sources("components/online/OnlineHub.tsx");
    assert.match(hub, /const pending = poll.mutation\(change\)/);
    assert.match(hub, /const ticket = poll.begin\(\)/);
    assert.match(hub, /await Promise.allSettled\(requests\)/);
    assert.match(hub, /ticket.current\(\)/);
  });

  test("online selection serializes native writes, drops obsolete requests and survives a failure", async () => {
    const { serialLatest } = await import("../src/lib/serialLatest.ts");
    const serial = serialLatest();
    let release, native = "";
    const shown = [];
    const first = serial.run(async current => {
      await new Promise(resolve => { release = resolve; });
      native = "ie1-A";
      if (current()) shown.push(native);
    });
    await new Promise(resolve => setImmediate(resolve));
    const second = serial.run(async () => { throw new Error("must be skipped"); });
    const third = serial.run(async current => {
      native = "ie2-C";
      if (current()) shown.push(native);
    });
    release(); await Promise.all([first, second, third]);
    assert.equal(native, "ie2-C"); assert.deepEqual(shown, ["ie2-C"]);
    await assert.rejects(serial.run(async () => { throw new Error("failed"); }), /failed/);
    await serial.run(async current => { if (current()) shown.push("retry"); });
    assert.deepEqual(shown, ["ie2-C", "retry"]);
  });

  test("online queue cancellation waits for an in-flight retry, leaves once and never joins again", async () => {
    const { onlineQueueRun } = await import("../src/lib/onlineQueue.ts");
    const events = [];
    let answer, retry, requests = 0;
    const flush = () => new Promise(resolve => setImmediate(resolve));
    const run = onlineQueueRun({
      request: () => { requests++; return new Promise(resolve => { answer = resolve; }); },
      leave: async () => { events.push("leave"); },
      schedule: (f) => { retry = () => { retry = undefined; f(); }; return () => { retry = undefined; }; },
      queued: () => events.push("queued"), started: () => events.push("started"),
      cancelling: () => events.push("cancelling"), cancelled: () => events.push("cancelled"),
      failed: (e) => events.push(e),
    });
    run.start(); run.start(); // rapid double-click still has one native request
    await flush(); assert.equal(requests, 1);
    answer({ status: "queued" }); await flush();
    retry(); await flush(); assert.equal(requests, 2);
    const cancelled = run.cancel(); const cancelledAgain = run.cancel();
    await flush(); assert.deepEqual(events, ["queued", "cancelling"]);
    answer({ status: "queued" }); await cancelled; await cancelledAgain;
    assert.deepEqual(events, ["queued", "cancelling", "leave", "cancelled"]);
    assert.equal(run.active(), false); assert.equal(retry, undefined);
  });

  test("admission that wins the cancellation race is reported as playing, never as left", async () => {
    const { onlineQueueRun } = await import("../src/lib/onlineQueue.ts");
    let answer;
    const events = [];
    const scope = { game: "ie1", characterId: "fixture-a", sessionId: 7 };
    const run = onlineQueueRun({
      request: () => new Promise(resolve => { answer = resolve; }),
      leave: async () => events.push("leave"), schedule: () => () => {},
      queued: () => events.push("queued"), started: (state) => { assert.deepEqual(state.scope, scope); events.push("started"); },
      cancelling: () => events.push("cancelling"), cancelled: () => events.push("cancelled"), failed: () => events.push("failed"),
    });
    run.start(); await new Promise(resolve => setImmediate(resolve));
    const cancel = run.cancel(); answer({ status: "started", scope }); await cancel;
    assert.deepEqual(events, ["cancelling", "started"]);
  });

  test("failed leave is not a successful cancellation; dispose cleans a queued place", async () => {
    const { onlineQueueRun } = await import("../src/lib/onlineQueue.ts");
    const events = [];
    const flush = () => new Promise(resolve => setImmediate(resolve));
    let fail = true;
    const ops = {
      request: async () => ({ status: "queued" }),
      leave: async () => { events.push("leave"); if (fail) throw new Error("offline"); },
      schedule: () => () => events.push("cleared"),
      queued: () => events.push("queued"), started: () => events.push("started"),
      cancelling: () => events.push("cancelling"), cancelled: () => events.push("cancelled"), failed: () => events.push("failed"),
    };
    let run = onlineQueueRun(ops); run.start(); await flush(); await run.cancel();
    assert.deepEqual(events, ["queued", "cleared", "cancelling", "leave", "failed"]);
    events.length = 0; fail = false;
    run = onlineQueueRun(ops); run.start(); await flush(); run.dispose(); await flush();
    assert.deepEqual(events, ["queued", "cleared", "leave"]);
  });

  test("onlinePlayBlocker names the first thing to fix before « Play online », and the old ticket buttons are gone", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const ok = { ageDeclared: true, emailVerified: true };
    assert.equal(cloud.onlinePlayBlocker(ok, "YEEF", "YEEF"), null);
    assert.equal(cloud.onlinePlayBlocker(ok, "yeef", "YEEF"), null);
    assert.equal(cloud.onlinePlayBlocker({ ageDeclared: false, emailVerified: false }, "YEEF", "YEEP"), "age");
    assert.equal(cloud.onlinePlayBlocker({ ageDeclared: true, emailVerified: false }, "YEEF", "YEEF"), "email");
    assert.equal(cloud.onlinePlayBlocker(ok, "YEEF", "YEEP"), "cartridge");
    assert.equal(cloud.onlinePlayBlocker(null, "YEES", "YEES"), null);
    const src = sources("components/account", "components/online");
    assert.doesNotMatch(src, /online\.(requestTicket|joinQueue|ticketAdmitted)/, "no raw ticket or manual queue in the window");
    assert.match(src, /onlinePlay\(\{ cartridge: game.id, characterId: character.id \}\)/);
  });

  test("isOnlineIe1Game includes YEES and cloudGroupForGame covers all 13 DS and 6 EU 3DS codes", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const mk = (id, game, platform = "nds", region = "EU") => ({ id, game, platform, nameKey: "games.ie1", region, art: "a12", ready: true });

    for (const id of ["YEEF", "YEEP", "YEEI", "YEES"]) {
      assert.equal(cloud.isOnlineIe1Game(mk(id, "ie1")), true, `online IE1 must allow ${id}`);
      assert.equal(cloud.cloudGroupForGame(mk(id, "ie1")), "ie1-eu", `cloud group for ${id}`);
    }
    assert.equal(cloud.isOnlineIe1Game(mk("YEEJ", "ie1", "nds", "JP")), false, "YEEJ must stay excluded from EU online");
    assert.equal(cloud.cloudGroupForGame(mk("YEEJ", "ie1", "nds", "JP")), null, "YEEJ must stay excluded from EU cloud");

    for (const id of ["BEEF", "BEBF", "BEEP", "BEBP", "BEES", "BEBS", "BEEI", "BEBI"]) {
      assert.equal(cloud.isOnlineIe1Game(mk(id, "ie2")), false, `IE2 ${id} is not IE1 online`);
      assert.equal(cloud.cloudGroupForGame(mk(id, "ie2")), "ie2-eu", `cloud group for ${id}`);
    }
    assert.equal(cloud.cloudGroupForGame(mk("BEEJ", "ie2", "nds", "JP")), null);

    for (const id of ["AXGP", "AXGZ", "AXBP", "AXBZ", "AXSP", "AXSZ"]) {
      assert.equal(cloud.isOnlineIe1Game(mk(id, "ie3", "3ds")), false);
      assert.equal(cloud.cloudGroupForGame(mk(id, "ie3", "3ds")), "ie3-eu", `EU 3DS ${id} maps to ie3-eu cloud`);
    }
    assert.equal(cloud.cloudGroupForGame(mk("AXGJ", "ie3", "3ds", "JP")), null, "JP 3DS excluded from EU cloud");
    assert.equal(cloud.cloudGroupForGame(mk("BOEJ", "ie3", "nds", "JP")), null, "JP DS IE3 excluded from EU cloud");

    // The Saves page wires CloudSaves, with saves and, for Inazuma Eleven 3, without one.
    const savesSrc = readFileSync(join(srcDir, "pages", "Saves.tsx"), "utf8");
    assert.equal((savesSrc.match(/<CloudSaves\b/g) ?? []).length, 2, "Saves and NoSave3ds should render CloudSaves");
  });
});

// ---------- 14. IE3 3DS comfort parity (second window, fast-forward) & native Metal GPU API ----------

describe("IE3 3DS comfort parity & native Metal GPU API", () => {
  test("rendererApis exposes Metal on macOS, excludes Direct3D 12 on 3DS Windows while keeping it on DS, and effectiveRendererApi maps legacy 3DS d3d12 to auto", () => {
    const winUa = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
    const macUa = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";
    const linuxUa = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36";
    const iosUa = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15";

    // DS (!ctr): unchanged on all platforms (Direct3D 12 kept on Windows).
    assert.deepEqual(scale.rendererApis(winUa), ["auto", "d3d11", "d3d12", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(winUa, false), ["auto", "d3d11", "d3d12", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(macUa), ["auto", "metal", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(linuxUa), ["auto", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(iosUa), ["auto", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(""), ["auto", "vulkan", "opengl"]);

    // 3DS (ctr === true): excludes d3d12 on Windows (matching 3DS pause_menu.cpp) while keeping Metal on macOS.
    assert.deepEqual(scale.rendererApis(winUa, true), ["auto", "d3d11", "vulkan", "opengl"]);
    assert.equal(scale.rendererApis(winUa, true).includes("d3d12"), false);
    assert.deepEqual(scale.rendererApis(macUa, true), ["auto", "metal", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(linuxUa, true), ["auto", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis(iosUa, true), ["auto", "vulkan", "opengl"]);
    assert.deepEqual(scale.rendererApis("", true), ["auto", "vulkan", "opengl"]);

    // Legacy 3DS video.api = d3d12 maps to auto without altering DS configs.
    assert.equal(scale.effectiveRendererApi("d3d12", true), "auto");
    assert.equal(scale.effectiveRendererApi("D3D12", true), "auto");
    assert.equal(scale.effectiveRendererApi("d3d12", false), "d3d12");
    assert.equal(scale.effectiveRendererApi("d3d12"), "d3d12");
    assert.equal(scale.effectiveRendererApi("d3d11", true), "d3d11");
    assert.equal(scale.effectiveRendererApi("vulkan", true), "vulkan");
    assert.equal(scale.effectiveRendererApi("metal", true), "metal");
    assert.equal(scale.effectiveRendererApi("opengl", true), "opengl");
    assert.equal(scale.effectiveRendererApi(undefined, true), "auto");
    assert.equal(scale.effectiveRendererApi("", false), "auto");

    for (const api of ["auto", "d3d12", "vulkan", "metal"]) {
      assert.equal(scale.hasGpuShaders(api), true, `GPU shaders must be enabled for ${api}`);
    }
    for (const api of ["d3d11", "opengl", "", undefined]) {
      assert.equal(scale.hasGpuShaders(api), false, `GPU shaders must be disabled for ${String(api)}`);
    }
  });

  test("displayScreenControls and Settings.tsx follow the pause menus: second window and widescreen override the layout", () => {
    // DS: layout shown only when widescreen and the second window are off; PiP never shown.
    const dsPlain = scale.displayScreenControls(false, false, false);
    assert.equal(dsPlain.showLayout, true);
    assert.equal(dsPlain.showPip("single"), false);
    assert.equal(dsPlain.effectiveLayout("stacked"), "stacked");
    assert.equal(dsPlain.showWindowScale("stacked"), true);
    assert.equal(dsPlain.showWindowScale("side-by-side"), true);
    assert.equal(dsPlain.showWindowScale("hybrid"), false);
    assert.equal(dsPlain.showWindowScale("single"), false);
    assert.equal(dsPlain.showIntegerScale("stacked"), true);
    assert.equal(dsPlain.showIntegerScale("hybrid"), false);

    const dsWide = scale.displayScreenControls(false, true, false);
    assert.equal(dsWide.showLayout, false);
    assert.equal(dsWide.showPip("single"), false);
    assert.equal(dsWide.effectiveLayout("stacked"), "");
    assert.equal(dsWide.showWindowScale("stacked"), false);
    assert.equal(dsWide.showIntegerScale("stacked"), false);

    // 3DS widescreen uses the actual Single layout, including its PiP flag.
    const ctrWide = scale.displayScreenControls(true, true, false);
    assert.equal(ctrWide.showLayout, false);
    assert.equal(ctrWide.showPip("single"), true);
    assert.equal(ctrWide.showPip("stacked"), true, "widescreen overrides saved layout to Single and keeps the PiP flag");
    assert.equal(ctrWide.effectiveLayout("side-by-side"), "");
    const ctrPlain = scale.displayScreenControls(true, false, false);
    assert.equal(ctrPlain.showLayout, true);
    assert.equal(ctrPlain.showPip("single"), true);
    assert.equal(ctrPlain.showPip("hybrid"), false);
    assert.equal(ctrPlain.effectiveLayout("side-by-side"), "side-by-side");

    for (const ctr of [false, true]) {
      const second = scale.displayScreenControls(ctr, false, true);
      assert.equal(second.showLayout, false);
      assert.equal(second.showPip("single"), false);
      assert.equal(second.effectiveLayout("hybrid"), "");
      assert.equal(second.showWindowScale("stacked"), false);
      assert.equal(second.showIntegerScale("hybrid"), true);
      assert.equal(second.showIntegerScale("single"), true);
    }

    const settingsSrc = sources("pages/Settings.tsx", "pages/settings");
    assert.ok(settingsSrc.includes('<Opt k="secondWindow">{toggle("video.second_window")}</Opt>'), "the second window is a choice in the three games");
    for (const key of ["video.interface", "ui.pause_menu"]) {
      assert.ok(!settingsSrc.includes(`"${key}"`), `Settings must not show or write ${key}`);
    }
    for (const key of ["video.swap_screens", "video.filter", "video.hd_textures", "video.smooth_textures", "video.post_aa"]) {
      assert.ok(settingsSrc.includes(`"${key}"`), `${key} is a choice in the three games`);
    }
    assert.ok(settingsSrc.includes('displayScreenControls(ctr, wide, on("video.second_window"))'), "Settings.tsx must apply shared DS/3DS visibility rules");
    assert.ok(settingsSrc.includes("rendererApis(userAgent, ctr)"), "Settings.tsx must pass ctr to rendererApis so 3DS hides Direct3D 12");
    assert.ok(settingsSrc.includes('effectiveRendererApi(g["video.api"], ctr)'), "Settings.tsx must map legacy 3DS d3d12 to auto cleanly");
    assert.ok(settingsSrc.includes('t("settings.renderer.desc3ds")'), "Settings.tsx must show the 3DS renderer hint without Direct3D 12");
    assert.ok(settingsSrc.includes("hasGpuShaders(apiValue)"), "the GPU passes use an API offered on this device, including Metal");
  });

  test("all 6 locales declare Metal renderer choice, 3DS renderer hint without Direct3D 12, and mention Metal in renderer & anti-aliasing descriptions", () => {
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(cat.settings?.renderer?.choices?.metal, "Metal", `${loc}.json missing settings.renderer.choices.metal`);
      assert.ok(cat.settings?.renderer?.desc?.includes("Metal"), `${loc}.json settings.renderer.desc must mention Metal`);
      assert.ok(cat.settings?.renderer?.desc3ds?.includes("Vulkan"), `${loc}.json settings.renderer.desc3ds must mention Vulkan`);
      assert.ok(cat.settings?.renderer?.desc3ds?.includes("Metal"), `${loc}.json settings.renderer.desc3ds must mention Metal`);
      assert.equal(cat.settings?.renderer?.desc3ds?.includes("Direct3D 12"), false, `${loc}.json settings.renderer.desc3ds must not mention Direct3D 12`);
      assert.ok(cat.settings?.antialiasing?.needs?.includes("Metal"), `${loc}.json settings.antialiasing.needs must mention Metal`);
    }
  });

  test("IE3 3DS shortcuts are the DS games' and applyBinding handles shared righttrigger defaults cleanly", () => {
    // Every shortcut of the DS games, and the stylus (ie_config.cpp, kDefaultBindings).
    assert.deepEqual([...keys.actions3ds].sort(), [...keys.actions].sort());
    for (const a of ["rewind", "save_state", "turbo", "pause", "photo_mode", "goal_replay", "touch", "touch_tap"]) assert.ok(keys.actions3ds.includes(a), a);

    assert.equal(keys.defaults3ds.keyboard.fast_forward, "Tab");
    assert.equal(keys.defaults3ds.keyboard.fast_forward_toggle, "F2");
    assert.equal(keys.defaults3ds.gamepad.fast_forward, "righttrigger");
    assert.equal(keys.defaults3ds.gamepad.fast_forward_toggle, "");
    assert.equal(keys.defaults3ds.gamepad.ZR, "", "IE3 never reads ZL and ZR: the triggers rewind and fast forward");
    assert.equal(keys.defaults3ds.gamepad.rewind, "lefttrigger");
    assert.equal(keys.defaults3ds.gamepad.swap_screens, "");

    // All 6 locales provide action names and help sentences for fast_forward and fast_forward_toggle.
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const act of ["fast_forward", "fast_forward_toggle"]) {
        assert.equal(typeof cat.settings?.binder?.actions?.[act], "string", `${loc}.json missing binder action ${act}`);
        assert.equal(typeof cat.settings?.binder?.help?.[act], "string", `${loc}.json missing binder help ${act}`);
      }
    }

    // A player who put ZR on the same trigger: rebinding fast_forward leaves ZR intact.
    const pad3ds = { ...keys.defaults3ds.gamepad, ZR: "righttrigger", swap_screens: "rightstick", touch: "", touch_tap: "" };
    const r1 = keys.applyBinding(pad3ds, keys.actions3ds, "fast_forward", 0, "leftstick");
    assert.equal(r1.next.fast_forward, "leftstick");
    assert.equal(r1.next.ZR, "righttrigger");
    assert.deepEqual(r1.changed, ["fast_forward"]);
    assert.equal(r1.conflict, undefined);

    // Rebinding ZR on 3DS gamepad defaults leaves fast_forward intact.
    const r2 = keys.applyBinding(pad3ds, keys.actions3ds, "ZR", 0, "leftstick");
    assert.equal(r2.next.ZR, "leftstick");
    assert.equal(r2.next.fast_forward, "righttrigger");
    assert.deepEqual(r2.changed, ["ZR"]);
    assert.equal(r2.conflict, undefined);

    // Rebinding A (east) to righttrigger (shared by ZR & fast_forward) swaps east into ZR once
    // and clears fast_forward without duplicating east onto both actions.
    const r3 = keys.applyBinding(pad3ds, keys.actions3ds, "A", 0, "righttrigger");
    assert.equal(r3.next.A, "righttrigger");
    assert.equal(r3.next.ZR, "east");
    assert.equal(r3.next.fast_forward, "");
    assert.deepEqual(r3.conflict, { action: "ZR", swappedWith: "east" });

    // Rebinding fast_forward (righttrigger) onto rightstick (swap_screens) moves rightstick
    // without copying righttrigger (still bound to ZR) onto swap_screens.
    const r4 = keys.applyBinding(pad3ds, keys.actions3ds, "fast_forward", 0, "rightstick");
    assert.equal(r4.next.fast_forward, "rightstick");
    assert.equal(r4.next.swap_screens, "");
    assert.equal(r4.next.ZR, "righttrigger");
    assert.deepEqual(r4.conflict, { action: "swap_screens", swappedWith: null });

    // Normal swap between non-shared actions (A <-> B) still swaps cleanly.
    const r5 = keys.applyBinding(pad3ds, keys.actions3ds, "A", 0, "south");
    assert.equal(r5.next.A, "south");
    assert.equal(r5.next.B, "east");
    assert.deepEqual(r5.conflict, { action: "B", swappedWith: "east" });
  });

  test("GameThumb preserves DS pixelated icons and enables smooth 48x48 scaling for 3DS SMDH icons", () => {
    const artSrc = readFileSync(join(srcDir, "lib", "art.tsx"), "utf8");
    const cssSrc = readFileSync(join(srcDir, "styles", "menus.css"), "utf8");
    assert.match(artSrc, /game\.platform === "3ds"\s*\?\s*"dsicon icon3ds"\s*:\s*"dsicon"/);
    assert.match(cssSrc, /\.dsicon img\s*\{[^}]*object-fit:\s*cover;[^}]*image-rendering:\s*pixelated;/);
    assert.match(cssSrc, /\.dsicon\.icon3ds img\s*\{[^}]*image-rendering:\s*auto;/);
  });
});

// ---------- 15. Roadmap 5.3 Online PvP Hub (Live Matches, Seasonal Leaderboard & Personal History) ----------

describe("Online PvP Hub (5.3 leaderboard, live matches, personal history)", () => {
  test("career progress uses only recorded official scores and marks bounded streaks honestly", async () => {
    const { careerHistory, careerSeason } = await import("../src/lib/onlineCareer.ts");
    const m = (id, status, myScore, opponentScore) => ({ id, status, myScore, opponentScore, mode: "ranked" });
    const history = [m("a", "completed", 3, 1), m("b", "disputed", 9, 0), m("c", "completed", 2, 0),
      m("c", "completed", 2, 0), m("d", "completed", 1, 1), m("e", "cancelled", 4, 0), m("f", "completed", 0, 3)];
    const recap = careerHistory(history);
    assert.deepEqual(recap.record, { wins: 2, draws: 1, losses: 1 });
    assert.equal(recap.recorded, 4); assert.equal(recap.scored, 6); assert.equal(recap.conceded, 5);
    assert.deepEqual(recap.form.map(x => x.match.id), ["f", "d", "c", "a"]);
    assert.deepEqual(recap.streak, { outcome: "win", count: 2, atLeast: false });
    assert.deepEqual(careerHistory(history.slice(0, 3)).streak, { outcome: "win", count: 2, atLeast: true });
    assert.equal(careerHistory([m("x", "completed", null, 0), ...history]).streak, null);
    assert.equal(careerHistory([m("x", "completed", -1, 0), m("y", "completed", 2.5, 0), m("z", "completed", 101, 0)]).recorded, 0);
    assert.equal(careerHistory([]).recorded, 0);
    assert.equal(careerSeason({ season: 2, elo: 1000, wins: 0, draws: 0, losses: 0 }).winRate, null);
    assert.equal(careerSeason({ season: 2, elo: 1234, wins: 7, draws: 1, losses: 2 }).winRate, .7);
    assert.equal(careerSeason({ season: 2, elo: 1234, wins: -1, draws: 1, losses: 2 }), null);
    assert.equal(careerSeason(null), null);
    const profileSrc = sources("components/online/OnlineProfile.tsx", "components/online/OnlineHome.tsx");
    assert.equal((profileSrc.match(/rating=\{myMatches\?\.rating\}/g) ?? []).length, 2, "same real rating on both online pages");
  });

  test("matchRecord counts wins, draws and losses, and leaves out the matches without a result", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    const m = (status, myScore, opponentScore) => ({ status, myScore, opponentScore });
    assert.deepEqual(
      cloud.matchRecord([m("completed", 3, 1), m("completed", 0, 2), m("completed", 2, 2), m("active", null, null), m("cancelled", 1, 0)]),
      { wins: 1, draws: 1, losses: 1 },
    );
  });

  test("formatEloDelta, eloDeltaTone, formatMatchScore, matchOutcome, and matchStatusTone handle all edge cases", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    assert.equal(cloud.formatEloDelta(16), "+16");
    assert.equal(cloud.formatEloDelta(-16), "-16");
    assert.equal(cloud.formatEloDelta(0), "0");
    assert.equal(cloud.formatEloDelta(-0), "0");
    assert.equal(cloud.formatEloDelta(14.9), "+14");
    assert.equal(cloud.formatEloDelta(Number.NaN), "0");
    assert.equal(cloud.formatEloDelta(Number.POSITIVE_INFINITY), "0");

    assert.equal(cloud.eloDeltaTone(16), "ok");
    assert.equal(cloud.eloDeltaTone(-16), "err");
    assert.equal(cloud.eloDeltaTone(0), "");
    assert.equal(cloud.eloDeltaTone(Number.NaN), "");

    assert.equal(cloud.formatMatchScore(3, 1), "3 – 1");
    assert.equal(cloud.formatMatchScore(0, 0), "0 – 0");
    assert.equal(cloud.formatMatchScore(null, 1), "—");
    assert.equal(cloud.formatMatchScore(2, undefined), "—");
    assert.equal(cloud.formatMatchScore(Number.NaN, 0), "—");

    assert.equal(cloud.matchOutcome({ status: "completed", myScore: 3, opponentScore: 1 }), "win");
    assert.equal(cloud.matchOutcome({ status: "completed", myScore: 1, opponentScore: 2 }), "loss");
    assert.equal(cloud.matchOutcome({ status: "completed", myScore: 2, opponentScore: 2 }), "draw");
    assert.equal(cloud.matchOutcome({ status: "active", myScore: 1, opponentScore: 0 }), "pending");
    assert.equal(cloud.matchOutcome({ status: "disputed", myScore: 2, opponentScore: 2 }), "pending");
    assert.equal(cloud.matchOutcome({ status: "cancelled", myScore: null, opponentScore: null }), "pending");
    assert.equal(cloud.matchOutcome({ status: "completed", myScore: null, opponentScore: 1 }), "pending");

    assert.equal(cloud.matchStatusTone("active"), "ok");
    assert.equal(cloud.matchStatusTone("disputed"), "warn");
    assert.equal(cloud.matchStatusTone("cancelled"), "err");
    assert.equal(cloud.matchStatusTone("completed"), "");
    assert.equal(cloud.matchStatusTone("unknown"), "");

    // Re-exports in source.ts stay in sync with lib/cloud.ts.
    assert.equal(source.formatEloDelta, cloud.formatEloDelta);
    assert.equal(source.eloDeltaTone, cloud.eloDeltaTone);
    assert.equal(source.formatMatchScore, cloud.formatMatchScore);
    assert.equal(source.matchOutcome, cloud.matchOutcome);
    assert.equal(source.matchStatusTone, cloud.matchStatusTone);
    assert.equal(source.onlineLeaderboard, cloud.onlineLeaderboard);
    assert.equal(source.onlineMyMatches, cloud.onlineMyMatches);
    assert.equal(source.onlineLiveMatches, cloud.onlineLiveMatches);
  });

  test("onlineLeaderboard and onlineMyMatches pass exact IPC payloads and parse server DTOs", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "online_leaderboard") {
        return {
          season: args?.season ?? 1,
          entries: [
            {
              rank: 1,
              characterId: "char-fr",
              name: "Mark",
              cartridge: "YEEF",
              elo: 1248,
              wins: 14,
              losses: 3,
              draws: 2,
              updatedAt: "2026-12-17T08:00:00Z",
            },
          ],
        };
      }
      if (cmd === "online_my_matches") {
        return {
          rating: { season: 1, elo: 1032, wins: 4, losses: 2, draws: 1 },
          matches: [
            {
              id: "m-1",
              mode: "ranked",
              status: "completed",
              opponentCharacterId: "char-es",
              opponentName: "Axel",
              opponentCartridge: "YEES",
              myScore: 3,
              opponentScore: 1,
              eloDelta: 16,
              createdAt: "2026-12-17T07:50:00Z",
              finishedAt: "2026-12-17T07:58:00Z",
            },
          ],
        };
      }
      return null;
    });

    const lbDefault = await cloud.onlineLeaderboard();
    assert.equal(lbDefault.season, 1);
    assert.equal(lbDefault.entries[0].name, "Mark");
    const lbSeason3 = await cloud.onlineLeaderboard(3);
    assert.equal(lbSeason3.season, 3);
    const lbClamped = await cloud.onlineLeaderboard(0);
    assert.equal(lbClamped.season, 1);

    const mine = await cloud.onlineMyMatches();
    assert.equal(mine.rating.elo, 1032);
    assert.equal(mine.matches[0].opponentCartridge, "YEES");
    assert.equal(cloud.formatEloDelta(mine.matches[0].eloDelta), "+16");

    assert.deepEqual(
      harness.invokeCalls.map((c) => [c.cmd, c.args]),
      [
        ["online_leaderboard", { season: null }],
        ["online_leaderboard", { season: 3 }],
        ["online_leaderboard", { season: 1 }],
        ["online_my_matches", undefined],
      ],
    );
  });

  test("AccountCloud OnlineHub wires PvP Overview strictly gated behind status.configured with full 6-locale coverage", () => {
    const modalSrc = sources("components/online");

    assert.match(modalSrc, /if\s*\(!status\.configured\)\s*return;/);
    assert.match(modalSrc, /if\s*\(!status\.configured \|\| !status\.signedIn \|\| !section\)\s*return null;/);
    // The old standalone Matches page was unreachable. The reachable, folded
    // board on Multiplayer Home is the only caller; it never fetches on mount.
    const arenaSrc = sources("components/online/OnlineArena.tsx");
    const otherSrc = readdirSync(join(srcDir, "components/online")).filter(f => f !== "OnlineArena.tsx").map(f => sources(`components/online/${f}`)).join("\n");
    for (const fn of ["onlineLiveMatches(", "onlineLeaderboard("]) {
      assert.ok(arenaSrc.includes(fn), `${fn} has a reachable board`);
      assert.ok(!otherSrc.includes(fn), `${fn} must not fetch outside that board`);
    }
    assert.match(arenaSrc, /if \(!open\) return;/);
    assert.match(sources("components/online/OnlineHome.tsx"), /pvp && onlineGame === "ie1" && server\?\.enabled !== false/);
    assert.ok(modalSrc.includes("onlineMyMatches()"), "OnlineHub must fetch personal matches");
    assert.match(sources("lib/cloud.ts"), /selectOnlineCharacter[\s\S]*?await onlineChooseCharacter/);
    assert.ok(!modalSrc.includes("profile?.email"), "OnlineHub must never render player emails");
    assert.ok(!modalSrc.includes("profile?.id"), "OnlineHub must never render account IDs");

    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      const pvp = cat.online?.pvp;
      assert.ok(pvp, `${loc}.json missing online.pvp`);
      for (const key of ["title", "intro", "live", "ranks", "refresh", "ranked", "friendly", "spectators", "noLive", "noRanks", "season", "you", "updatedAt", "cached", "refreshing", "noCachedLive", "noCachedRanks"]) {
        assert.equal(typeof cat.multi?.arena?.[key], "string", `${loc}.json missing multi.arena.${key}`);
      }
      for (const o of ["win", "draw", "loss"]) assert.equal(typeof pvp.outcomes?.[o], "string", `${loc}.json missing online.pvp.outcomes.${o}`);
      for (const st of ["active", "completed", "disputed", "cancelled"]) {
        assert.equal(typeof pvp.statuses?.[st], "string", `${loc}.json missing online.pvp.statuses.${st}`);
      }
    }
  });
});

// ---------- 16. Roadmap 5.2 / 5.4 Online Social & Co-op Hub (Friends, Clubs, Trades, Co-op Milestones) ----------

describe("Online Social & Co-op Hub (5.2 friends, clubs, trades; 5.4 co-op milestones)", () => {
  test("friend rendezvous keeps the observed channel even on a matching recorded map, without guessing local presence", async () => {
    const { friendRendezvous } = await import("../src/lib/cloud.ts");
    const friend = { online: true, cartridge: "YEEP", mapId: 7, channelId: 2 };
    assert.deepEqual(friendRendezvous(friend, "YEEF", 7), { channel: 2, sameRecordedMap: true });
    assert.deepEqual(friendRendezvous({ ...friend, channelId: 1 }, "YEEF", 7), { channel: 1, sameRecordedMap: true });
    assert.deepEqual(friendRendezvous(friend, "YEEF", 9), { channel: 2, sameRecordedMap: false });
    assert.deepEqual(friendRendezvous(friend, "YEEF"), { channel: 2, sameRecordedMap: false });
    assert.deepEqual(friendRendezvous({ ...friend, channelId: null }, "YEEF", 7), { channel: null, sameRecordedMap: true });
    assert.deepEqual(friendRendezvous({ ...friend, online: false }, "YEEF", 7), { channel: null, sameRecordedMap: false });
    assert.deepEqual(friendRendezvous(friend, "BEEF", 7), { channel: null, sameRecordedMap: false });
    assert.deepEqual(friendRendezvous({ ...friend, cartridge: "AXGP" }, "AXGP", 7), { channel: null, sameRecordedMap: false });
    assert.deepEqual(friendRendezvous({ ...friend, cartridge: "BEBF" }, "BEEF", 7), { channel: 2, sameRecordedMap: true });
    for (const bad of [0, -1, 65536, 1.5, NaN, undefined, "2"]) {
      assert.deepEqual(friendRendezvous({ ...friend, channelId: bad }, "YEEF", 7), { channel: null, sameRecordedMap: true });
    }
    assert.deepEqual(friendRendezvous({ ...friend, mapId: 0 }, "YEEF", 0), { channel: 2, sameRecordedMap: false });
    const home = readFileSync(join(srcDir, "components/online/OnlineHome.tsx"), "utf8");
    const list = readFileSync(join(srcDir, "components/online/OnlineFriendsPage.tsx"), "utf8");
    assert.match(home, /friendRendezvous\(f, character.cartridge, character.mapId\)/);
    assert.match(home, /where.channel !== null[^\n]*\n\s*where.sameRecordedMap/);
    assert.doesNotMatch(home, /multi.home.samePlace/);
    assert.match(list, /channel=\{friendRendezvous\(f, cartridge\).channel\}/);
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n/locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.multi.home.sameRecordedMap, "string");
      assert.equal(cat.multi.home.samePlace, undefined);
    }
  });

  test("isValidOnlineId, sortOnlineFriends, validateClubName, validateClubTag, clubRoleTone, and summarizeTradeOffer handle edge cases", async () => {
    const cloud = await import("../src/lib/cloud.ts");

    // Path-ID validation mirrors Rust valid_path_id.
    assert.equal(cloud.isValidOnlineId("550e8400-e29b-41d4-a716-446655440000"), true);
    assert.equal(cloud.isValidOnlineId("  club_42  "), true);
    for (const bad of ["", "   ", "../evil", "a/b", "id?x=1", "a..b", "id#frag", "has space", "x".repeat(65)]) {
      assert.equal(cloud.isValidOnlineId(bad), false, `expected invalid ID: ${JSON.stringify(bad)}`);
    }

    // Online friends sort online-first, then case-insensitive alphabetically without mutating input.
    const rawFriends = [
      { id: "1", characterId: "c-3", name: "jude", cartridge: "YEEI", online: false, mapId: null, channelId: null, since: "" },
      { id: "2", characterId: "c-2", name: "Shawn", cartridge: "YEEP", online: true, mapId: 5, channelId: 1, since: "" },
      { id: "3", characterId: "c-1", name: "axel", cartridge: "YEES", online: true, mapId: 2, channelId: 1, since: "" },
      { id: "4", characterId: "c-4", name: "Byron", cartridge: "YEEF", online: false, mapId: null, channelId: null, since: "" },
    ];
    const sorted = cloud.sortOnlineFriends(rawFriends);
    assert.deepEqual(sorted.map((f) => f.name), ["axel", "Shawn", "Byron", "jude"]);
    assert.equal(rawFriends[0].name, "jude", "sortOnlineFriends must not mutate input");

    // Club name and tag validation.
    assert.deepEqual(cloud.validateClubName("  Raimon Eleven  "), { ok: true, name: "Raimon Eleven" });
    assert.deepEqual(cloud.validateClubName("ab"), { ok: false, code: "online.errors.badClubName" });
    assert.deepEqual(cloud.validateClubName("x".repeat(21)), { ok: false, code: "online.errors.badClubName" });
    assert.deepEqual(cloud.validateClubName("Bad\u0007Name"), { ok: false, code: "online.errors.badClubName" });

    assert.deepEqual(cloud.validateClubTag(" rmn "), { ok: true, tag: "RMN" });
    assert.deepEqual(cloud.validateClubTag("ie11"), { ok: true, tag: "IE11" });
    assert.deepEqual(cloud.validateClubTag("A"), { ok: false, code: "online.errors.badClubTag" });
    assert.deepEqual(cloud.validateClubTag("ABCDEF"), { ok: false, code: "online.errors.badClubTag" });
    assert.deepEqual(cloud.validateClubTag("RM!"), { ok: false, code: "online.errors.badClubTag" });

    assert.equal(cloud.clubRoleTone("leader"), "warn");
    assert.equal(cloud.clubRoleTone("officer"), "ok");
    assert.equal(cloud.clubRoleTone("member"), "");
    assert.equal(cloud.clubRoleTone("other"), "");

    assert.deepEqual(cloud.summarizeTradeOffer([]), { items: 0, totalQty: 0 });
    assert.deepEqual(cloud.summarizeTradeOffer(null), { items: 0, totalQty: 0 });
    assert.deepEqual(cloud.summarizeTradeOffer("invalid"), { items: 0, totalQty: 0 });
    assert.deepEqual(
      cloud.summarizeTradeOffer([
        { kind: 1, item_id: 42, qty: 2 },
        { kind: 2, item_id: 7, qty: 3 },
        { kind: 1, item_id: 9 },
      ]),
      { items: 3, totalQty: 6 },
    );

    // Re-exports in source.ts stay in sync with lib/cloud.ts.
    for (const sym of [
      "isValidOnlineId",
      "sortOnlineFriends",
      "validateClubName",
      "validateClubTag",
      "clubRoleTone",
      "summarizeTradeOffer",
      "onlineFriends",
      "onlineSendFriendRequest",
      "onlineAcceptFriendRequest",
      "onlineRemoveFriend",
      "onlineMyClub",
      "onlineCreateClub",
      "onlineJoinClub",
      "onlineLeaveClub",
      "onlineMyTrades",
      "onlineMyCoopMilestones",
    ]) {
      assert.equal(source[sym], cloud[sym], `source.ts must re-export ${sym}`);
    }
  });

  test("social & co-op IPC helpers validate inputs client-side, send exact payloads, and map errors", async () => {
    const cloud = await import("../src/lib/cloud.ts");
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "online_friends") {
        return {
          friends: [{ id: "fr-1", characterId: "char-es", name: "Axel", cartridge: "YEES", online: true, mapId: 12, channelId: 2, since: "2026-12-17T08:00:00Z" }],
          incomingRequests: [{ id: "fr-in-1", characterId: "char-en", name: "Nathan", cartridge: "YEEP", createdAt: "2026-12-17T08:01:00Z" }],
          outgoingRequests: [],
        };
      }
      if (cmd === "online_send_friend_request") {
        return { id: "fr-new", status: "pending", targetCharacterId: args?.targetCharacterId ?? "char-byron", targetName: args?.targetName ?? "Byron" };
      }
      if (cmd === "online_accept_friend_request") {
        return { id: args?.friendshipId, status: "accepted", friendCharacterId: "char-en" };
      }
      if (cmd === "online_remove_friend") return null;
      if (cmd === "online_my_club") {
        return {
          id: "club-1",
          name: "Raimon Eleven",
          tag: "RMN",
          leaderCharacterId: "char-fr",
          myRole: "leader",
          createdAt: "2026-12-16T12:00:00Z",
          members: [{ characterId: "char-fr", name: "Mark", cartridge: "YEEF", role: "leader", online: true, joinedAt: "2026-12-16T12:00:00Z" }],
        };
      }
      if (cmd === "online_create_club") {
        return { id: "club-1", name: args?.name, tag: args?.tag, leaderCharacterId: "char-fr", myRole: "leader", createdAt: null, members: [] };
      }
      if (cmd === "online_join_club") {
        return { clubId: args?.clubId, name: "Royal Academy", tag: "RYL", role: "member" };
      }
      if (cmd === "online_leave_club") {
        return { status: "disbanded", clubId: "club-1", newLeaderCharacterId: null };
      }
      if (cmd === "online_my_trades") {
        return [{ id: "tr-1", partnerCharacterId: "char-es", partnerName: "Axel", partnerCartridge: "YEES", given: [{ kind: 1, item_id: 42, qty: 2 }], received: [{ kind: 2, item_id: 7, qty: 1 }], completedAt: "2026-12-17T08:10:00Z" }];
      }
      if (cmd === "online_my_coop_milestones") {
        return [{ id: "ms-1", partyId: "party-1", chapter: 3, milestoneId: 102, leaderCharacterId: "char-fr", participantCount: 3, recordedAt: "2026-12-17T08:15:00Z" }];
      }
      return null;
    });

    // Client-side validation rejects invalid inputs BEFORE invoke().
    await assert.rejects(() => cloud.onlineSendFriendRequest({ targetName: "   " }), /online\.errors\.missingTarget/);
    await assert.rejects(() => cloud.onlineSendFriendRequest({ targetCharacterId: "../bad" }), /online\.errors\.badId/);
    await assert.rejects(() => cloud.onlineAcceptFriendRequest("../evil"), /online\.errors\.badId/);
    await assert.rejects(() => cloud.onlineRemoveFriend("a/b"), /online\.errors\.badId/);
    await assert.rejects(() => cloud.onlineCreateClub("ab", "RMN"), /online\.errors\.badClubName/);
    await assert.rejects(() => cloud.onlineCreateClub("Raimon", "A!"), /online\.errors\.badClubTag/);
    await assert.rejects(() => cloud.onlineJoinClub("club?x=1"), /online\.errors\.badId/);
    assert.equal(harness.invokeCalls.length, 0, "invalid inputs must never call invoke()");

    // Verify cloudErrorText translates new online.errors.* codes cleanly.
    const translated = cloud.cloudErrorText(
      new Error(JSON.stringify({ code: "online.errors.clubTagTaken", params: {}, message: "fallback" })),
      t,
    );
    assert.equal(translated, lookupEn("online.errors.clubTagTaken"));

    const fr = await cloud.onlineFriends();
    assert.equal(fr.friends[0].name, "Axel");
    const reqSent = await cloud.onlineSendFriendRequest({ targetName: "  Byron  " });
    assert.equal(reqSent.targetName, "Byron");
    const acc = await cloud.onlineAcceptFriendRequest(" fr-in-1 ");
    assert.equal(acc.status, "accepted");
    await cloud.onlineRemoveFriend(" fr-1 ");

    const club = await cloud.onlineMyClub();
    assert.equal(club?.tag, "RMN");
    const created = await cloud.onlineCreateClub("  Raimon Eleven  ", " rmn ");
    assert.equal(created.tag, "RMN");
    const joined = await cloud.onlineJoinClub(" club-42 ");
    assert.equal(joined.clubId, "club-42");
    const left = await cloud.onlineLeaveClub();
    assert.equal(left.status, "disbanded");

    const trades = await cloud.onlineMyTrades();
    assert.equal(trades.length, 1);
    assert.deepEqual(cloud.summarizeTradeOffer(trades[0].given), { items: 1, totalQty: 2 });

    const coop = await cloud.onlineMyCoopMilestones();
    assert.equal(coop.length, 1);
    assert.equal(coop[0].chapter, 3);
    assert.equal(coop[0].participantCount, 3);

    assert.deepEqual(
      harness.invokeCalls.map((c) => [c.cmd, c.args]),
      [
        ["online_friends", undefined],
        ["online_send_friend_request", { targetName: "Byron", targetCharacterId: null }],
        ["online_accept_friend_request", { friendshipId: "fr-in-1" }],
        ["online_remove_friend", { id: "fr-1" }],
        ["online_my_club", undefined],
        ["online_create_club", { name: "Raimon Eleven", tag: "RMN" }],
        ["online_join_club", { clubId: "club-42" }],
        ["online_leave_club", undefined],
        ["online_my_trades", undefined],
        ["online_my_coop_milestones", undefined],
      ],
    );
  });

  test("OnlineHub gates Social & Co-op hub behind status.configured & character, leaks zero private fields, and covers all 6 locales", () => {
    const modalSrc = sources("components/online");

    assert.match(modalSrc, /if\s*\(!status\.configured\)\s*return;/);
    assert.match(modalSrc, /if\s*\(!status\.configured \|\| !status\.signedIn \|\| !section\)\s*return null;/);
    // Friends is a page of the Multiplayer side: shown only once a character exists.
    assert.match(modalSrc, /character === null \|\| [\s\S]*<CreateCharacter[\s\S]*section === "friends" \? <OnlineFriendsPage[\s\S]*section === "club" \? <OnlineClubPage/);
    for (const fn of [
      "onlineFriends()",
      "onlineSendFriendRequest(",
      "onlineAcceptFriendRequest(",
      "onlineRemoveFriend(",
      "onlineMyTrades()",
      "onlineMyCoopMilestones()",
      "onlineCharacters()",
      "selectOnlineCharacter(",
      "onlineDeleteCharacter(",
      "onlineRestoreCharacter(",
      "onlineFindClubs(",
      "onlineCreateClub(",
      "onlineJoinClub(",
      "onlineLeaveClub()",
      "onlineSetClubRole(",
      "onlineKickClubMember(",
      "onlineBlocks()",
      "onlineUnblock(",
    ]) {
      assert.ok(modalSrc.includes(fn), `OnlineHub must wire ${fn}`);
    }
    assert.match(sources("lib/cloud.ts"), /selectOnlineCharacter[\s\S]*?await onlineChooseCharacter/);
    assert.ok(!modalSrc.includes("profile?.email"), "OnlineHub must never render player emails");
    assert.ok(!modalSrc.includes("profile?.id"), "OnlineHub must never render account IDs");
    // A blocked player's account id only names who to unblock: never a text of the page.
    assert.ok(!/>\s*\{[^}]*accountId[^}]*\}\s*</.test(modalSrc), "OnlineHub must never render account IDs");

    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const tab of ["online", "character", "friends", "club", "account"]) {
        assert.equal(typeof cat.multi?.tabs?.[tab], "string", `${loc}.json missing multi.tabs.${tab}`);
      }
      for (const role of ["leader", "officer", "member"]) {
        assert.equal(typeof cat.online?.social?.roles?.[role], "string", `${loc}.json missing online.social.roles.${role}`);
      }
      for (const errCode of [
        "badId",
        "missingTarget",
        "playerNotFound",
        "cannotFriendSelf",
        "blocked",
        "friendLimit",
        "friendshipExists",
        "friendNotFound",
        "badClubName",
        "badClubTag",
        "alreadyInClub",
        "clubNameTaken",
        "clubTagTaken",
        "clubFull",
        "clubNotFound",
        "notInClub",
      ]) {
        assert.equal(typeof cat.online?.errors?.[errCode], "string", `${loc}.json missing online.errors.${errCode}`);
      }
    }
  });
});

describe("IE3 3DS achievements (src/data/achievements.ts & locales)", () => {
  const ie3Ids = [
    "first_launch",
    "kickoff_story",
    "first_save",
    "first_4v4_win",
    "first_11v11_win",
    "chapter_02",
    "chapter_03",
    "chapter_04",
    "chapter_05",
    "chapter_06",
    "chapter_07",
    "chapter_08",
    "chapter_09",
    "chapter_10",
    "win_australia",
    "asia_champions",
    "win_england",
    "win_usa",
    "win_italy",
    "win_brazil",
    "story_finished",
    "level_25",
    "level_50",
    "level_99",
    "members_30",
    "members_50",
    "members_100",
    "widescreen_match",
    "second_window_pro",
    "speed_runner",
    "photographer",
    "benchmarker",
  ];

  test("rulesFor and achievementsFor handle IE3 3DS 32-achievement catalog alongside IE1 and IE2", () => {
    assert.equal(achievements.rulesFor("ie2").length, 23);
    assert.equal(achievements.rulesFor("ie1").length, 22);
    assert.deepEqual(achievements.rulesFor("ie3").map((r) => r.id), ie3Ids);

    // Before first launch (no save entry yet): all 32 IE3 achievements exist and are locked (0).
    const beforeLaunch = achievements.achievementsFor(undefined, "ie3");
    assert.equal(beforeLaunch.length, 32);
    assert.equal(achievements.unlockedCount(undefined, "ie3"), 0);
    assert.ok(beforeLaunch.every((a) => a.progress === 0));

    // Empty pre-allocated 3DS folder with achievements.json still unlocks runtime achievements only.
    const emptyFolder = source.toSave({
      id: "ie3ogre",
      modified: Date.UTC(2026, 11, 17, 12, 0, 0),
      playFrames: 0,
      chapter: 0,
      finished: false,
      level: 0,
      members: 0,
      player: "",
      team: "",
      code: "AXGP",
      empty: true,
      unlockedAchievements: ["first_launch", "photographer"],
    });
    assert.equal(emptyFolder.empty, true);
    assert.deepEqual(emptyFolder.unlockedAchievements, ["first_launch", "photographer"]);
    const afterLaunch = achievements.achievementsFor(emptyFolder, "ie3");
    assert.equal(achievements.unlockedCount(emptyFolder, "ie3"), 2);
    assert.equal(afterLaunch.find((a) => a.id === "first_launch")?.progress, 1);
    assert.equal(afterLaunch.find((a) => a.id === "photographer")?.progress, 1);
    assert.equal(afterLaunch.find((a) => a.id === "chapter_02")?.progress, 0);
    assert.equal(afterLaunch.find((a) => a.id === "benchmarker")?.progress, 0);

    // Active IE3 save forwards location and unlocks chapter/story rules from both save fields and unlockedAchievements.
    const active = source.toSave({
      id: "ie3ogre",
      modified: Date.UTC(2026, 11, 18, 11, 0, 0),
      playFrames: 2_682_000,
      chapter: 4,
      finished: false,
      level: 28,
      members: 22,
      player: "Mark",
      team: "Inazuma Japan",
      location: "Mark’s Street",
      code: "AXGP",
      unlockedAchievements: ["first_launch", "kickoff_story", "first_save", "first_4v4_win", "first_11v11_win"],
    });
    assert.equal(active.location, "Mark’s Street");
    assert.equal(active.playMinutes, 745);
    const activeAch = achievements.achievementsFor(active, "ie3");
    assert.equal(achievements.unlockedCount(active, "ie3"), 10); // 5 unlocked + chapters 2..4 + Australia + level 25
    assert.equal(activeAch.find((a) => a.id === "chapter_04")?.progress, 1);
    assert.equal(activeAch.find((a) => a.id === "chapter_05")?.progress, 0);
    assert.equal(activeAch.find((a) => a.id === "asia_champions")?.progress, 0);
    assert.equal(activeAch.find((a) => a.id === "level_50")?.progress, 28 / 50);
    assert.equal(activeAch.find((a) => a.id === "story_finished")?.progress, 0);

    // Finished story unlocks chapters 2..10 and story_finished even without unlockedAchievements listing them.
    const finished = source.toSave({
      id: "ie3ogre",
      modified: Date.UTC(2026, 11, 18, 12, 0, 0),
      playFrames: 3_600_000,
      chapter: 10,
      finished: true,
      level: 60,
      members: 40,
      player: "Mark",
      team: "Inazuma Japan",
      code: "AXGP",
      unlockedAchievements: ["first_save"],
    });
    assert.equal(achievements.unlockedCount(finished, "ie3"), 20); // first_save + ch 2..10 + 6 story matches + story_finished + levels 25, 50 + 30 players
    assert.equal(achievements.achievementsFor(finished, "ie3").find((a) => a.id === "story_finished")?.progress, 1);
  });

  test("all 32 IE3 3DS achievements have localized name and desc in all 8 locales", () => {
    for (const loc of ["en", "fr", "it", "ja", "es", "de", "pl", "pt-BR"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(cat.achievements?.ie3Note, undefined, `${loc}.json should remove obsolete achievements.ie3Note`);
      assert.ok(cat.achievements?.list?.chapter?.name && cat.achievements?.list?.chapter?.desc, `${loc}.json missing shared chapter template`);
      for (const id of ie3Ids) {
        if (/^(chapter|level|members)_\d+$/.test(id)) continue; // resolved via achievements.list.*.{name,desc}
        const entry = cat.achievements?.ie3?.[id];
        assert.ok(entry && typeof entry.name === "string" && entry.name.trim().length > 0, `${loc}.json missing achievements.ie3.${id}.name`);
        assert.ok(entry && typeof entry.desc === "string" && entry.desc.trim().length > 0, `${loc}.json missing achievements.ie3.${id}.desc`);
      }
    }
  });
});

// ---------- 18. Cartridge UX, original + translated titles, strict Fire/Ice switching, YEEJ preview & dual-name search ----------

describe("cartridge UX, title rule, strict Fire/Ice switching, YEEJ preview & Ctrl K dual-name search", () => {
  const makeT = (loc) => {
    const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
    return (key, params = {}) => {
      let cur = cat;
      for (const p of key.split(".")) {
        if (!cur || typeof cur !== "object") { cur = undefined; break; }
        cur = cur[p];
      }
      if (typeof cur !== "string") return params.defaultValue !== undefined ? String(params.defaultValue) : key;
      return cur.replace(/\{\{\s*(\w+)\s*\}\}/g, (_, k) => (k in params ? String(params[k]) : `{{${k}}}`));
    };
  };

  test("switchTo strictly preserves Fire/Ice and 3DS editions and never silently flips halves across regions", async () => {
    const mock = await import("../src/data/mock.ts");
    // Player owns Fire FR (BEEF), Ice FR (BEBF), and ONLY Fire EU (BEEP) — Ice EU (BEBP) is NOT added.
    const partial = mock.games.map((g) => ({
      ...g,
      ready: ["BEEF", "BEBF", "BEEP", "BEES", "AXGP", "AXBZ"].includes(g.id),
      current: g.id === "BEBF", // currently on Ice FR (Tempête de Glace)
    }));

    // On Ice FR: clicking EU (which only has Fire EU ready) MUST return undefined — NEVER flip to Fire EU!
    assert.equal(cartridges.switchTo(partial, "ie2", "EU"), undefined);
    // Same for ES (which only has Fire ES ready): MUST return undefined!
    assert.equal(cartridges.switchTo(partial, "ie2", "ES"), undefined);
    // Explicit non-strict fallback remains opt-in.
    assert.equal(cartridges.switchTo(partial, "ie2", "EU", { strictEdition: false })?.id, "BEEP");

    // On Fire FR: EU and ES BOTH have Fire ready, so switching lands strictly on Fire EU / Fire ES.
    const onFireFr = partial.map((g) => ({ ...g, current: g.id === "BEEF" }));
    assert.equal(cartridges.switchTo(onFireFr, "ie2", "EU")?.id, "BEEP");
    assert.equal(cartridges.switchTo(onFireFr, "ie2", "ES")?.id, "BEES");

    // Vice versa: when EU only owns Ice EU (BEBP), switching from Fire FR to EU MUST return undefined!
    const onlyIceEu = mock.games.map((g) => ({
      ...g,
      ready: ["BEEF", "BEBF", "BEBP"].includes(g.id),
      current: g.id === "BEEF",
    }));
    assert.equal(cartridges.switchTo(onlyIceEu, "ie2", "EU"), undefined);
    const onIceFr = onlyIceEu.map((g) => ({ ...g, current: g.id === "BEBF" }));
    assert.equal(cartridges.switchTo(onIceFr, "ie2", "EU")?.id, "BEBP");

    // When all 4 (Fire FR, Ice FR, Fire EU, Ice EU) are ready, Fire stays Fire and Ice stays Ice.
    const allFour = mock.games.map((g) => ({
      ...g,
      ready: ["BEEF", "BEBF", "BEEP", "BEBP"].includes(g.id),
      current: g.id === "BEEP",
    }));
    assert.equal(cartridges.switchTo(allFour, "ie2", "FR")?.id, "BEEF");
    const onIceEu = allFour.map((g) => ({ ...g, current: g.id === "BEBP" }));
    assert.equal(cartridges.switchTo(onIceEu, "ie2", "FR")?.id, "BEBF");

    // 3DS: on Team Ogre Attacks! (AXGP), EU:en,es,it only has Bomb Blast (AXBZ) ready -> MUST NOT flip to Bomb!
    const onOgre = partial.map((g) => ({ ...g, current: g.id === "AXGP" }));
    assert.equal(cartridges.switchTo(onOgre, "ie3", "EU:en,es,it"), undefined);

    // hasEditionInRegion matches strict switching exactly for Home disabled buttons.
    const ie2Regs = cartridges.regionsOf(partial, "ie2");
    const euReg = ie2Regs.find((r) => r.key === "EU");
    assert.equal(cartridges.hasEditionInRegion(euReg, "fire"), true);
    assert.equal(cartridges.hasEditionInRegion(euReg, "ice"), false);
    assert.equal(cartridges.regionOfGame(partial, "ie2", "BEBF"), "FR");
    assert.equal(cartridges.regionOfGame(partial, "ie1", "BEBF"), null);
  });

  test("cartridgeTitle keeps original cartridge title in all 6 UI languages and cartridgeSubtitle hides duplicates", async () => {
    const mock = await import("../src/data/mock.ts");
    const byId = (id) => mock.games.find((g) => g.id === id);
    const translators = Object.fromEntries(["en", "fr", "it", "ja", "es", "de"].map((l) => [l, makeT(l)]));

    // Original cartridge titles are invariant across all 6 UI languages.
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const tr = translators[loc];
      assert.equal(cartridges.cartridgeTitle(byId("BEEF"), "short", tr), "Tempête de Feu");
      assert.equal(cartridges.cartridgeTitle(byId("BEEF"), "full", tr), "Inazuma Eleven 2 - Tempête de Feu");
      assert.equal(cartridges.cartridgeTitle(byId("BEEP"), "short", tr), "Firestorm");
      assert.equal(cartridges.cartridgeTitle(byId("BEEP"), "full", tr), "Inazuma Eleven 2: Firestorm");
      assert.equal(cartridges.cartridgeTitle(byId("BEEI"), "short", tr), "Tempesta di Fuoco");
      assert.equal(cartridges.cartridgeTitle(byId("BEES"), "short", tr), "Tormenta de Fuego");
      assert.equal(cartridges.cartridgeTitle(byId("BEBS"), "short", tr), "Ventisca Eterna");
      assert.equal(cartridges.cartridgeTitle(byId("BEBI"), "short", tr), "Bufera di Neve");
      assert.equal(cartridges.cartridgeTitle(byId("YEEJ"), "short", tr), "イナズマイレブン");
      assert.equal(cartridges.cartridgeTitle(byId("AXGP"), "short", tr), "Team Ogre Attacks!");
      assert.equal(cartridges.cartridgeTitle(byId("AXGP"), "full", tr), "Inazuma Eleven 3: Team Ogre Attacks!");
      // The name shown is the launcher's language's, the same for every region.
      assert.equal(source.gameName(tr, byId("BEEF")), source.gameName(tr, byId("BEEP")));
    }

    // French UI subtitles: shown when different, hidden (null) when identical.
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("BEEP")), "Tempête de Feu");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("BEBP")), "Tempête de Glace");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("BEEF")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("BEBF")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("YEEF")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("YEEP")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("YEEJ")), "Inazuma Eleven");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("AXGP")), "Les Ogres attaquent !");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("AXBP")), "Feu Explosif");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, byId("AXSP")), "Foudre Céleste");

    // English UI subtitles.
    assert.equal(cartridges.cartridgeSubtitle(translators.en, byId("BEEF")), "Firestorm");
    assert.equal(cartridges.cartridgeSubtitle(translators.en, byId("BEEP")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.en, byId("AXGP")), null);

    // Japanese, Italian, Spanish, and German UI subtitles.
    assert.equal(cartridges.cartridgeSubtitle(translators.ja, byId("BEEF")), "ファイア");
    assert.equal(cartridges.cartridgeSubtitle(translators.ja, byId("BEBF")), "ブリザード");
    assert.equal(cartridges.cartridgeSubtitle(translators.ja, byId("YEEJ")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.ja, byId("YEEF")), "イナズマイレブン");
    assert.equal(cartridges.cartridgeSubtitle(translators.ja, byId("AXGP")), "ジ・オーガ");
    assert.equal(cartridges.cartridgeSubtitle(translators.it, byId("BEEI")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.it, byId("BEEP")), "Tempesta di Fuoco");
    assert.equal(cartridges.cartridgeSubtitle(translators.es, byId("BEES")), null);
    assert.equal(cartridges.cartridgeSubtitle(translators.es, byId("BEBF")), "Ventisca Eterna");
    assert.equal(cartridges.cartridgeSubtitle(translators.de, byId("BEEF")), "Feuersturm");
    assert.equal(cartridges.cartridgeSubtitle(translators.de, byId("AXBP")), "Explosion");

    // Future kit cartridge fallback uses cartridge title cleanly.
    const futureDe = { id: "BEED", nameKey: "games.fireDe", game: "ie2", region: "DE", title: "Inazuma Eleven 2: Feuersturm" };
    assert.equal(cartridges.cartridgeTitle(futureDe, "short", translators.fr), "Feuersturm");
    assert.equal(cartridges.cartridgeTitle(futureDe, "full", translators.fr), "Inazuma Eleven 2: Feuersturm");
    assert.equal(cartridges.cartridgeSubtitle(translators.fr, futureDe), "Tempête de Feu");
    assert.equal(cartridges.cartridgeSubtitle(translators.de, futureDe), null);
  });

  test("Ctrl K search matches BOTH original cartridge title and UI-translated edition name", async () => {
    const mock = await import("../src/data/mock.ts");
    const buildItems = (loc) => {
      const tr = makeT(loc);
      return mock.games.map((v) => ({
        id: `game:${v.id}`,
        group: tr("search.groups.games"),
        label: [cartridges.cartridgeTitle(v, "short", tr), v.region, format.cartridgeLanguages(v.languages)].filter(Boolean).join(" · "),
        hint: [cartridges.cartridgeSubtitle(tr, v), cartridges.cartridgeTitle(v, "full", tr), tr(`regions.${v.region}`), v.id].filter(Boolean).join(" · "),
        keywords: cartridges.cartridgeSearchText(tr, v, format.cartridgeLanguages(v.languages)),
      }));
    };

    // French UI: searching "Tempête de Feu" finds BOTH BEEF (original) AND BEEP (translated edition name)!
    const frItems = buildItems("fr");
    const byFrTranslated = search.filterItems(frItems, "Tempête de Feu").map((i) => i.id);
    assert.ok(byFrTranslated.includes("game:BEEF"));
    assert.ok(byFrTranslated.includes("game:BEEP"));
    assert.ok(byFrTranslated.includes("game:BEES"));
    assert.ok(byFrTranslated.includes("game:BEEI"));
    assert.ok(!byFrTranslated.includes("game:BEBP"));

    // French UI: searching "Firestorm" finds BEEP by its original cartridge title.
    const byOriginalEn = search.filterItems(frItems, "Firestorm").map((i) => i.id);
    assert.ok(byOriginalEn.includes("game:BEEP"));

    // French UI: searching "Les Ogres" finds AXGP/AXGZ even though their original title is "Team Ogre Attacks!".
    const byFrOgre = search.filterItems(frItems, "Les Ogres").map((i) => i.id);
    assert.ok(byFrOgre.includes("game:AXGP"));
    assert.ok(byFrOgre.includes("game:AXGZ"));
    const byOrigOgre = search.filterItems(frItems, "Team Ogre").map((i) => i.id);
    assert.ok(byOrigOgre.includes("game:AXGP"));

    // Japanese UI: searching "ファイア" finds French BEEF; searching "Tempete" (accent-folded) also finds BEEF.
    const jaItems = buildItems("ja");
    assert.ok(search.filterItems(jaItems, "ファイア").some((i) => i.id === "game:BEEF"));
    assert.ok(search.filterItems(jaItems, "Tempete").some((i) => i.id === "game:BEEF"));
    // French UI: searching "Inazuma Eleven" AND "イナズマイレブン" both find YEEJ.
    assert.ok(search.filterItems(frItems, "Inazuma Eleven").some((i) => i.id === "game:YEEJ"));
    assert.ok(search.filterItems(frItems, "イナズマイレブン").some((i) => i.id === "game:YEEJ"));
  });

  test("Decision Q2=B: YEEJ alone is marked Preview: European IE1, IE2 and the IE3 3DS editions are not", async () => {
    const mock = await import("../src/data/mock.ts");
    for (const id of ["YEEJ"]) {
      assert.equal(cartridges.isPreview(mock.games.find((g) => g.id === id)), true, `${id} must be marked Preview`);
    }
    for (const id of ["YEEF", "YEEP", "YEEI", "YEES", "BEEF", "BEBF", "BEEP", "BEBP", "AXGP", "AXGZ", "AXBP", "AXBZ", "AXSP", "AXSZ"]) {
      assert.equal(cartridges.isPreview(mock.games.find((g) => g.id === id)), false, `${id} must not be marked Preview`);
    }
    const expectedPreview = { en: "Preview", fr: "Aperçu", it: "Anteprima", ja: "プレビュー", es: "Vista previa", de: "Vorschau" };
    for (const [loc, label] of Object.entries(expectedPreview)) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(cat.games.preview, label, `${loc}.json games.preview mismatch`);
      assert.equal(typeof cat.games.previewHint, "string");
      assert.ok(cat.games.previewHint.length > 0);
    }
  });

  test("Decision of 2026-12-19: IE3 without a 3DS kit is Coming soon, with Play shown but disabled", async () => {
    const mock = await import("../src/data/mock.ts");
    const ogre = mock.games.find((g) => g.id === "AXGP");
    // A kit is there (developers: IE_3DS_KIT_DIR or <local>/kit-3ds): as before.
    assert.equal(cartridges.isComingSoon({ ...ogre, playable: true }), false);
    assert.equal(cartridges.isComingSoon({ ...ogre, playable: undefined }), false);
    // No 3DS kit (launcher 0.1.33): every European edition is coming soon.
    for (const g of mock.games.filter((v) => v.platform === "3ds")) {
      assert.equal(cartridges.isComingSoon({ ...g, playable: false }), true, `${g.id} must be Coming soon without a kit`);
    }
    // A DS cartridge waiting for its kit keeps the generic state.
    assert.equal(cartridges.isComingSoon({ ...mock.games.find((g) => g.id === "YEEJ"), playable: false }), false);

    const prepSrc = readFileSync(join(srcDir, "components", "Preparation.tsx"), "utf8");
    const menusSrc = readFileSync(join(srcDir, "components", "GameMenu.tsx"), "utf8");
    const uiSrc = readFileSync(join(srcDir, "components", "ui.tsx"), "utf8");
    assert.ok(prepSrc.includes("isComingSoon(game)") && prepSrc.includes("prep.comingSoonText") && /<Act [^>]*disabled/.test(prepSrc),
      "Preparation must show the Coming soon screen with a disabled (not hidden) Play button");
    // The kit is published: no more "Coming soon", the page offers its download.
    assert.equal(cartridges.showsComingSoon({ ...ogre, playable: false }), true);
    assert.equal(cartridges.showsComingSoon({ ...ogre, playable: false, kitPublished: true }), false);
    assert.ok(menusSrc.includes("games.comingSoon"), "GameMenu must tag IE3 Coming soon");
    assert.ok(uiSrc.includes("disabled={busy || disabled}"), "Act must accept disabled");

    const expected = {
      en: "Inazuma Eleven 3 arrives in its own release soon. Your cartridge is recognised.",
      fr: "Inazuma Eleven 3 arrive bientôt dans sa propre version. Ta cartouche est reconnue.",
    };
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const v of [cat.games.comingSoon, cat.games.comingSoonHint, cat.prep.comingSoonText]) {
        assert.equal(typeof v, "string", `${loc}.json coming soon key missing`);
        assert.ok(v.length > 0);
      }
      if (expected[loc]) assert.equal(cat.prep.comingSoonText, expected[loc]);
    }
  });

  test("regionStatus computes exact per-edition completion states so partial regions never appear fully Added", async () => {
    const mock = await import("../src/data/mock.ts");
    const sample = mock.games.map((g) => ({
      ...g,
      ready: ["BEEF", "BEBF", "BEEP", "AXGP", "AXBP", "YEEF"].includes(g.id),
    }));
    const ie2 = Object.fromEntries(cartridges.regionsOf(sample, "ie2").map((r) => [r.key, cartridges.regionStatus(r)]));
    assert.equal(ie2.FR.state, "full");
    assert.equal(ie2.FR.ownedCount, 2);
    assert.equal(ie2.FR.totalCount, 2);
    assert.equal(ie2.EU.state, "partial");
    assert.equal(ie2.EU.ownedCount, 1);
    assert.equal(ie2.EU.totalCount, 2);
    assert.equal(ie2.ES.state, "none");
    assert.equal(ie2.ES.ownedCount, 0);

    const ie3 = Object.fromEntries(cartridges.regionsOf(sample, "ie3").map((r) => [r.key, cartridges.regionStatus(r)]));
    assert.equal(ie3["EU:en,fr,de"].state, "partial");
    assert.equal(ie3["EU:en,fr,de"].ownedCount, 2);
    assert.equal(ie3["EU:en,fr,de"].totalCount, 3);
    assert.equal(ie3["EU:en,es,it"].state, "none");

    const unsupported = cartridges.regionStatus({
      key: "KR", region: "KR", languages: ["ko"], supported: false, owned: false,
      versions: [{ id: "YEEK", nameKey: "games.ie1Kr", game: "ie1", region: "KR", art: "a12", ready: false, supported: false }],
    });
    assert.equal(unsupported.state, "unsupported");
  });

  test("the game menu groups the cartridges by edition and names each by its languages", async () => {
    const mock = await import("../src/data/mock.ts");
    const mine = (...ids) => mock.games.map((g) => ({ ...g, ready: ids.includes(g.id), current: g.id === ids[0] }));
    const ids = (list) => list.map((e) => e.map((g) => g.id).join("+"));
    const games = mine("BEEP", "BEBF", "BEBP", "BEEF", "AXGP", "AXGZ", "AXSP");
    assert.deepEqual(ids(cartridges.editionsOf(games, "ie2")), ["BEEF+BEEP", "BEBF+BEBP"]);
    assert.deepEqual(ids(cartridges.editionsOf(games, "ie3")), ["AXGP+AXGZ", "AXSP"]);
    assert.deepEqual(ids(cartridges.editionsOf(games, "ie1")), []);
    const [, ice] = cartridges.editionsOf(games, "ie2");
    const by = (id) => games.find((g) => g.id === id);
    // The language of the cartridge played, before the launcher's.
    assert.equal(cartridges.versionOfEdition(ice, by("BEEP"), by("BEEP"), "fr").id, "BEBP");
    assert.equal(cartridges.versionOfEdition(ice, by("BEBF"), by("BEEP"), "en").id, "BEBF", "the one last used first");
    assert.equal(cartridges.versionOfEdition(ice, undefined, undefined, "en").id, "BEBP");
    assert.equal(cartridges.cartridgeLabel(by("BEBF"), ice), "FR");
    assert.equal(cartridges.cartridgeLabel(by("AXGP")), "EN · FR · DE");
    const twins = [{ id: "A", region: "EU", languages: ["en"] }, { id: "B", region: "US", languages: ["en"] }];
    assert.equal(cartridges.cartridgeLabel(twins[1], twins), "EN (US)");
  });

  test("a version not prepared starts by itself once per version, and « Try again » only follows an error", () => {
    const prep = readFileSync(join(srcDir, "components", "Preparation.tsx"), "utf8");
    assert.ok(prep.includes("auto.current === shown || busy || error) return;"));
    assert.match(prep, /readiness\(\)\.then\(\(now\) => \{ if \(alive && now === "needsBuild"\)/, "asked again: the state shown may be another version's");
    assert.ok(prep.includes('t(error ? "prep.retry" : "prep.start")'));
  });

  test("UI components wire local browse tabs, original/subtitle titles, YEEJ preview, and per-edition Compatible", () => {
    const menusSrc = readFileSync(join(srcDir, "components", "GameMenu.tsx"), "utf8");
    const gameButtonSrc = readFileSync(join(srcDir, "components", "GameButton.tsx"), "utf8");
    const homeSrc = readFileSync(join(srcDir, "pages", "Home.tsx"), "utf8");
    const savesSrc = readFileSync(join(srcDir, "pages", "Saves.tsx"), "utf8");
    const cartSrc = readFileSync(join(srcDir, "components", "Cartridges.tsx"), "utf8");

    assert.match(menusSrc, /versions\.map\(\(g\) =>[\s\S]*?onPick\(g\.id\)[\s\S]*?cartridgeLabel\(g, versions\)/, "GameMenu lists each version once, by its language");
    assert.ok(menusSrc.includes("isPreview"), "GameMenu must render YEEJ Preview pill");
    assert.ok(gameButtonSrc.includes("editionName(") && gameButtonSrc.includes("cartridgeLabel(") && gameButtonSrc.includes("isPreview("), "GameButton must apply title rule and Preview pill");
    assert.ok(homeSrc.includes("isPreview("), "Home must show Preview pill");
    assert.ok(!savesSrc.includes("isPreview("), "the title bar names the cartridge on every page: Saves does not repeat it");
    assert.ok(cartSrc.includes("regionStatus(") && cartSrc.includes("compat-ed"), "Compatible must render per-edition pills and exact ratios");
  });
});


// ---------- 19. Choosing a cartridge: the version chosen is always the one shown and played ----------

describe("cartridge switching: Feu FR → Glace → Feu FR always lands on the version chosen", () => {
  // The owner's set (bug report of 2026-12-18): Tempête de Feu FR, Tempête de Glace FR and
  // Ventisca Eterna ES (Blizzard Spain) — no Spanish Fire cartridge.
  const ownerSet = async (current = "BEEF", owned = ["BEEF", "BEBF", "BEBS"]) => {
    const mock = await import("../src/data/mock.ts");
    return mock.games.map((g) => ({ ...g, ready: owned.includes(g.id), current: g.id === current }));
  };

  /** A Rust side like the real one: `set_version` answers at once, `versions` reads the version
   *  played when it runs and answers only when the test releases it (a slow disk). */
  const backend = (games) => {
    const io = { rust: games.find((g) => g.current)?.id, shown: games, reads: [], sets: [] };
    io.picker = cartridges.versionPicker({
      load: () => {
        const snapshot = cartridges.markCurrent(games, io.rust);
        return new Promise((resolve) => io.reads.push(() => resolve(snapshot)));
      },
      set: (id) => { io.sets.push(id); io.rust = id; return Promise.resolve(); },
      show: (update) => { io.shown = update(io.shown); },
    });
    io.current = () => io.shown.find((g) => g.current);
    /** What App.pickGame does: choose, then (versionChanged) read the versions again. */
    io.pick = async (id) => {
      const chosen = io.picker.choose(id);
      if (!chosen) return null;
      const latest = await chosen;
      void io.picker.reload();
      return latest;
    };
    io.release = async (i) => { io.reads[i](); await new Promise((r) => setTimeout(r, 0)); };
    return io;
  };

  /** The label a version shows: original title, region and cartridge language. */
  const label = (g) => [cartridges.cartridgeTitle(g, "short"), g.region, (g.languages ?? []).join("/")].join(" · ");

  test("(a) Feu FR → Glace FR → Feu FR with slow version reads, in any answer order", async () => {
    for (const order of [[0, 1, 2], [2, 1, 0], [1, 2, 0], [0, 2, 1]]) {
      const io = backend(await ownerSet());
      // First read at startup (no choice yet): BEEF.
      const boot = io.picker.reload();
      await io.release(0); await boot;
      io.reads.length = 0;
      assert.equal(label(io.current()), "Tempête de Feu · FR · fr");

      assert.equal(await io.pick("BEBF"), true);
      assert.equal(label(io.current()), "Tempête de Glace · FR · fr", "Glace shows at once, before the slow read");
      // The menu opened again before the read answered: Feu must still be choosable (was a no-op).
      assert.equal(await io.pick("BEEF"), true);
      assert.equal(label(io.current()), "Tempête de Feu · FR · fr");
      // A third, idle read (art-ready event) while the others are pending.
      void io.picker.reload();
      for (const i of order) await io.release(i);
      assert.equal(io.rust, "BEEF", `Rust side plays Feu (order ${order})`);
      assert.equal(io.current().id, "BEEF", `Feu is shown after every read answered (order ${order})`);
      assert.deepEqual(io.sets, ["BEBF", "BEEF"]);
    }
  });

  test("(a') a stale read started before a choice never puts the previous version back", async () => {
    const io = backend(await ownerSet());
    void io.picker.reload();            // read #0 starts while Feu is played
    await io.pick("BEBF");              // read #1 (Glace)
    await io.pick("BEEF");              // read #2 (Feu)
    await io.release(1);                // Glace answers after Feu was chosen
    assert.equal(io.current().id, "BEEF");
    await io.release(0);
    assert.equal(io.current().id, "BEEF");
    await io.release(2);
    assert.equal(io.current().id, "BEEF");
    // Choosing the version shown again does nothing (no Rust call).
    assert.equal(io.picker.choose("BEEF"), null);
    assert.deepEqual(io.sets, ["BEBF", "BEEF"]);
  });

  test("(b) Feu FR → Glace ES → Feu FR: Spain has no Fire, nothing ever falls back to Glace", async () => {
    const io = backend(await ownerSet());
    await io.pick("BEBS");
    assert.equal(label(io.current()), "Ventisca Eterna · ES · es");
    // The game menu opens on the region of the version played (ES), marked with the dot.
    assert.equal(cartridges.regionInUse(io.shown, "ie2"), "ES");
    assert.equal(cartridges.regionOfGame(io.shown, "ie2", io.current().id), "ES");
    // Its FR tab shows Feu FR and Glace FR; Feu FR is the one picked.
    const fireFr = cartridges.versionIn(io.shown, "ie2", "FR", "fire");
    assert.equal(fireFr.id, "BEEF");
    assert.equal(cartridges.versionIn(io.shown, "ie2", "FR", "ice").id, "BEBF");
    await io.pick(fireFr.id);
    for (let i = 0; i < io.reads.length; i++) await io.release(i);
    assert.equal(label(io.current()), "Tempête de Feu · FR · fr");
    assert.equal(io.rust, "BEEF");
    // The ES tab of the menu shows Tormenta de Fuego as "to add" (not owned), never Glace.
    const fireEs = cartridges.versionIn(io.shown, "ie2", "ES", "fire");
    assert.equal(fireEs.id, "BEES");
    assert.equal(fireEs.ready, false);
  });

  test("(c) region switches keep the edition: Feu FR → ES is refused, never Glace ES", async () => {
    const games = await ownerSet("BEEF");
    // Home's region switch (strict edition): Spain has no Fire.
    assert.equal(cartridges.switchTo(games, "ie2", "ES"), undefined);
    const esRegion = cartridges.ownedRegions(games, "ie2").find((r) => r.key === "ES");
    assert.equal(cartridges.hasEditionInRegion(esRegion, "fire"), false, "ES button disabled on Feu");
    assert.equal(cartridges.hasEditionInRegion(esRegion, "ice"), true);
    // From Glace FR, ES lands on Ventisca Eterna; from Glace ES, FR lands on Glace FR (the edition kept).
    assert.equal(cartridges.switchTo(cartridges.markCurrent(games, "BEBF"), "ie2", "ES")?.id, "BEBS");
    assert.equal(cartridges.switchTo(cartridges.markCurrent(games, "BEBS"), "ie2", "FR")?.id, "BEBF");
  });

  test("(d) Ctrl K, the game menu and keyboard/gamepad all go through the same picker", () => {
    const appSrc = sources("App.tsx", "app");
    assert.ok(appSrc.includes("versionPicker({ load: loadGames, set: setGame, show: setGames, onState: setInventory })"));
    assert.ok(appSrc.includes("picker.choose(id)"), "pickGame chooses through the picker");
    assert.ok(!/if \(id === game\.id\) return/.test(appSrc), "no comparison with a possibly stale render");
    assert.ok(appSrc.includes("run: () => (v.ready ? c.pickGame(v.id)"), "Ctrl K picks the exact version");
    assert.ok(appSrc.includes("onPick={pickGame}"), "game menu picks the exact version");
    assert.match(appSrc, /<GameMenu [^\n]*onPick=\{pickGame\}/);
    assert.equal((appSrc.match(/\bsetGame\(/g) ?? []).length, 0, "setGame is only called by the picker");
  });

  test("(e) after a restart, the version restored is shown with its own region, whatever the region remembered", async () => {
    harness.resetStorage();
    const io = backend(await ownerSet());
    await io.pick("BEBS");
    cartridges.rememberRegion(io.current());
    await io.pick("BEEF");
    cartridges.rememberRegion(io.current());
    // Restart: the Rust side restores the version played last (launcher.json), the menu follows.
    const restarted = backend(cartridges.markCurrent(await ownerSet(), io.rust));
    const boot = restarted.picker.reload();
    await restarted.release(0); await boot;
    assert.equal(label(restarted.current()), "Tempête de Feu · FR · fr");
    assert.equal(cartridges.regionInUse(restarted.shown, "ie2"), "FR");
    // A region remembered from another session never overrides the version played.
    localStorage.setItem("ie.region.ie2", "ES");
    assert.equal(cartridges.regionInUse(restarted.shown, "ie2"), "FR");
  });

  test("(f) IE1 regions and IE3 editions go through the same picker", async () => {
    const ie1 = backend(await ownerSet("YEEF", ["YEEF", "YEEP", "YEEJ"]));
    await ie1.pick("YEEP");
    await ie1.pick("YEEF");
    await ie1.pick("YEEJ");
    await ie1.pick("YEEF");
    for (const i of [3, 0, 2, 1]) await ie1.release(i);
    assert.equal(ie1.current().id, "YEEF");
    assert.equal(ie1.rust, "YEEF");
    assert.equal(cartridges.regionInUse(ie1.shown, "ie1"), "FR");

    const ie3 = backend(await ownerSet("AXGP", ["AXGP", "AXBP", "AXSP", "AXGZ"]));
    await ie3.pick("AXBP");
    await ie3.pick("AXGP");
    await ie3.pick("AXSP");
    await ie3.pick("AXGZ");
    await ie3.pick("AXGP");
    for (const i of [4, 2, 0, 3, 1]) await ie3.release(i);
    assert.equal(label(ie3.current()), "Team Ogre Attacks! · EU · en/fr/de");
    assert.equal(ie3.rust, "AXGP");
    assert.equal(cartridges.regionInUse(ie3.shown, "ie3"), "EU:en,fr,de");
    // Bomb Blast (En,Fr,De) to the En,Es,It pack: no Bomb Blast there, never Team Ogre.
    assert.equal(cartridges.switchTo(cartridges.markCurrent(ie3.shown, "AXBP"), "ie3", "EU:en,es,it"), undefined);
  });

  test("a refused choice (game running) never shows, and can be asked again", async () => {
    const games = await ownerSet();
    let rust = "BEEF";
    let shown = games;
    const picker = cartridges.versionPicker({
      load: async () => cartridges.markCurrent(games, rust),
      set: async () => { throw new Error("game.alreadyRunning"); },
      show: (update) => { shown = update(shown); },
    });
    await picker.reload();
    const seen = [];
    const pending = picker.choose("BEBF");
    seen.push(shown.find((g) => g.current).id, picker.shown());
    await assert.rejects(pending, /alreadyRunning/);
    assert.deepEqual(seen, ["BEEF", "BEEF"], "nothing moves while it is asked");
    assert.equal(shown.find((g) => g.current).id, "BEEF");
    assert.equal(picker.shown(), "BEEF");
    await assert.rejects(picker.choose("BEBF"), /alreadyRunning/);
  });
});

// ---------- Tags: one component, one style (roadmap 2.3.e) ----------
describe("Tag component", () => {
  test("every small label uses <Tag>, the old per-page tag classes are gone, and a tag can never be cut", () => {
    const { readdirSync } = process.getBuiltinModule("node:fs");
    const files = [];
    const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) walk(p); else if (/\.(tsx|css)$/.test(e.name)) files.push(p); } };
    walk(srcDir);
    const old = /\bcloud-pill\b|\bpreview-tag\b|\bsoon-tag\b|className="(?:rg|origin|origin mark|badge|badge conflict)"|\.compat-total\b/;
    for (const f of files) assert.doesNotMatch(readFileSync(f, "utf8"), old, `${f} still uses an old tag class`);
    const ui = readFileSync(join(srcDir, "components", "ui.tsx"), "utf8");
    assert.match(ui, /export function Tag\(/);
    const css = readFileSync(join(srcDir, "styles", "controls.css"), "utf8");
    const base = css.match(/\n\.tag \{([^}]*)\}/)?.[1] ?? "";
    for (const rule of ["flex: none", "white-space: nowrap", "overflow: visible", "max-width: none", "transform: skewX(var(--skew-icon))"]) {
      assert.ok(base.includes(rule), `.tag must keep "${rule}"`);
    }
  });
});

// ---------- Online character look (roadmap 5.2) ----------
describe("Online player preferences", () => {
  test("Multiplayer › Settings › Online: every setting has a name and a help sentence in the 6 languages, saved through the API", () => {
    const settings = sources("pages/Settings.tsx", "pages/settings");
    const cloud = readFileSync(join(srcDir, "lib", "cloud.ts"), "utf8");
    assert.match(cloud, /invoke<OnlinePreferences>\("online_preferences"\)/);
    assert.match(cloud, /invoke<OnlinePreferences>\("online_set_preferences", \{ patch \}\)/);
    assert.match(settings, /export const multiOnlySettings = \["online"\]/);
    assert.match(settings, /online: \(\) => <OnlinePrefsSection/);
    // The chat filter is shown but has no control: never settable.
    const section = settings.slice(settings.indexOf("export function OnlinePrefsSection"), settings.indexOf("// Settings › In game"));
    assert.match(section, /<Opt k="online.chatFilter"><Tag>/);
    assert.ok(!/chatFilter:/.test(section), "the chat filter must not be changeable");
    const keys = ["appearOffline", "friendRequests", "friendOnlineNotify", "showNames", "chatBubbles", "chatChannel", "chatFilter"];
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      const o = cat.settings?.online;
      assert.equal(typeof cat.settings?.sections?.online, "string", `${loc}: settings.sections.online`);
      for (const k of keys) {
        assert.equal(typeof o?.[k]?.name, "string", `${loc}: settings.online.${k}.name`);
        assert.equal(typeof o?.[k]?.desc, "string", `${loc}: settings.online.${k}.desc`);
      }
      for (const c of ["everyone", "friends_of_friends", "nobody"]) assert.equal(typeof o.friendRequests.choices[c], "string", `${loc}: friendRequests.${c}`);
      for (const c of ["local", "lang", "global"]) assert.equal(typeof o.chatChannel.choices[c], "string", `${loc}: chatChannel.${c}`);
      for (const k of ["privacy", "inGame", "note", "unavailable"]) assert.equal(typeof o[k], "string", `${loc}: settings.online.${k}`);
      for (const k of ["friendRequestsClosed", "friendRequestsFriendsOfFriends", "globalChatAge", "badPreference"]) assert.equal(typeof cat.online?.errors?.[k], "string", `${loc}: online.errors.${k}`);
    }
    // French « tu »: no « vous » in the new texts.
    const fr = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "fr.json"), "utf8")).settings.online;
    assert.ok(!/\bvous\b|\bvotre\b|\bvos\b/i.test(JSON.stringify(fr)));
  });

  test("the game gets the preferences at launch", () => {
    const lib = sources("../src-tauri/src/lib.rs", "../src-tauri/src/commands");
    assert.match(lib, /account::online_preferences\(&root, &base\)\.unwrap_or_default\(\)\.engine_env\(\)/);
    assert.match(lib, /for \(name, value\) in &prefs_env/);
  });
});

describe("Online character look", () => {
  test("the looks match the server list, have a name in all 6 locales, and are chosen at creation and on Character", () => {
    const cloud = readFileSync(join(srcDir, "lib", "cloud.ts"), "utf8");
    const list = cloud.match(/ONLINE_LOOKS = \[([^\]]+)\]/)?.[1].split(",").map((x) => Number(x.trim())) ?? [];
    assert.deepEqual(list, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 30]);
    assert.match(cloud, /invoke<number>\("online_set_look", \{ look \}\)/);
    assert.match(cloud, /invoke<OnlineCharacter>\("online_create_character", \{ cartridge, name, teamName, look, slot \}\)/);
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const id of list) assert.equal(typeof cat.online?.looks?.[id], "string", `${loc}.json missing online.looks.${id}`);
      for (const k of ["title", "save", "cancel", "saved", "hint"]) assert.equal(typeof cat.online?.look?.[k], "string", `${loc}.json missing online.look.${k}`);
      assert.equal(typeof cat.online?.errors?.badLook, "string");
    }
    const hub = sources("components/account", "components/online");
    assert.match(hub, /onlineCreateCharacter\(game\.id, name, team, oneLook \? DEFAULT_LOOK : look, slot\)/);
    assert.match(hub, /onlineSetLook\(draft\)/);
    // A new character has a face from the start, not the same one for everybody.
    assert.match(hub, /Math\.random\(\) \* list\.length/);
  });

  test("a character has its picture wherever it is named, drawn from the player's cartridge", () => {
    const read = (f) => readFileSync(join(srcDir, "components", "online", f), "utf8");
    for (const f of ["CreateCharacter", "OnlineCharacters", "OnlineClubPage", "OnlineFriendsPage", "OnlineHome", "OnlineMatches", "OnlineProfile"]) assert.match(read(`${f}.tsx`), /<Face /, f);
    const face = read("OnlineFace.tsx");
    // Never a file of the launcher: what the cartridge gives, else the first letter of the name.
    assert.ok(!/\.png|url\(|import .*assets/.test(face + read("OnlineLook.tsx")));
    assert.match(face, /src \? <img src=\{src\} alt="" \/> : \[\.\.\.name\.trim\(\)\]\[0\]/);
    assert.match(readFileSync(join(srcDir, "lib", "cloud.ts"), "utf8"), /invoke<LookFace\[\]>\("look_faces", \{ cartridge \}\)/);
  });

  test("the Multiplayer pages name cartridges by region and language, never by their raw code", () => {
    const hub = sources("components/account", "components/online");
    const body = hub;
    assert.ok(!/<Tag>\{[a-z.]*[cC]artridge\}<\/Tag>/.test(body), "a raw cartridge code is shown");
    assert.ok(!body.includes("server.cartridges.join"), "the server's raw cartridge list is shown");
    assert.ok(!body.includes("online.play.ended"), "a developer message is shown");
  });
});

// ---------- Solo / Multiplayer: two sides of the launcher (owner's decision of 2026-12-21) ----------
describe("Solo and Multiplayer sides", () => {
  test("the Multiplayer side has no solo page, hides the offline shortcuts and solo settings, and is remembered", () => {
    const nav = readFileSync(join(srcDir, "components", "Nav.tsx"), "utf8");
    const multi = nav.match(/export const multiPages[^=]*=\s*\[([\s\S]*?)\];/)?.[1] ?? "";
    for (const id of ["online", "character", "friends", "club", "account", "settings"]) assert.ok(multi.includes(`"${id}"`), `multiPages must list ${id}`);
    // No solo page, and no page for what is not playable online yet (Matches) nor a
    // separate Online save page (it is on Character).
    for (const id of ["saves", "mods", "gallery", "editor", "achievements", "onlineSave", "matches"]) assert.ok(!multi.includes(`"${id}"`), `multiPages must not list ${id}`);
    const binder = readFileSync(join(srcDir, "components", "Binder.tsx"), "utf8");
    for (const a of ["fast_forward", "rewind", "save_state", "load_state", "turbo"]) assert.ok(binder.includes(`"${a}"`), `offlineShortcuts must hide ${a}`);
    const settings = sources("pages/Settings.tsx", "pages/settings");
    assert.match(settings, /soloOnlySettings = \["saves", "android", "play", "about"\]/);
    const app = sources("App.tsx", "app");
    assert.match(app, /setLauncherSettings\(\{ \.\.\.c, mode: m \}\)/);
    assert.match(app, /onMode=\{online \? setMode : undefined\}/);
    // The old « Online mode » button and modal are gone: the Multiplayer pages replace them.
    const cloud = sources("components/account", "components/online");
    assert.ok(!cloud.includes("online.openButton") && !cloud.includes("OnlineIe1Modal"));
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const k of ["solo", "multi", "label", "hint"]) assert.equal(typeof cat.multi?.switch?.[k], "string", `${loc}.json missing multi.switch.${k}`);
    }
  });
});

// ---------- Settings: the game's new options (accessibility, photo mode, speedrun, match difficulty) ----------
describe("Settings: the game's accessibility, In game page and new shortcuts (roadmap 2.3.e)", () => {
  const settings = sources("pages/Settings.tsx", "pages/settings");
  test("every new setting writes the engine's own key", () => {
    for (const k of ["accessibility.color_filter", "accessibility.color_strength", "accessibility.ui_scale", "accessibility.high_contrast", "accessibility.reduce_flashes",
      "accessibility.hold_toggles", "ui.match_stats", "ui.speedrun_timer", "game.match_difficulty"]) assert.ok(settings.includes(`"${k}"`), `Settings.tsx must set ${k}`);
  });
  test("press instead of hold and the In game page stay off the Multiplayer side; IE3 follows has.*", () => {
    assert.match(settings, /!multi && <Opt k="gameA11y\.holdToggles">/);
    assert.match(settings, /g\["has\.accessibility"\] !== "true"\) return null/);
    assert.match(settings, /id !== "play" \|\| !!game/);
    assert.match(settings, /g\["has\.match_difficulty"\] === "true" && game\.id !== "YEEJ"/, "IE1 has the match difficulty too");
    const binder = readFileSync(join(srcDir, "components", "Binder.tsx"), "utf8");
    assert.match(binder, /offlineShortcuts[^\n]*"photo_mode", "goal_replay"/);
    const keys = readFileSync(join(srcDir, "lib", "keys.ts"), "utf8");
    assert.match(keys, /photo_mode: "F10", goal_replay: "G"/);
    assert.match(binder, /shownAction\(a\) && \(!online/, "the shortcuts listed are the shown ones");
  });
  test("the 6 catalogs have the new names and help texts", () => {
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const s = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8")).settings;
      assert.equal(typeof s.sections.play, "string", loc);
      for (const k of ["colorFilter", "colorStrength", "menuSize", "highContrast", "reduceFlashes", "holdToggles"]) assert.equal(typeof s.gameA11y[k].desc, "string", `${loc} gameA11y.${k}`);
      for (const k of ["difficulty", "matchStats", "speedrunTimer"]) assert.equal(typeof s.play[k].desc, "string", `${loc} play.${k}`);
      for (const a of ["photo_mode", "goal_replay"]) assert.equal(typeof s.binder.help[a], "string", `${loc} binder.help.${a}`);
    }
  });
});

// ---------- Editor: match rules and the formation editor (roadmap 4.3.b) ----------
describe("src/lib/editorRules.ts: match objectives and formation points", () => {
  test("objectives: friendly kinds, fixed or chosen counts, unknown kinds kept", () => {
    const { OBJECTIVES, blocksStory, countMatters, withKind } = editorRules;
    assert.deepEqual([1, 6, 7, 8].map((k) => blocksStory("ie1", 16, k)), [false, false, true, true]);
    assert.ok(!blocksStory("ie1", 92, 8) && !blocksStory("ie2", 16, 7) && !blocksStory("ie3", 16, 8));
    assert.deepEqual(Object.keys(OBJECTIVES).map(Number), [1, 6, 7, 8]);
    assert.equal(countMatters(1), false); // the most goals: count 1
    assert.equal(countMatters(7), false); // hold: count 0
    assert.equal(countMatters(6), true);
    assert.equal(countMatters(8), true);
    assert.equal(countMatters(3), true, "an unknown kind shows its count");
    assert.deepEqual(withKind({ kind: 8, count: 3 }, 7), { kind: 7, count: 0 });
    assert.deepEqual(withKind({ kind: 7, count: 0 }, 8), { kind: 8, count: 1 });
    assert.deepEqual(withKind({ kind: 8, count: 3 }, 6), { kind: 6, count: 3 });
    assert.deepEqual(withKind({ kind: 6, count: 2 }, 1), { kind: 1, count: 1 });
    assert.deepEqual(withKind({ kind: 6, count: -128 }, 8), { kind: 8, count: 1 });
  });

  test("first half: clock text and the game's range", () => {
    assert.equal(editorRules.clock(900), "15:00");
    assert.equal(editorRules.clock(1800), "30:00");
    assert.equal(editorRules.clock(65), "1:05");
    assert.equal(editorRules.firstHalf(10), 60);
    assert.equal(editorRules.firstHalf(70000), 65535);
    assert.equal(editorRules.firstHalf(600.4), 600);
  });

  test("formation points: one point or the whole place, kept in the field drawn", () => {
    const { movePoints, clampPoint, VIEW, spotsOfPlaces } = editorRules;
    const place = (x, y) => Array.from({ length: 14 }, (_, j) => [x + j, y + j]);
    const places = [place(2048, 3985), place(400, 3000)];
    const one = movePoints(places, 1, 2, 100, -50, false);
    assert.deepEqual(one[0], places[0], "the other places stay");
    assert.deepEqual(one[1][2], [502, 2952]);
    assert.deepEqual(one[1][3], places[1][3], "the other points of the place stay");
    const all = movePoints(places, 1, 0, -10, 10, true);
    assert.ok(all[1].every(([x, y], j) => x === places[1][j][0] - 10 && y === places[1][j][1] + 10));
    const far = movePoints(places, 0, 0, 99999, -99999, false);
    assert.deepEqual(far[0][0], [VIEW.min + VIEW.size, VIEW.min]);
    assert.ok(VIEW.min >= -1024 && VIEW.min + VIEW.size <= 5119, "inside what the game's tools accept");
    assert.equal(clampPoint(12.6), 13);
    assert.deepEqual(spotsOfPlaces([1, 2], [[[-40, 5000]], [[300, 2000]]]), [[1, 0, 4095], [2, 300, 2000]]);
  });

  test("the editor: every list is saved, the opponent filter is experimental, places move with the keyboard", () => {
    const src = sources("pages/Editor.tsx", "pages/editor");
    assert.match(src, /editorSave\(\w+\.players, \w+\.techniques, \w+\.teams, \w+\.matches, \w+\.items, \w+\.shops, \w+\.rules, \w+\.formations, game\.id\)/, "every list is saved for the selected edition");
    assert.ok(/keepRecruited[\s\S]{0,200}editor\.experimental/.test(src), "the opponent filter is marked experimental");
    assert.ok(readFileSync(join(srcDir, "pages", "editor", "TeamsTab.tsx"), "utf8").includes("onKeyDown"), "places move with the keyboard and a controller");
    // Every text the editor asks for by its whole key is in the six languages.
    const asked = new Set([...src.matchAll(/["`](editor\.[A-Za-z0-9]+)["`]/g)].map((m) => m[1].slice(7)));
    assert.ok(asked.size > 40);
    for (const loc of ["en", "fr", "it", "es", "de", "ja"]) {
      const ed = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8")).editor;
      for (const k of ["goals", "lead", "hold", "steal", "other"]) assert.equal(typeof ed.objectives?.[k], "string", `${loc}: editor.objectives.${k}`);
      for (const k of asked) assert.ok(ed[k] !== undefined || ed[`${k}_other`] !== undefined, `${loc}: editor.${k}`);
    }
  });
});

describe("online save status scope", () => {
  const a = { game: "ie1", characterId: "fixture-a", sessionId: 1 };
  const b = { game: "ie2", characterId: "fixture-b", sessionId: 2 };
  const bNext = { ...b, sessionId: 3 };
  const mark = (scope, revision = 1) => ({ scope, revision });
  test("two characters, games and launch IDs cannot inherit stale progress", async () => {
    const { onlineSaveGate } = await import("../src/lib/onlineSaveScope.ts");
    const gate = onlineSaveGate();
    gate.select(a);
    const oldRead = gate.stamp();
    assert.equal(gate.snapshot(mark(a), oldRead), true);
    assert.equal(gate.event(mark(b, 5)), false);
    assert.equal(gate.event(mark(a, 2)), true);
    assert.equal(gate.snapshot(mark(a, 1), oldRead), false); // older IPC read
    gate.select(b);
    assert.equal(gate.current(a), false);
    assert.equal(gate.snapshot(mark(a, 9), oldRead), false);
    assert.equal(gate.event(mark(a, 9)), false);
    assert.equal(gate.snapshot(mark(b), gate.stamp()), true);
    const pending = gate.begin();
    const previousRead = gate.stamp();
    assert.equal(gate.event(mark(b, 7)), false);
    assert.equal(gate.snapshot(mark(b), previousRead), false);
    assert.equal(gate.started(b, pending), false); // same old launch is not a new receipt
    assert.equal(gate.started(bNext, pending), true);
    assert.equal(gate.owns(), true);
    assert.equal(gate.event(mark(b, 99)), false);
    assert.equal(gate.event(mark(bNext, 2)), true);
    assert.equal(gate.snapshot(mark(bNext, 1), gate.stamp()), false);
    assert.equal(gate.snapshot(mark(bNext, 3), gate.stamp()), true);
    assert.equal(gate.event(mark(bNext, 2)), false);
    gate.select(null); // logout/unmount
    assert.equal(gate.current(bNext), false);
    assert.equal(gate.event(mark(bNext, 4)), false);
  });

  test("a missed final event is recovered from exact new-session snapshot, not an earlier attempt", async () => {
    const { onlineSaveGate } = await import("../src/lib/onlineSaveScope.ts");
    const gate = onlineSaveGate();
    gate.select(b);
    gate.snapshot(mark(b), gate.stamp());
    const first = gate.begin();
    assert.equal(gate.cancel(first), true);
    const retry = gate.begin();
    assert.equal(gate.started(bNext, first), false);
    assert.equal(gate.started(bNext, retry), true);
    // The native game already finished before the launch reply arrived.
    const final = { ...mark(bNext, 4), finalResult: { ok: false } };
    assert.equal(gate.snapshot(final, gate.stamp()), true);
    assert.equal(gate.event(mark(b, 100)), false);
    assert.equal(gate.event(mark(bNext, 3)), false);
  });

  test("native query arguments are exact and events cannot bypass the UI scope gate", async () => {
    harness.resetInvoke(async () => null);
    try {
      const cloud = await import("../src/lib/cloud.ts");
      assert.equal(await cloud.onlineSaveProgress({ game: "ie1", characterId: "fixture-a" }), null);
      assert.deepEqual(harness.invokeCalls, [{ cmd: "online_save_progress", args: { game: "ie1", characterId: "fixture-a" } }]);
    } finally { harness.resetInvoke(); }
    const rust = readFileSync(join(root, "src-tauri/src/commands/playing_online.rs"), "utf8");
    const hook = sources("components/online/useOnlinePlay.ts");
    assert.match(rust, /fn online_save_for[\s\S]*?s.scope.game == game && s.scope.character_id == character_id/);
    assert.match(rust, /old.scope.session_id > scope.session_id => return None/);
    assert.match(rust, /app.emit\("online-save-progress", &snapshot\)/);
    assert.match(rust, /app.emit\("online-save-synced", OnlineSaveSynced \{ scope: snapshot.scope, revision: snapshot.revision, result \}/);
    assert.match(rust, /scope: Some\(session_scope\)/);
    assert.match(hook, /mounted.current && gate.snapshot\(p, stamp\)/);
    assert.match(hook, /gate.event\(ev.payload\)/);
    assert.match(hook, /gate.started\(state.scope, token\)/);
    assert.match(hook, /refreshSnapshot\(target, true\)/);
    assert.match(hook, /saveProgress && gate.current\(saveProgress.scope\)/);
    assert.doesNotMatch(hook, /listen<OnlineSaveSynced>/);
  });
});

describe("IE2 online (roadmap 5.8)", () => {
  test("the Multiplayer side asks once for a cartridge that plays online, never while a game is open", async () => {
    const { oncePerGame } = await import("../src/lib/cloud.ts");
    const ask = oncePerGame();
    assert.equal(ask("AXGP", "YEEF", true), false, "a game is open");
    assert.equal(ask("AXGP", "YEEF", false), true, "it closed");
    // Refused: YEEF is shown for a moment, then AXGP again. No second try.
    assert.equal(ask("YEEF", undefined, false), false);
    assert.equal(ask("AXGP", "YEEF", false), false);
    assert.equal(ask("YEEJ", "YEEF", false), true, "another game of the Solo side");
  });

  test("online selections are serialized across remounts; exact acknowledgements only", async () => {
    const { onlineSetGame } = await import("../src/lib/cloud.ts");
    const requests = [];
    let nativeGame = null;
    harness.resetInvoke((cmd, args) => {
      assert.equal(cmd, "online_set_game");
      return new Promise((resolve, reject) => {
        requests.push({ game: args.game, finish: (reply = args.game) => { nativeGame = reply; resolve(reply); }, reject });
      });
    });
    try {
      const first = onlineSetGame("ie1");
      const second = onlineSetGame("ie2");
      const third = onlineSetGame("ie1");
      await new Promise(resolve => setImmediate(resolve));
      assert.deepEqual(requests.map(r => r.game), ["ie1"]);
      requests[0].finish();
      await first;
      await new Promise(resolve => setImmediate(resolve));
      assert.deepEqual(requests.map(r => r.game), ["ie1", "ie2"]);
      requests[1].finish("ie1"); // acknowledgement of the wrong game is not a success
      await assert.rejects(second, /not confirmed/);
      await new Promise(resolve => setImmediate(resolve));
      assert.deepEqual(requests.map(r => r.game), ["ie1", "ie2", "ie1"]);
      requests[2].finish();
      await third;
      assert.equal(nativeGame, "ie1");
      const failed = onlineSetGame("ie2");
      await new Promise(resolve => setImmediate(resolve));
      requests[3].reject(Error("local IPC unavailable"));
      await assert.rejects(failed, /unavailable/);
      const retry = onlineSetGame("ie2");
      await new Promise(resolve => setImmediate(resolve));
      requests[4].finish();
      await retry;
      assert.equal(nativeGame, "ie2");
    } finally { harness.resetInvoke(); }
  });

  test("failed scope selection keeps the hub unmounted and exposes a retry", () => {
    const multi = sources("pages/Multiplayer.tsx");
    assert.match(multi, /setGameSet\(null\);[\s\S]*?if \(!canSelect\) return/);
    assert.match(multi, /onlineSetGame\(onlineGame\)\.then[\s\S]*?\.catch\(\(\) => \{ if \(alive\) setGameError\(onlineGame\); \}\)/);
    assert.match(multi, /const ready = canSelect && gameSet === onlineGame/);
    assert.match(multi, /\{ready && \([\s\S]*?<OnlineHub/);
    assert.match(multi, /setSelectionRetry\(\(n\) => n \+ 1\)/);
    const hub = sources("components/online/OnlineHub.tsx");
    assert.match(hub, /selectOnlineCharacter\(onlineGame, id, launched.current, current\)/);
    assert.match(hub, /if \(!current\(\) \|\| !result\) return/);
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      assert.equal(typeof cat.multi.selectionFailed, "string");
      assert.equal(typeof cat.multi.selectionRetry, "string");
    }
  });

  test("character selection drops late roster responses before they can alter native scope", async () => {
    const { selectOnlineCharacter } = await import("../src/lib/cloud.ts");
    const slot = (id, slot) => ({ id, slot, game: "ie1", cartridge: "YEEF", deleteAfter: null, lastPlayedAt: null });
    const list = { characters: [slot("a", 1), slot("b", 2)], maxPerGame: 3, deletionDays: 7 };
    let mine = 1, rosterReads = 0, scope = null, finishOld;
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "online_characters") return ++rosterReads === 1 ? new Promise(resolve => { finishOld = resolve; }) : list;
      if (cmd === "online_choose_character") { scope = args.id; return null; }
      if (cmd === "online_character_me") return { id: scope, game: "ie1", cartridge: "YEEF" };
      assert.fail(cmd);
    });
    try {
      const first = selectOnlineCharacter("ie1", "a", "YEEF", () => mine === 1);
      await new Promise(resolve => setImmediate(resolve));
      mine = 2;
      const second = selectOnlineCharacter("ie1", "b", "YEEF", () => mine === 2);
      assert.equal((await second).character.id, "b");
      finishOld(list);
      assert.equal(await first, undefined);
      assert.deepEqual(harness.invokeCalls.filter(c => c.cmd === "online_choose_character").map(c => c.args.id), ["b"]);
      assert.equal(harness.invokeCalls.filter(c => c.cmd === "online_character_me").length, 1);
      const calls = harness.invokeCalls.length;
      assert.equal(await selectOnlineCharacter("ie1", "a", "YEEF", () => false), undefined);
      assert.equal(harness.invokeCalls.length, calls);
    } finally { harness.resetInvoke(); }
  });

  test("rapid A→B slot changes wait for native acknowledgement; stale A never reads or publishes", async () => {
    const { selectOnlineCharacter } = await import("../src/lib/cloud.ts");
    const list = { characters: ["a", "b"].map((id, i) => ({ id, slot: i + 1, game: "ie1", cartridge: "YEEF", deleteAfter: null })), maxPerGame: 3, deletionDays: 7 };
    let mine = 1, scope = null, finishA;
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "online_characters") return list;
      if (cmd === "online_choose_character") {
        if (args.id === "a") return new Promise(resolve => { finishA = () => { scope = "a"; resolve(null); }; });
        scope = "b"; return null;
      }
      if (cmd === "online_character_me") return { id: scope, game: "ie1", cartridge: "YEEF" };
      assert.fail(cmd);
    });
    try {
      const a = selectOnlineCharacter("ie1", "a", "YEEF", () => mine === 1);
      await new Promise(resolve => setImmediate(resolve));
      mine = 2;
      const b = selectOnlineCharacter("ie1", "b", "YEEF", () => mine === 2);
      await new Promise(resolve => setImmediate(resolve));
      assert.deepEqual(harness.invokeCalls.filter(c => c.cmd === "online_choose_character").map(c => c.args.id), ["a"]);
      finishA();
      assert.equal(await a, undefined);
      assert.equal((await b).character.id, "b");
      assert.deepEqual(harness.invokeCalls.filter(c => c.cmd === "online_choose_character").map(c => c.args.id), ["a", "b"]);
      assert.equal(harness.invokeCalls.filter(c => c.cmd === "online_character_me").length, 1);
    } finally { harness.resetInvoke(); }
  });

  test("failed roster or choose never becomes a default slot; mismatch is rejected and retry stays on the exact character", async () => {
    const { selectOnlineCharacter } = await import("../src/lib/cloud.ts");
    const list = { characters: [{ id: "b", slot: 2, game: "ie1", cartridge: "YEEF", deleteAfter: null }], maxPerGame: 3, deletionDays: 7 };
    const select = () => selectOnlineCharacter("ie1", "b", "YEEF", () => true);
    try {
      harness.resetInvoke(async () => { throw Error("offline roster"); });
      await assert.rejects(select, /offline roster/);
      assert.deepEqual(harness.invokeCalls.map(c => c.cmd), ["online_characters"]);
      harness.resetInvoke(async (cmd) => { if (cmd === "online_characters") return list; throw Error("native choose failed"); });
      await assert.rejects(select, /native choose failed/);
      assert.deepEqual(harness.invokeCalls.map(c => c.cmd), ["online_characters", "online_choose_character"]);
      harness.resetInvoke(async (cmd) => cmd === "online_characters" ? list : cmd === "online_choose_character" ? null : { id: "a", game: "ie1" });
      await assert.rejects(select, /characterNotFound/);
      await assert.rejects(() => selectOnlineCharacter("ie1", "deleted", "YEEF", () => true), /characterNotFound/);
      harness.resetInvoke(async (cmd) => cmd === "online_characters" ? list : cmd === "online_choose_character" ? null : { id: "b", game: "ie2" });
      await assert.rejects(select, /characterNotFound/);
      harness.resetInvoke(async (cmd) => cmd === "online_characters" ? list : cmd === "online_choose_character" ? null : { id: "b", game: "ie1" });
      assert.equal((await select()).character.id, "b");
      assert.equal(harness.invokeCalls.find(c => c.cmd === "online_choose_character").args.id, "b");
      // Real older-server null roster is distinct from a network failure.
      harness.resetInvoke(async (cmd) => cmd === "online_character_me" ? { id: "legacy", game: "ie1" } : null);
      assert.equal((await selectOnlineCharacter("ie1", null, "YEEF", () => true)).character.id, "legacy");
    } finally { harness.resetInvoke(); }
  });

  test("hub clears ready and private slot details until exact roster choice succeeds; explicit retry preserves the requested id", () => {
    const hub = sources("components/online/OnlineHub.tsx");
    assert.match(hub, /onState\(\{ requests: 0, ready: false, busy: busyRef.current \|\| pendingRef.current > 0 \}\);\s*setCharacter\(undefined\)/);
    assert.match(hub, /setFriends\(null\); setClub\(undefined\); setMyMatches\(null\)/);
    assert.match(hub, /if \(!current\(\) \|\| !result\) return;[\s\S]*?setCharacter\(result.character\)/);
    assert.match(hub, /loadCharacter\(requested.current\)/);
    assert.match(hub, /mine === selection.current/);
    assert.doesNotMatch(hub, /onlineChooseCharacter[^\n]*\.catch\(\(\) => \{\}\)/);
  });

  test("the Multiplayer side offers IE1 / IE2 from the server, scopes account calls and launches IE2 online", () => {
    const cloud = readFileSync(join(srcDir, "lib", "cloud.ts"), "utf8");
    assert.match(cloud, /ie2: \["BEEF", "BEBF"\]/);
    assert.match(cloud, /invoke<OnlineGame>\("online_set_game", \{ game \}\)/);
    assert.match(cloud, /export function isOtherIe2Edition/);
    const multi = readFileSync(join(srcDir, "pages", "Multiplayer.tsx"), "utf8");
    // The choice only when the server opens more than one game; the hub waits for the game to be set.
    assert.match(multi, /openGames\.length > 1 && .*<GamePick/);
    assert.match(multi, /gameSet === onlineGame/);
    const hub = sources("components/account", "components/online");
    // No PvP, look picker or avatar editor where the server does not offer them.
    assert.match(hub, /if \(pvp && [^\n]*onlineMyMatches\(\)/);
    assert.match(hub, /\{hasAvatar && \(/);
    assert.match(hub, /\{!oneLook && \(/);
    // Feu ↔ Glace warns with « Don't show this message again », never blocks.
    assert.match(hub, /isOtherIe2Edition\(game\.id, character\.cartridge\)/);
    assert.match(hub, /warnOtherVersion: false/);
    const lib = sources("../src-tauri/src/lib.rs", "../src-tauri/src/commands");
    assert.match(lib, /cmd\.env\("NTR_ONLINE_IE2", "1"\)/);
    assert.match(lib, /online_request_ticket_in\(&root, &base, &scope, Some\(&cartridge_code\)\)/);
    for (const loc of ["en", "fr", "it", "ja", "es", "de"]) {
      const cat = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const k of ["gameNotEnabled", "unsupportedGame", "wrongGame", "pvpUnavailable", "ie2OnlineOnly", "ie1OnlineOnly", "cartridgeMismatch", "avatarUnsupported"]) {
        assert.equal(typeof cat.online?.errors?.[k], "string", `${loc}: online.errors.${k}`);
      }
      for (const k of ["editionTitle", "editionText"]) assert.equal(typeof cat.online?.ie2?.[k], "string", `${loc}: online.ie2.${k}`);
      for (const k of ["label", "ie1", "ie2"]) assert.equal(typeof cat.multi?.games?.[k], "string", `${loc}: multi.games.${k}`);
    }
  });
});

describe("src/lib/randomizer.ts and Mods › Randomizer (roadmap 4.3)", () => {
  test("options: the tool's order and defaults, chaos folded, dependent options", () => {
    const { OPTIONS, defaultOptions, isChaos, needs, changedOptions } = randomizerLib;
    assert.equal(OPTIONS.length, 15);
    const d = defaultOptions();
    assert.deepEqual(OPTIONS.filter((o) => d[o]), ["techniques", "raimon_techniques", "opponents", "keep_captains", "formations", "kits", "shops", "recruits", "recruit_costs"]);
    assert.deepEqual(OPTIONS.filter(isChaos), ["chaos_techniques", "chaos_opponents", "chaos_elements", "chaos_levels", "chaos_kits"]);
    assert.equal(needs("same_element"), "techniques");
    assert.equal(needs("keep_captains"), "opponents");
    assert.equal(needs("shops"), null);
    assert.deepEqual(changedOptions({ ...d, shops: false, chaos_levels: true }), ["shops", "chaos_levels"]);
  });

  test("seeds: 8 hexadecimal digits from the dice, 1 to 32 characters on one line", () => {
    const { randomSeed, seedOk, SEED_MAX } = randomizerLib;
    assert.equal(randomSeed(() => new Uint8Array([0, 15, 160, 255])), "000fa0ff");
    assert.match(randomSeed(), /^[0-9a-f]{8}$/);
    assert.ok(seedOk("hello") && seedOk("  Raimon 42 ") && seedOk("雷門") && seedOk("x".repeat(SEED_MAX)));
    assert.ok(!seedOk("") && !seedOk("   ") && !seedOk("a\nb") && !seedOk("x".repeat(SEED_MAX + 1)));
  });

  test("IE1 and IE2 cartridges the editor knows, and IE3, get the randomizer", () => {
    const { randomizerFor, isIe3 } = randomizerLib;
    assert.equal(randomizerFor({ id: "BEEF", game: "ie2", platform: "nds", editor: true }), true);
    assert.equal(randomizerFor({ id: "YEEF", game: "ie1", platform: "nds", editor: true }), true);
    assert.equal(randomizerFor({ id: "YEEJ", game: "ie1", platform: "nds", editor: false }), false);
    assert.equal(randomizerFor({ id: "AXGP", game: "ie3", platform: "3ds", editor: true }), true);
    assert.equal(randomizerFor({ id: "AXGZ", game: "ie3", platform: "3ds" }), true);
    assert.equal(randomizerFor(undefined), false);
    assert.ok(isIe3({ id: "AXGP", platform: "3ds" }) && !isIe3({ id: "BEEF", platform: "nds" }));
  });

  test("table support, compatible module and exact cartridge link are independent in inventory IPC", async () => {
    harness.resetInvoke(async (cmd) => cmd === "versions" ? [
      { code: "YEEF", id: "ie1", game: "ie1", platform: "nds", ready: true, current: true, editor: true, tableEditor: true, cartridgeLinked: false },
      { code: "AXGP", id: "ogre", game: "ie3", platform: "3ds", ready: true, current: false, editor: false, tableEditor: true, cartridgeLinked: true },
      { code: "AE4P", id: "goLight", game: "iego", platform: "3ds", ready: true, current: false, editor: false, tableEditor: false, cartridgeLinked: true },
    ] : true);
    const [ds, ie3, go] = await source.loadGames();
    assert.equal(ds.editor, true); assert.equal(ds.ready, true); assert.equal(ds.cartridgeLinked, false);
    assert.equal(randomizerLib.randomizerFor(ds), true);
    assert.equal(randomizerLib.tableToolState(ds, true), "needsCartridge");
    assert.equal(randomizerLib.tableToolState(ie3, true), "ready");
    assert.equal(randomizerLib.isIe3(go), false);
    assert.equal(randomizerLib.tableToolState(go, true), "unsupported");
    assert.equal(await source.linkMobileCartridge("YEEF"), true);
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "mobile_link_cartridge", args: { expectedCode: "YEEF" } });
    harness.resetInvoke(async () => [{ code: "BEEF", id: "fire", game: "ie2", ready: true, current: true }, { code: "BEBF", id: "ice", game: "ie2", ready: true, current: false }]);
    await source.loadGames(); harness.resetInvoke();
  });

  test("IE3: its options, sent as they are (Rust randomizer_3ds.rs)", async () => {
    const { OPTIONS_3DS, defaultOptions3ds, optionWords } = randomizerLib;
    const rust = readFileSync(join(srcDir, "..", "src-tauri", "src", "randomizer_3ds.rs"), "utf8");
    const fields = [...rust.split("pub struct Options {")[1].split("\n}")[0].matchAll(/pub (\w+): bool/g)].map((m) => m[1]);
    assert.deepEqual([...OPTIONS_3DS].sort(), fields.sort());
    assert.deepEqual(Object.entries(defaultOptions3ds()).filter(([, on]) => !on).map(([o]) => o), ["same_element", "chaos_techniques", "chaos_opponents", "chaos_levels", "chaos_kits"]);
    harness.resetInvoke(async (cmd, args) => (cmd === "randomizer_generate" ? { id: "randomizer-ie3ogre-42", name: `Randomizer ${args.seed}`, seed: args.seed, changed: { players: 2, techniques: 1 } } : null));
    const opts = { ...defaultOptions3ds(), stats: false };
    const r = await source.randomizerGenerate("42", opts, "AXGP");
    assert.deepEqual(r.changed, { players: 2, techniques: 1 });
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "randomizer_generate", args: { seed: "42", options: opts, expectedCode: "AXGP" } });
    harness.resetInvoke();
    const rando = readFileSync(join(srcDir, "components", "Randomizer.tsx"), "utf8");
    assert.ok(rando.includes("ie3 ? opt3 : opt") && rando.includes("randomizer.changed3ds"));
    for (const loc of ["en", "fr", "it", "es", "de", "ja"]) {
      const l = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const o of OPTIONS_3DS) assert.equal(typeof optionWords(o, true).split(".").reduce((x, k) => x?.[k], l)?.help, "string", `${loc}: ${optionWords(o, true)}.help`);
      assert.ok(l.randomizer.changed3ds.includes("{{techniques}}") && typeof l.randomizer.intro3ds === "string", loc);
    }
  });

  test("generating and the spoiler go to the Rust commands with the seed and the options", async () => {
    harness.resetInvoke(async (cmd, args) => {
      if (cmd === "randomizer_generate") return { id: "randomizer-ie2fr-hello", name: `Randomizer ${args.seed}`, seed: args.seed, changed: { players: 3 } };
      if (cmd === "randomizer_spoiler") return `IE randomizer v1, BEEF, seed ${args.id}`;
      return null;
    });
    const opts = { ...randomizerLib.defaultOptions(), chaos_levels: true };
    const r = await source.randomizerGenerate("hello", opts, "BEEF");
    assert.equal(r.name, "Randomizer hello");
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "randomizer_generate", args: { seed: "hello", options: opts, expectedCode: "BEEF" } });
    assert.match(await source.randomizerSpoiler(r.id, "BEEF"), /^IE randomizer v1/);
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "randomizer_spoiler", args: { id: "randomizer-ie2fr-hello", expectedCode: "BEEF" } });
    harness.resetInvoke();
  });

  test("wiring: Solo only, the seed badge on mods and saves, the spoiler only on demand, 6 languages", () => {
    const app = sources("App.tsx", "app");
    assert.ok(app.includes('page === "randomizer" && games.length && !randomizer'), "the page gives way with a cartridge the randomizer does not know");
    assert.ok(!sources("components/Nav.tsx").match(/multiPages[^=]*=\s*\[([\s\S]*?)\];/)[1].includes("randomizer"), "Mods › Randomizer is a Solo page");
    const mods = readFileSync(join(srcDir, "pages", "Mods.tsx"), "utf8");
    assert.ok(mods.includes("<Randomizer ") && mods.includes("x.randomizer &&"), "the page and the seed tag in the list");
    const saves = readFileSync(join(srcDir, "pages", "Saves.tsx"), "utf8");
    assert.ok(saves.includes("x.randomizer &&"), "the badge on a save played with a randomizer");
    const rando = readFileSync(join(srcDir, "components", "Randomizer.tsx"), "utf8");
    assert.ok(rando.includes('<More tone="warn"'), "chaos is folded");
    assert.ok(/spoiler !== null && <pre/.test(rando), "the spoiler is shown only once asked");
    for (const loc of ["en", "fr", "it", "es", "de", "ja"]) {
      const l = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${loc}.json`), "utf8"));
      for (const o of randomizerLib.OPTIONS) {
        assert.equal(typeof l.randomizer.opt[o]?.name, "string", `${loc}: randomizer.opt.${o}.name`);
        assert.equal(typeof l.randomizer.opt[o]?.help, "string", `${loc}: randomizer.opt.${o}.help`);
      }
      assert.equal(typeof l.saves.randomizer, "string", `${loc}: saves.randomizer`);
    }
    const fr = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "fr.json"), "utf8")).randomizer;
    assert.ok(/Partage la graine/.test(fr.intro) && /Lance une nouvelle partie/.test(fr.done), "French says « tu »");
  });
});

describe("the editor of Inazuma Eleven 3: stats, special techniques and teams (roadmap 7.6)", () => {
  test("a record is changed when it differs from the game's, deep", () => {
    const { sameValue } = editor3dsLib;
    const p = { id: 1, stats: { values: [[1, 2]], techniques: [{ id: 3, level: 1 }] }, name: "A" };
    assert.ok(sameValue(p, structuredClone(p)));
    assert.ok(sameValue({ a: 1, b: undefined }, { a: 1 }));
    assert.ok(!sameValue(p, { ...p, stats: { ...p.stats, values: [[1, 3]] } }));
    assert.ok(!sameValue(p, { ...p, stats: { ...p.stats, techniques: [{ id: 3, level: 2 }] } }));
    assert.ok(!sameValue([1, 2], [1, 2, 3]) && !sameValue(null, {}) && !sameValue({ a: 1 }, { b: 1 }));
  });

  test("saving sends players, techniques, teams and the names' languages to editor_3ds_save", async () => {
    const mock = await import("../src/data/mock.ts");
    harness.resetInvoke(async (cmd, args) => (cmd === "editor_3ds_data" ? { ...structuredClone(mock.editor3ds), lang: args.lang, text_lang: args.lang } : null));
    const d = await source.editor3dsData("fr", "AXGP");
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "editor_3ds_data", args: { lang: "fr", expectedCode: "AXGP" } });
    assert.equal(d.text_lang, "fr");
    assert.ok(d.stats && d.techniques_editable && d.teams_editable && d.teams.length > 0);
    assert.equal(d.players[0].stats.values.length, 9);
    assert.equal(d.teams[0].places.length, 36);
    harness.resetInvoke(async (cmd) => (cmd === "editor_3ds_save" ? 3 : null));
    const n = await source.editor3dsSave("fr", [d.players[0]], [d.techniques[0]], [d.teams[0]], "fr", undefined, "AXGP");
    assert.equal(n, 3);
    assert.deepEqual(harness.invokeCalls.at(-1), { cmd: "editor_3ds_save", args: { lang: "fr", players: [d.players[0]], techniques: [d.techniques[0]], teams: [d.teams[0]], textLang: "fr", expectedCode: "AXGP" } });
    harness.resetInvoke();
    const fr = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "fr.json"), "utf8")).editor;
    assert.ok(/choisis-la/.test(fr.ie3LangNote), "French says « tu »");
  });
});

describe("src/lib/editorBook.ts: one editor for the three games (roadmap 4.3.b, 7.6)", () => {
  const player = (id, name = `P${id}`) => ({ id, uid: id + 100, name, short: name, team: 0, position: "GK", element: "wind", female: false, fp: [1, 2, 3], tp: [1, 2, 3], stats: [], techniques: [] });
  const bookWith = (now, original = []) => editorBook.bookOf({ players: now, game_players: original, teams: [], game_teams: [], techniques: [], game_techniques: [], formations: [] });

  test("Inazuma Eleven 3 records come back from the editor as they were read", async () => {
    const { editor3ds } = await import("../src/data/mock.ts");
    const d = structuredClone(editor3ds), book = editorBook.bookOf3ds(d);
    const back = editorBook.listsTo3ds(book.now);
    assert.deepEqual(back.players.map((p) => ({ ...p })), d.players);
    assert.deepEqual(back.techniques, d.techniques);
    assert.deepEqual(back.teams, d.teams);
    assert.deepEqual(back.items, d.items);
    assert.deepEqual(back.shops, d.shops);
    assert.deepEqual(back.formations, d.formation_places);
    assert.deepEqual(back.matches, d.matches);
    assert.deepEqual(back.rules, d.rules);
    assert.deepEqual(book.opponents, d.team_numbers);
    assert.deepEqual([...book.shopItems], d.shop_items);
    assert.deepEqual([book.music, book.now.teams[0].equipment], [d.music_titles, [3, 3, 4]]);
    assert.deepEqual(book.scenePlayers.get(1), [1]);
    assert.equal(book.scenePlayers.get(3), null);
    assert.equal(book.most.shopItems, 35);
    assert.ok(book.can.matches && book.can.shops && book.can.items && book.can.rules && book.can.formations);
    harness.resetInvoke(async (cmd) => (cmd === "editor_3ds_save" ? 2 : null));
    await source.editor3dsSave("en", [], [], [], "en", { matches: [d.matches[0]], shops: [d.shops[0]] }, "AXGP");
    assert.deepEqual(harness.invokeCalls.at(-1), {
      cmd: "editor_3ds_save",
      args: { lang: "en", players: [], techniques: [], teams: [], textLang: "en", matches: [d.matches[0]], shops: [d.shops[0]], expectedCode: "AXGP" },
    });
    harness.resetInvoke();
  });

  test("a change is counted, undone and done again; one put back as saved is no change", () => {
    const { emptyDraft, step, undo, redo, withRecord, pendingCount } = editorBook;
    const book = bookWith([player(1), player(2)]);
    const put = (d, name, tag, at) => step(d, withRecord(book, d.edits, "players", player(1, name)), tag, at);
    let d = put(emptyDraft, "A", "name", 1000);
    d = put(d, "AB", "name", 1500);
    assert.equal(d.past.length, 1, "a word typed is one step");
    d = put(d, "ABC", "name", 9000);
    assert.equal(d.past.length, 2, "later is another one");
    assert.equal(pendingCount(d.edits), 1);
    d = undo(d);
    assert.equal(d.edits.players.get(1).name, "AB");
    assert.equal(redo(d).edits.players.get(1).name, "ABC");
    assert.equal(pendingCount(undo(d).edits), 0);
    assert.equal(undo(undo(undo(d))).past.length, 0, "nothing left to undo is not an error");
    assert.equal(pendingCount(put(d, "P1", "", 9999).edits), 0);
  });

  test("what differs from the game, and what is sent to be saved", () => {
    const { withRecord, changedIds, savedLists } = editorBook;
    const book = bookWith([player(1), player(2, "Mod"), player(3)], [player(2)]);
    assert.deepEqual([...changedIds(book, {}, "players")], [2]);
    const edits = withRecord(book, withRecord(book, {}, "players", player(2)), "players", player(3, "New"));
    assert.deepEqual([...changedIds(book, edits, "players")], [3], "put back as the game has it");
    assert.deepEqual(savedLists(book, edits).players.map((p) => [p.id, p.name]), [[2, "P2"], [3, "New"]]);
  });

  test("the places of a team: the order of the shirts, a player who comes in, one who is already there", () => {
    const { lineOf, putPlayer } = editorBook;
    const places = Array.from({ length: 16 }, (_, i) => (i < 12 ? [i + 1, i < 11 ? 11 - i : 12] : [0, 0]));
    assert.deepEqual(lineOf(places), [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
    assert.deepEqual(lineOf(places.map(([u, s], i) => [u, i === 0 ? 20 : s])), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    const swapped = putPlayer(places, 0, 5);
    assert.deepEqual([swapped[0], swapped[4]], [[5, 11], [1, 7]], "they change places, the shirts stay");
    assert.deepEqual(putPlayer(places, 0, 99)[0], [99, 11]);
    assert.deepEqual(putPlayer(places, 12, 99)[12], [99, 13], "a free shirt");
    assert.deepEqual(putPlayer(places, 11, 0)[11], [0, 0]);
    assert.equal(putPlayer(places, 3, 4), places);
    assert.equal(putPlayer(places, 12, 4), places, "already in the team: not added again");
    const hole = places.map((p, i) => (i === 3 ? [0, 0] : p));
    const filled = putPlayer(hole, 3, 1);
    assert.deepEqual([filled[3], filled[0]], [[1, 11], [0, 0]], "the shirt goes along to an empty place");
    const full = Array.from({ length: 18 }, (_, i) => [i + 1, i < 16 ? i + 1 : 0]);
    assert.deepEqual(putPlayer(full, 17, 99)[17], [99, 0], "no seventeenth shirt");
  });

  test("a shirt is a place: taking one worn swaps the two players, and a lost one is repaired", () => {
    const { shirtsFor, wearShirt } = editorBook;
    const places = Array.from({ length: 16 }, (_, i) => (i < 14 ? [i + 1, i + 1] : [0, 0]));
    assert.deepEqual(shirtsFor(places, 0), places.slice(0, 14).map(([, s]) => s), "a starter leaves no hole on the field");
    assert.equal(shirtsFor(places, 12).length, 16);
    const { places: now, at } = wearShirt(places, 0, 12);
    assert.deepEqual([now[0], now[11], at], [[12, 1], [1, 12], 11]);
    assert.deepEqual(wearShirt(places, 12, 16).places[12], [13, 16]);
    assert.equal(wearShirt(places, 3, 4).places, places);
    const lost = places.map((p, i) => (i === 2 ? [3, 51] : i === 4 ? [5, 1] : p));
    assert.deepEqual([shirtsFor(lost, 2).includes(3), shirtsFor(lost, 4).includes(5), shirtsFor(lost, 2).includes(51)], [true, true, false]);
    assert.deepEqual(wearShirt(lost, 2, 3).places[2], [3, 3]);
  });

  test("My changes names only what differs", () => {
    const names = { player: String, technique: (id) => `T${id}`, item: (id) => `I${id}`, opponent: String, formation: String, kit: String, music: (id) => (id < 10 ? `P${id}` : "") };
    const t = (k, o) => (o ? `${k} ${Object.values(o).join(" ")}` : k);
    const a = player(1), b = { ...a, name: "New", fp: [1, 9, 3], techniques: [] };
    assert.deepEqual(editorDiff.differences("players", a, b, t, names), [
      { label: "editor.name", before: "P1", after: "New" }, { label: "editor.fp", before: "1 → 2", after: "1 → 9" },
    ]);
    assert.deepEqual(editorDiff.differences("players", a, structuredClone(a), t, names), []);
    assert.deepEqual(editorDiff.differences("shops", { id: 1, name: "", items: [1, 2] }, { id: 1, name: "", items: [2, 3] }, t, names), [{ label: "editor.sells", before: "I1", after: "I3" }]);
    const match = { id: 1, number: 1, opponent: 2, level: 3, field: 1, rule: 1, start_half: 1, vs_screen: true, keep_recruited: false, music: 4, script: 5 };
    assert.deepEqual(editorDiff.differences("matches", match, { ...match, music: 5 }, t, names), [{ label: "editor.music", before: "P4", after: "P5" }], "titles");
    assert.deepEqual(editorDiff.differences("matches", match, { ...match, music: 11, field: 2 }, t, names), [
      { label: "editor.music", before: "", after: "editor.fromOther" }, { label: "editor.field", before: "", after: "editor.fromOther" }], "no title");
  });
});

describe("the editor and a game already started (roadmap 4.3.b)", () => {
  test("the techniques changed take the place of the game's in the save", async () => {
    const { taughtSlots } = await import("../src/data/saveEdit.ts");
    const game = [[70, 1], [203, 1], [210, 1], [303, 50]], now = [[311, 1], [203, 1], [210, 1], [303, 1]];
    assert.deepEqual(taughtSlots([70, 203, 210, 303, 61, 59], game, now), [311, 203, 210, 303, 61, 59]);
    assert.equal(taughtSlots([311, 203, 210, 303, 61, 59], game, now), null, "already there");
    assert.equal(taughtSlots([203, 210], game, now), null, "never learned");
    assert.equal(taughtSlots([70, 311], game, now), null, "known twice otherwise");
    assert.equal(taughtSlots([70, 203], game, [[203, 1], [70, 1]]), null, "only in another order");
    assert.equal(taughtSlots([70, 203], game, [[0, 0], [203, 1]]), null, "a technique taken off stays learned");
    assert.deepEqual(taughtSlots([1, 2], [[1, 1], [2, 1]], [[2, 1], [3, 1]]), [3, 2, 0, 0, 0, 0], "moved up a line");
    assert.deepEqual(taughtSlots([1, 2], [[1, 1], [2, 1]], [[3, 1], [1, 1]]), [1, 3, 0, 0, 0, 0]);
    assert.deepEqual(taughtSlots([1, 2], [[1, 1], [2, 1]], [[3, 1], [4, 1]]), [3, 4, 0, 0, 0, 0], "each in its own line");
  });

  test("items left in Japanese are not offered, unless the cartridge is Japanese", () => {
    const { leftoverItems } = editorBook;
    assert.deepEqual([...leftoverItems([{ id: 1, name: "Pointe" }, { id: 2, name: "Triangle" }, { id: 512, name: "友情ポイント" }])], [512]);
    assert.equal(leftoverItems([{ id: 1, name: "おにぎり" }, { id: 2, name: "牛乳" }]).size, 0);
  });
});

describe("src/lib/wiki.ts: the wiki (roadmap 4.10)", () => {
  const points = { money: "Prestige", friendship: "Friendship" };
  const place = (id, name, region, chests = [], exits = []) => ({ id, name, region, map: true, exits: exits.map((to) => ({ to, at: [1, 1] })), chests: chests.map(([item, count]) => ({ item, count, at: null })) });
  const player = (uid, name, spots = []) => ({ uid, name, nickname: "", position: "MF", element: "", female: false, search: null, techniques: [], stats: [], spots: spots.map(([p, at]) => ({ place: p, at })) });
  const item = (id, name, kind = "food") => ({ id, name, kind, value: 0, price: 1 });
  const world = {
    game: "ie2",
    places: [place("a", "Path", "North", [[1, 1], [1, 2], [513, 9]], ["b"]), place("b", "Path", "North"), place("c", "Path", "South"), place("d", "", "South", [], ["x", "b"]), place("e", "", "South")],
    players: [player(1, "Zed", [["a", [5, 5]], ["a", [6, 6]], ["b", null]]), player(2, "Abe"), player(3, "Bob", [["a", [5, 5]]])],
    people: [{ uid: 5, name: "Coach", spots: [{ place: "a", at: [1, 2] }, { place: "a", at: [3, 4] }, { place: "c", at: null }] }],
    items: [item(1, "Bread"), item(2, "Bread"), item(3, "Boots"), item(513, "", "money")],
    shops: [{ id: 7, name: "Shop", items: [3, 3], place: "b" }, { id: 8, name: "Stall", items: [3], place: null }],
    techniques: [{ id: 4, name: "Wall", kind: "block", element: "", tp: 20, power: 60, players: 1 }],
    teams: [{ id: 9, name: "Eleven", captain: 1, formation: "4-4-2", players: [1, 2].map((uid) => ({ uid, name: "", position: "MF", element: "", shirt: uid, at: null })), matches: [] }],
  };

  test("shopPlaces says where the shops of the editor are", async () => {
    const { shopPlaces } = await import("../src/lib/wiki.ts");
    const spots = [...shopPlaces(world)];
    assert.deepEqual(spots.map(([id, s]) => [id, s.place, s.region]), [[7, "Path", "North"]], "a shop without a place is left out");
  });

  test("a shop is said by its street, the district of the town map and its town", async () => {
    const { shopPlaces, spotLine } = await import("../src/lib/wiki.ts");
    const shop = (id, where, more = {}) => ({ id, name: `S${id}`, items: [], place: where, ...more });
    const w = { ...world, places: [place("mr02b08", "Shopping Street", "Tokyo", [], ["mr02i02"]), place("mr02i02", "Sports", "Tokyo", [], ["mr02b08"]), place("mr09b03", "Nara East", "Nara", [], ["mr09i01"]), place("mr09i01", "Shoes", "Nara"), place("mr16b10", "Forest road", "Mount Fuji")],
      shops: [shop(1, "mr02i02", { after: "cybertech" }), shop(5, "mr09i01"), shop(26, "mr16b10"), shop(32, null)] };
    const spots = shopPlaces(w);
    assert.deepEqual([...spots].map(([id, s]) => [id, spotLine(s, "Shops")]), [[1, "Shopping Street, Shops, Tokyo"], [5, "Nara East"], [26, "Forest road, Mount Fuji"]]);
    assert.equal(spots.get(1).after, "cybertech");
  });

  test("technique capability badges distinguish long, chain and block by game and language", async () => {
    const { moveBadge } = await import("../src/lib/wiki.ts");
    assert.equal(moveBadge({ capability: "long" }, "ie2", "fr"), "T");
    assert.equal(moveBadge({ capability: "long" }, "ie2", "en"), "S");
    assert.equal(moveBadge({ capability: "long" }, "ie3", "en"), "L");
    assert.equal(moveBadge({ capability: "chain" }, "ie3", "fr"), "C");
    assert.equal(moveBadge({ capability: "block" }, "ie3", "fr"), "B");
    assert.equal(moveBadge({}, "ie1", "fr"), "");
    const tab = sources("pages/wiki/MovesTab.tsx");
    assert.match(tab, /move\.description/);
    assert.match(tab, /move\.evolution\.map/);
    assert.match(tab, /stage\.uses/);
    assert.match(tab, /stage\.powerBonus/);
    assert.match(tab, /m\.capability === filter\.capability/);
  });

  test("equipment detail preserves signed PE/PT and stats without invented bonuses", async () => {
    const { itemBonuses } = await import("../src/lib/wiki.ts");
    assert.deepEqual(itemBonuses(undefined), []);
    assert.deepEqual(itemBonuses({ bonuses: [0, -5, 6, 0, 7, -2, 0, 0, 1, 200] }), [
      { index: 1, value: -5 }, { index: 2, value: 6 }, { index: 4, value: 7 }, { index: 5, value: -2 }, { index: 8, value: 1 },
    ]);
    assert.deepEqual(itemBonuses({ description: "A synthetic item", bonuses: Array(9).fill(0) }), []);
    const tab = sources("pages/wiki/ItemsTab.tsx");
    assert.match(tab, /detail\.description/);
    assert.match(tab, /wiki\.noEquipmentBonus/);
  });

  test("wiki item pictures use the shared cartridge icon and leave missing sprites alone", async () => {
    const { itemPicture } = await import("../src/lib/wiki.ts");
    const art = { ...world, itemArt: { byItem: { 1: 9, 2: 9, 3: 10 }, images: { 9: "data:image/png;base64,test" } } };
    assert.equal(itemPicture(art, 1), itemPicture(art, 2));
    assert.equal(itemPicture(art, 1), "data:image/png;base64,test");
    assert.equal(itemPicture(art, 3), undefined);
    assert.equal(itemPicture(world, 1), undefined);
  });

  test("the second copy of a technique, which nothing teaches, is left out", async () => {
    const { taughtMoves } = await import("../src/lib/wiki.ts");
    const move = (id, name, kind = "shoot") => ({ id, name, kind });
    const left = taughtMoves({
      techniques: [move(1, "Fire Tornado"), move(2, "Fire Tornado"), move(3, "Ice Fire"), move(4, "Ice Fire"), move(5, "Secret"), move(6, "Fire Tornado", "block")],
      players: [{ techniques: [[1, 5]] }], items: [{ id: 9, kind: "manual", value: 3 }, { id: 10, kind: "manual", value: 4 }, { id: 11, kind: "boots", value: 2 }],
    });
    assert.deepEqual(left.map((m) => m.id), [1, 3, 4, 5, 6], "two that are taught both stay, and one of a name of its own");
  });

  test("of two alike that nobody learns one is left, and the halves of a technique done by two share a line", async () => {
    const { moveLines, taughtMoves } = await import("../src/lib/wiki.ts");
    const move = (id, name, element, players = 1, power = 90) => ({ id, name, kind: "shoot", element, players, power, tp: 30 });
    const all = [move(1, "Double Tornado", "wood"), move(2, "Double Tornado", "wood"), move(3, "Double Tornado", "wood", 1, 50), move(4, "Ice Fire", "fire", 2), move(5, "Ice Fire", "wind", 2), move(6, "Meteor", "fire"), move(7, "Meteor", "wind")];
    const left = taughtMoves({ techniques: all, players: [], items: [] });
    assert.deepEqual(left.map((m) => m.id), [1, 3, 4, 5, 6, 7]);
    assert.deepEqual(moveLines(left).map((l) => l.all.map((m) => m.id)), [[1], [3], [4, 5], [6], [7]], "one that a player does alone stays apart from its namesake");
  });

  test("the picture of a technique prefers its colours to the grass, to the dark and to a white flash", async () => {
    const { tells } = await import("../src/lib/stills.ts");
    const all = (...rgb) => Array.from({ length: 16 }, () => [...rgb, 255]).flat();
    const fire = tells(all(250, 90, 10), 4);
    for (const other of [all(60, 190, 50), all(5, 5, 20), all(255, 255, 250)]) assert.ok(fire > 4 * tells(other, 4));
    const stripes = Array.from({ length: 16 }, (_, i) => [250, i % 2 ? 90 : 20, 10, 255]).flat();
    assert.ok(tells(stripes, 4) > fire, "a surface seen from too near says little");
  });

  test("each item knows its chests and shops, each place who waits and what is sold there", async () => {
    const { indexWorld } = await import("../src/lib/wiki.ts");
    const ix = indexWorld(world, points);
    assert.deepEqual(ix.chests.get(1), [{ place: "a", count: 3 }]);
    assert.deepEqual(ix.sellers.get(3).map((s) => s.id), [7, 8], "a shop is listed once");
    assert.deepEqual(ix.waiting.get("a").map((p) => p.uid), [1, 3], "a player with two points of a place is there once");
    assert.deepEqual([ix.people.get("a"), ix.people.get("b"), ix.people.get("c")].map((l) => l?.map((p) => p.name)), [["Coach"], undefined, ["Coach"]], "a character with two spots of a place is there once");
    assert.deepEqual(ix.counters.get("b").map((s) => s.id), [7]);
    assert.equal(ix.items.get(513), "Prestige");
  });

  test("places of a region that share a name are numbered, one without a name is said by its neighbour", async () => {
    const { indexWorld, placeName } = await import("../src/lib/wiki.ts");
    const ix = indexWorld(world, points);
    const name = (id) => placeName(ix, id, (p) => `beside ${p}`);
    assert.deepEqual(["a", "b", "c", "d", "e", "x"].map(name), ["Path 1", "Path 2", "Path", "beside Path 2", "beside ?", ""]);
  });

  test("a shop's region is said when its name does not say where it is", async () => {
    const { indexWorld, shopRegion } = await import("../src/lib/wiki.ts");
    const ix = indexWorld(world, points);
    const region = (name, at) => shopRegion(ix, { id: 1, name, items: [], place: at });
    assert.deepEqual([region("Shop", "b"), region("Shop - North", "b"), region("Shop", null)], ["North", "", ""]);
  });

  test("the players' grid: its filters, its orders, and no character of the story", async () => {
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const strong = { ...player(4, "Dan"), stats: [[1, 200], [1, 200], [5, 40]], search: [3, 10] };
    const w = { ...world, players: [...world.players, strong, { ...player(6, "Coach"), position: "" }] };
    const ix = indexWorld(w, points), all = { query: "", position: "", element: "", region: "", recruit: false, order: "game" };
    const names = (change) => listedPlayers(w, ix, { ...all, ...change }, (s) => s.toLowerCase()).map((p) => p.name);
    assert.deepEqual(names({}), ["Zed", "Abe", "Bob", "Dan"], "in the order of the game");
    assert.deepEqual(names({ order: "name" }), ["Abe", "Bob", "Dan", "Zed"]);
    assert.deepEqual(names({ order: "strength" })[0], "Dan");
    assert.deepEqual(names({ order: "level" })[0], "Dan", "the ones who join by no level come last");
    assert.deepEqual([names({ recruit: true }), names({ region: "North" }), names({ region: "South" }), names({ query: "be" }), names({ position: "GK" })], [["Zed", "Bob"], ["Zed", "Bob"], [], ["Abe"], []]);
  });

  test("a portrait pending for the old cartridge cannot populate the new cartridge's cache", async () => {
    const { FaceCache } = await import("../src/lib/faceCache.ts");
    const calls = [];
    const cache = new FaceCache((uids, version) => new Promise((resolve) => calls.push({ uids, version, resolve })));
    let old = 0, current = 0, changes = 0;
    const tick = () => new Promise((resolve) => setImmediate(resolve));
    const unsubscribe = cache.subscribe(() => changes++);
    cache.select("old");
    const cancel = cache.request(10, () => old++);
    await tick();
    assert.equal(calls[0].version, "old");
    cache.select("new");
    assert.equal(cache.get(10), undefined);
    cache.request(10, () => current++);
    cancel(); // cleanup of the previous view cannot cancel the new subscriber
    calls[0].resolve({10: "old face"});
    await tick();
    assert.equal(cache.get(10), undefined);
    assert.equal(old, 0);
    assert.equal(calls[1].version, "new");
    calls[1].resolve({10: "new face"});
    await tick();
    assert.equal(cache.get(10), "new face");
    assert.equal(current, 1);
    assert.equal(changes, 2);
    unsubscribe();
  });

  test("wiki requests carry their cartridge code across every delayed reading", () => {
    assert.match(sources("lib/world.ts"), /worldData\(lang, game\)/);
    assert.match(sources("pages/wiki/parts.tsx"), /worldMap\(id, version\)/);
    assert.match(sources("pages/wiki/PlayersTab.tsx"), /worldKits\(teamId, player.uid, player.uid, version\)/);
    assert.equal(sources("pages/wiki/PlayersTab.tsx").match(/<Select data-list/g)?.length, 3); // the controller opens them
    assert.match(sources("pages/wiki/TeamsTab.tsx"), /worldKits\(team.id, player.uid, keeper.uid, version\)/);
    assert.match(sources("components/Theatre.tsx"), /worldScene\(move.id, ours, theirs, version\)/);
  });

  test("visible wiki details follow filters and never show a record outside the list", async () => {
    const { visibleWikiRecord } = await import("../src/lib/wikiNav.ts");
    const a = { id: 1 }, b = { id: 2 };
    assert.equal(visibleWikiRecord([a, b], 2), b);
    assert.equal(visibleWikiRecord([b], 1), b);
    assert.equal(visibleWikiRecord([], 1), undefined);
    for (const tab of ["Moves", "Teams", "Items"]) {
      assert.match(sources(`pages/wiki/${tab}Tab.tsx`), /visibleWikiRecord\(/);
    }
  });

  test("a player of IE3 is shown with their own team before those that borrow them", async () => {
    const { indexWorld } = await import("../src/lib/wiki.ts");
    const side = (id, name, uids) => ({ ...world.teams[0], id, name, players: uids.map((uid) => ({ ...world.teams[0].players[0], uid })) });
    const w = { ...world, game: "ie3", players: [1, 2, 3, 4, 5].map((uid) => player(uid, `P${uid}`)), teams: [side(8, "Kirkwood", [140, 141, 142, 143, 144, 1]), side(14, "Raimon", [1, 2, 3, 4, 5])] };
    assert.deepEqual(indexWorld(w, points).teams.get(1).map((x) => x.name), ["Raimon", "Kirkwood"]);
    assert.deepEqual(indexWorld({ ...w, game: "ie2" }, points).teams.get(1).map((x) => x.name), ["Kirkwood", "Raimon"]);
  });

  test("recruitment costs sort numerically with unknown prices after known ones", async () => {
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const w = { ...world, players: [
      { ...player(1, "A"), search: [8, 0] },
      { ...player(2, "B"), search: [8, 65] },
      { ...player(3, "C"), search: [10, 20] },
      player(4, "D"),
    ] };
    const ix = indexWorld(w, points), filter = { query: "", position: "", element: "", region: "", recruit: false, order: "cost" };
    assert.deepEqual(listedPlayers(w, ix, filter, (s) => s).map((p) => p.uid), [3, 2, 1, 4]);
  });

  test("wiki links clear the destination filter and Back restores the source view", async () => {
    const { rememberWikiFrame, restoreWikiFrame, revealWikiTarget } = await import("../src/lib/wikiNav.ts");
    const playerFilter = { query: "nelly", edition: "fire", order: "name" };
    const kept = new Map([["players", playerFilter], ["moves", { query: "wall", kind: "block" }], ["map.opened", ["North"]]]);
    const frame = rememberWikiFrame({ tab: "players" }, kept);
    revealWikiTarget(kept, { tab: "players", id: 2473 });
    assert.equal(kept.has("players"), false, "the grid filter must not lose the linked record");
    restoreWikiFrame(kept, frame);
    assert.equal(kept.get("players"), playerFilter);
    const map = rememberWikiFrame({ tab: "map", id: "north" }, kept);
    revealWikiTarget(kept, { tab: "moves", id: 4 });
    assert.equal(kept.has("moves"), false);
    restoreWikiFrame(kept, map);
    assert.deepEqual(kept.get("moves"), { query: "wall", kind: "block" });
    assert.deepEqual(kept.get("map.opened"), ["North"]);
    assert.match(sources("pages/Wiki.tsx"), /View key=\{`\$\{at.tab\}:\$\{jump\}:\$\{key\}`\}/);
  });

  test("wiki link focus waits for a virtual selected row without stealing user focus", async () => {
    const { focusWikiSelection } = await import("../src/lib/wikiNav.ts");
    const setup = () => {
      const body = {}, pending = new Map(), focused = [];
      let id = 0, selected = null, keyNav = true;
      const doc = { body, activeElement: body, documentElement: { classList: { contains: () => keyNav } } };
      const button = (name) => ({ focus: (options) => { focused.push([name, options]); doc.activeElement = name; } });
      const fallback = button("first filter");
      const root = { querySelector: (query) => query === "button.selected:not([disabled])" ? selected : fallback };
      const cancel = focusWikiSelection(root, doc, (cb) => { pending.set(++id, cb); return id; }, (frame) => pending.delete(frame));
      const tick = () => { const callbacks = [...pending.values()]; pending.clear(); callbacks.forEach((cb) => cb(0)); };
      return { doc, pending, focused, select: () => { selected = button("selected record"); }, touch: () => { keyNav = false; }, cancel, tick };
    };
    const delayed = setup();
    delayed.tick();
    assert.deepEqual(delayed.focused, [], "the first filter must not win while the selected row mounts");
    delayed.select(); delayed.tick();
    assert.deepEqual(delayed.focused, [["selected record", { preventScroll: true }]]);
    assert.equal(delayed.pending.size, 0);
    const fallback = setup();
    fallback.tick(); fallback.tick();
    assert.deepEqual(fallback.focused, []);
    fallback.tick();
    assert.deepEqual(fallback.focused, [["first filter", { preventScroll: true }]]);
    assert.equal(fallback.pending.size, 0, "the retries are bounded");
    const focusedInput = setup();
    focusedInput.tick(); focusedInput.doc.activeElement = "input"; focusedInput.select(); focusedInput.tick();
    assert.deepEqual(focusedInput.focused, []);
    assert.equal(focusedInput.pending.size, 0);
    const touch = setup(); touch.touch(); touch.tick();
    assert.deepEqual(touch.focused, []);
    const cancelled = setup(); cancelled.tick(); cancelled.cancel(); cancelled.tick();
    assert.deepEqual(cancelled.focused, []);
    assert.equal(cancelled.pending.size, 0);
  });

  test("edition filter keeps the original player availability and includes common players separately", async () => {
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const w = { ...world, players: [{ ...player(1, "A"), edition: "fire" }, { ...player(2, "B"), edition: "ice" }, player(3, "C")] };
    const ix = indexWorld(w, points), all = { query: "", position: "", element: "", region: "", recruit: false, order: "game" };
    const names = (edition) => listedPlayers(w, ix, { ...all, edition }, (s) => s.toLowerCase()).map((p) => p.name);
    assert.deepEqual(names(""), ["A", "B", "C"]);
    assert.deepEqual(names("fire"), ["A"]);
    assert.deepEqual(names("ice"), ["B"]);
    assert.deepEqual(names("shared"), ["C"]);
    const tab = sources("pages/wiki/PlayersTab.tsx");
    assert.match(tab, /hasEditions && <select/);
    assert.match(tab, /wiki\.sharedEditions/);
  });

  test("each player knows their teams, each technique who learns it and its manuals", async () => {
    const { indexWorld } = await import("../src/lib/wiki.ts");
    const w = { ...world, players: [{ ...player(1, "Zed"), techniques: [[4, 12]] }, player(2, "Abe")], items: [{ ...item(20, "Wall", "manual"), value: 4 }] };
    const ix = indexWorld(w, points);
    assert.deepEqual(ix.teams.get(2).map((x) => x.name), ["Eleven"]);
    assert.deepEqual(ix.learners.get(4).map((l) => [l.player.name, l.level]), [["Zed", 12]]);
    assert.deepEqual(ix.manuals.get(4).map((i) => i.id), [20]);
  });

  test("the pins of a map and the players of a pitch never cover each other, and stay inside", async () => {
    const { separate } = await import("../src/lib/wiki.ts");
    const free = (list, [w, h]) => list.every(([x, y], i) => list.every(([u, v], j) => i === j || Math.abs(x - u) >= w - 1 || Math.abs(y - v) >= h - 1));
    const pins = separate([[100, 100], [100, 100], [102, 98], [300, 300], [0, 400]], [40, 40], [400, 400]);
    assert.ok(free(pins, [40, 40]), JSON.stringify(pins));
    assert.deepEqual([pins[3], pins[4]], [[300, 300], [20, 380]]);
    const line = separate([[200, 50], [210, 60], [220, 70]], [130, 46], [800, 300], "y");
    assert.ok(free(line, [130, 46]));
    assert.deepEqual(line.map(([x]) => x), [200, 210, 220], "a line stays in line");
  });

  test("the search finds the wiki's records by the start of a word, a few of each group", async () => {
    const { filterItems } = await import("../src/lib/search.ts");
    const records = Array.from({ length: 9 }, (_, i) => ({ id: `p${i}`, group: "Players", label: `Mark ${i}`, many: true }));
    const list = [...records, { id: "t", group: "Techniques", label: "Fire Mark", hint: "Shoot", many: true }, { id: "x", group: "Techniques", label: "Remarkable", many: true }, { id: "page:wiki", group: "Pages", label: "Wiki" }];
    assert.deepEqual(filterItems(list, "mark").map((i) => i.id), ["p0", "p1", "p2", "p3", "p4", "t"]);
    assert.deepEqual(filterItems(list, "").map((i) => i.id), ["page:wiki"], "nothing typed: the pages and the actions only");
  });

  test("no spare record of an item that is found", async () => {
    const { indexWorld, listedItems } = await import("../src/lib/wiki.ts");
    assert.deepEqual(listedItems(world, indexWorld(world, points)).map((i) => i.id), [1, 3, 513]);
  });

  test("comparison uses cartridge endpoints even without curves and never invents an intermediate delta", async () => {
    const { comparePlayerStats, canCompareIntermediate } = await import("../src/lib/wikiCompare.ts");
    const curve = Array.from({ length: 99 }, (_, i) => Math.floor(i * 100 / 98));
    const a = { ...player(1, "A"), stats: [[40, 100], ...Array.from({ length: 8 }, () => [10, 90])], growth: Array(9).fill(0) };
    const b = { ...player(2, "B"), stats: [[20, 90], [50, 40], ...Array.from({ length: 7 }, () => [20, 70])] };
    const w = { ...world, statCurves: [curve] };
    assert.equal(canCompareIntermediate(w, a, b), false);
    assert.deepEqual(comparePlayerStats(w, a, b, 1)[0], { left: 40, right: 20, delta: 20 });
    assert.deepEqual(comparePlayerStats(w, a, b, 99)[0], { left: 100, right: 90, delta: 10 });
    assert.deepEqual(comparePlayerStats(w, a, b, 50)[0], { left: undefined, right: undefined, delta: undefined });
    const curved = { ...b, growth: Array(9).fill(0) };
    assert.equal(canCompareIntermediate(w, a, curved), true);
    assert.deepEqual(comparePlayerStats(w, a, curved, 50)[0], { left: 70, right: 55, delta: 15 });
    assert.deepEqual(comparePlayerStats(w, a, curved, 50)[1], { left: 50, right: undefined, delta: undefined });
    assert.deepEqual(comparePlayerStats(w, a, { ...b, stats: [] }, 99)[0], { left: 100, right: undefined, delta: undefined });
  });

  test("comparison distinguishes common and unique technique IDs and exact learning levels", async () => {
    const { comparePlayerTechniques } = await import("../src/lib/wikiCompare.ts");
    const a = { ...player(1, "A"), techniques: [[4, 1], [4, 30], [4, 30], [5, 100], [0, 0]] };
    const b = { ...player(2, "B"), techniques: [[4, 20], [6, 100], [5, 45]] };
    assert.deepEqual(comparePlayerTechniques(a, b), { common: [{ id: 4, left: [1, 30], right: [20] }, { id: 5, left: [100], right: [45] }], left: [], right: [{ id: 6, left: [], right: [100] }] });
    assert.deepEqual(comparePlayerTechniques(a, { ...b, techniques: [] }).left.map((m) => m.id), [4, 5]);
    const tab = sources("pages/wiki/PlayersTab.tsx");
    assert.match(tab, /<PlayerComparison player=\{player\}/);
    assert.doesNotMatch(tab, /compareFavorite/);
    const compare = sources("pages/wiki/PlayerComparison.tsx");
    assert.match(tab, /useKept<.*>\("players.compare"/);
    assert.match(compare, /go\(\{ tab: "moves", id: row.id \}\)/);
  });

  test("figure gestures keep rotation continuous across one, two and one touch pointers", async () => {
    const { FigureGesture } = await import("../src/lib/figureGesture.ts");
    const gesture = new FigureGesture(true);
    assert.equal(gesture.start(1, 100, 100, "touch", 1), true);
    assert.equal(gesture.move(1, 110, 100).turn, 10 / 90);
    assert.equal(gesture.start(2, 250, 100, "touch", 1), true);
    assert.equal(gesture.start(3, 300, 100, "touch", 1), false);
    assert.deepEqual(gesture.move(1, 120, 100), { turn: 0, zoom: 130 / 140 });
    assert.deepEqual(gesture.move(2, 260, 100), { turn: 0, zoom: 1 });
    assert.equal(gesture.move(3, 0, 0), null, "untracked fingers cannot jump the rotation");
    gesture.end(2); // up, cancel, or lost capture releases this pointer only
    assert.equal(gesture.active, true);
    assert.deepEqual(gesture.move(1, 125, 100), { turn: 5 / 90 });
    gesture.end(2); // capture loss may follow a pointer-up
    assert.equal(gesture.active, true);
    gesture.end(1);
    assert.equal(gesture.active, false);
    assert.equal(gesture.move(1, 180, 100), null);
  });

  test("figure pinch zoom is bounded and four team kits cannot overlap through zoom", async () => {
    const { FigureGesture, clampFigureZoom, figureZoomForCount, MIN_FIGURE_ZOOM, MAX_FIGURE_ZOOM } = await import("../src/lib/figureGesture.ts");
    const gesture = new FigureGesture(true);
    gesture.start(1, 0, 0, "touch", 1);
    gesture.start(2, 100, 0, "touch", 1);
    assert.deepEqual(gesture.move(2, 400, 0), { turn: 0, zoom: MAX_FIGURE_ZOOM });
    assert.deepEqual(gesture.move(2, 150, 0), { turn: 0, zoom: 1.5 });
    assert.deepEqual(gesture.move(2, 10, 0), { turn: 0, zoom: MIN_FIGURE_ZOOM });
    gesture.clear();
    assert.equal(gesture.active, false);
    gesture.start(4, 10, 10, "touch", 1.2);
    gesture.start(5, 10, 10, "touch", 1.2);
    assert.deepEqual(gesture.move(5, 20, 10), { turn: 0 }, "a coincident pinch establishes its baseline without jumping");
    assert.deepEqual(gesture.move(5, 22, 10), { turn: 0, zoom: 1.44 });
    assert.equal(clampFigureZoom(NaN), 1);
    assert.equal(figureZoomForCount(10, 1), MAX_FIGURE_ZOOM);
    assert.equal(figureZoomForCount(MAX_FIGURE_ZOOM, 4), 1);
    const compare = new FigureGesture(false);
    assert.equal(compare.start(1, 100, 100, "touch", 1), true);
    assert.equal(compare.start(2, 250, 100, "touch", 1), false);
    compare.end(2);
    assert.deepEqual(compare.move(1, 110, 100), { turn: 10 / 90 });
    compare.clear();
    assert.equal(compare.active, false);
    const viewer = sources("components/Figures.tsx");
    assert.match(viewer, /onLostPointerCapture=\{drop\}/);
    assert.match(viewer, /onPointerCancel=\{drop\}/);
    assert.match(viewer, /ArrowLeft/);
    assert.match(sources("pages/wiki/PlayersTab.tsx"), /<Figures[^>]+zoomable/);
    assert.doesNotMatch(sources("pages/wiki/TeamsTab.tsx"), /<Figures[^>]+zoomable/);
    assert.match(sources("styles/wiki.css"), /\.figures-stage\.figure-zoomable\s*\{[^}]*touch-action: none/);
  });

  test("player 3D uses their appropriate kit and falls back only to a readable kit", async () => {
    const { playerKit } = await import("../src/lib/figure.ts");
    const entries = [{ kit: 0, figure: { meshes: [{}] } }, { kit: 1, figure: { meshes: [] } }, { kit: 3, figure: { meshes: [{}] } }];
    assert.equal(playerKit(entries, false).kit, 0);
    assert.equal(playerKit(entries, true).kit, 3);
    assert.equal(playerKit(entries.slice(0, 2), true).kit, 0);
    assert.equal(playerKit(entries, false, 3).kit, 3, "a real explicit variant is not replaced by the home kit");
    assert.equal(playerKit(entries, true, 0).kit, 0, "even a keeper may preview a readable outfield kit");
    assert.equal(playerKit(entries, false, 1).kit, 0, "an empty kit is not selectable");
    assert.equal(playerKit(entries, true, 2).kit, 3, "a missing variant retains the usual keeper fallback");
    assert.equal(playerKit(entries, false, 99).kit, 0);
    assert.equal(playerKit([], false, 0), undefined);
  });

  test("a 3D figure is read as Rust sends it, and its size measured", async () => {
    const { readFigure, readKits, reach, posed, jointsAt, momentOf } = await import("../src/lib/figure.ts");
    const corners = [[0, 1, 2, 0, 1, 0, 0.25, 0.5], [4, 9, 2, 0, 1, 0, 1, 1], [0, 3, 5, 0, 1, 0, 0, 0]];
    const real = (v) => new Uint32Array(new Float32Array([v]).buffer)[0], joint = (x) => [1, 0, 0, 0, 1, 0, 0, 0, 1, x, 0, 0].map(real);
    // One mesh, one joint; it waits on one picture, and shoots in three, one a second.
    const words = [1, 1, 2, 1, 1, 0b0110, 3, 0xff070809, ...corners.flatMap((c) => [0, ...c.map(real)]), 0, real(2), 1, ...joint(0), 2, real(1), 3, ...[0, 2, 6].flatMap(joint)];
    const d = new DataView(new Uint32Array(words).buffer);
    const figure = readFigure(d.buffer), [mesh, ...others] = figure.meshes;
    assert.equal(others.length, 0);
    assert.deepEqual([mesh.width, mesh.height, mesh.repeat, mesh.flip, [...mesh.rgba], [...mesh.corners], [...mesh.joints]], [1, 1, [false, true], [true, false], [9, 8, 7, 255], corners.flat(), [0, 0, 0]]);
    const x = (kind, seconds) => posed(mesh, jointsAt(figure, kind, seconds))[0];
    assert.deepEqual([x(0, 9), x(2, 0), x(2, 0.5), x(2, 1.5), x(2, 2), x(2, 2.5), x(2, 3.5)], [0, 0, 1, 4, 6, 0, 1], "a shot, a moment of waiting, and again");
    assert.equal(x(1, 1), 0, "a movement it does not have: it waits");
    assert.deepEqual(momentOf({ kind: 1, rate: 2, frames: 5 }, 2.25), [0, 1, 0.5], "a run goes on from its first picture");
    const kits = new Uint8Array(8 + d.byteLength);
    new DataView(kits.buffer).setUint32(0, 2, true); new DataView(kits.buffer).setUint32(4, d.byteLength, true); kits.set(new Uint8Array(d.buffer), 8);
    assert.deepEqual(readKits(kits.buffer), [{ kit: 2, figure }]);
    for (let n = 0; n < d.byteLength; n++) assert.throws(() => readFigure(d.buffer.slice(0, n)), /Invalid figure/);
    const huge = d.buffer.slice(0); new DataView(huge).setUint32(24, 0xffffffff, true);
    assert.throws(() => readFigure(huge), /Invalid figure/);
    const short = kits.buffer.slice(0); new DataView(short).setUint32(4, d.byteLength - 4, true);
    assert.throws(() => readKits(short), /Invalid (figure|kit)/);
    const long = kits.buffer.slice(0); new DataView(long).setUint32(4, d.byteLength + 4, true);
    assert.throws(() => readKits(long), /Invalid kit/);
    const twice = new Uint8Array(kits.length * 2); twice.set(kits); twice.set(kits, kits.length);
    assert.throws(() => readKits(twice.buffer), /Invalid kit/);
    const astray = d.buffer.slice(0); new DataView(astray).setUint32(32, 1, true);
    assert.throws(() => readFigure(astray), /Invalid figure/, "a corner held by no joint");
    assert.deepEqual(reach([mesh.corners]), { low: 1, high: 9, wide: 5, middle: [2, 3.5] });
  });

  test("a scene is read as Rust sends it, and its moments found", async () => {
    const { readScene, frameAt } = await import("../src/lib/scene.ts");
    const real = (v) => new Uint32Array(new Float32Array([v]).buffer)[0], reals = (...v) => v.map(real);
    const camera = [0, 1, 2].flatMap((k) => reals(k, 0, 0, 0, 0, 0, 0, 1, 0));
    const corner = [0, ...reals(1, 2, 3, 0.5, 0.25), 0x010000ff], looks = [...reals(1, 1, 1, 0.5, 1, 1, 0, 1, 0, 0), 0];
    const words = [2, 2, real(0.5), 1, real(0.5), ...camera, 1, 1, 1, 0x80112233, 1, /* object */ 0, 1, 1, 1, 0, 0, 0xffffffff, 0b010001, 1, ...corner, ...reals(1, 0, 0, 0, 1, 0, 0, 0, 1, 7, 8, 9), ...looks];
    const s = readScene(new Uint32Array(words).buffer), [thing] = s.things;
    assert.deepEqual([s.parts, s.seconds, s.pictures[0].soft], [[{ from: 0, frames: 2, lasts: 0.5 }, { from: 2, frames: 1, lasts: 0.5 }], 0.5, true]);
    assert.deepEqual([[...thing.shown], [...thing.meshes[0].corners], thing.states[9], thing.pictures[22]], [[0, 0, 0xffffffff], [1, 2, 3, 0.5, 0.25, 1, 0, 0, 1, 0, 0, 0], 7, 0]);
    assert.equal(s.wide, false);
    // A mesh of the 3DS with a dark line around it: each corner also has its normal.
    const at = words.indexOf(0b010001), lined = words.slice(); lined[at] |= 1 << 23 | 1 << 22; lined.splice(at + 2 + corner.length, 0, 0x0081007f);
    const other = readScene(new Uint32Array(lined).buffer);
    assert.deepEqual([other.wide, [...other.things[0].meshes[0].corners].slice(9)], [true, [1, 0, -1]]);
    assert.deepEqual([frameAt(s, 0.25), frameAt(s, 9)], [[0, 1, 0.5], [2, 2, 0]]);
    for (let n = 0; n < words.length; n++) assert.throws(() => readScene(new Uint32Array(words.slice(0, n)).buffer), /Invalid scene/);
    const huge = words.slice(); huge[0] = 0xffffffff;
    assert.throws(() => readScene(new Uint32Array(huge).buffer), /Invalid scene/);
    const badPicture = words.slice(); badPicture[badPicture.length - 1] = 2;
    assert.throws(() => readScene(new Uint32Array(badPicture).buffer), /Invalid scene/);
    assert.throws(() => readScene(new Uint8Array(5).buffer), /Invalid scene/);
    assert.throws(() => readScene(new Uint32Array([...words, 0]).buffer), /Invalid scene/);
  });

  test("3D previews honor launcher motion preference and expose missing or unreadable scenes", () => {
    const theatre = sources("components/Theatre.tsx"), figures = sources("components/Figures.tsx");
    assert.match(theatre, /motionReduced\(\)/);
    assert.match(figures, /motionReduced\(\)/);
    assert.match(theatre, /readScene\(b\)/);
    assert.match(theatre, /\.catch\(/);
    assert.match(theatre, /wiki\.noTechnique3d/);
    assert.match(theatre, /wiki\.technique3dFailed/);
  });

  test("the players waiting at the same point share a pin", async () => {
    const { spotsOf } = await import("../src/lib/wiki.ts");
    assert.deepEqual(spotsOf("a", world.players).map((s) => [s.at, s.players.map((p) => p.uid)]), [[[5, 5], [1, 3]], [[6, 6], [1]]]);
    assert.deepEqual(spotsOf("b", world.players), [], "no pin without a position");
  });

  test("playerLabel appends team name in parentheses only when present", async () => {
    const { playerLabel } = await import("../src/lib/wiki.ts");
    assert.equal(playerLabel("Axel Blaze", "Raimon"), "Axel Blaze (Raimon)");
    assert.equal(playerLabel("Axel Blaze", "Kirkwood"), "Axel Blaze (Kirkwood)");
    assert.equal(playerLabel("Axel Blaze", ""), "Axel Blaze");
    assert.equal(playerLabel("Axel Blaze"), "Axel Blaze");
  });

  test("IE3 zero-stat placeholders merge only with one real form, or hide without inventing an ambiguous redirect", async () => {
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const zero = (uid, name, extra = {}) => ({ ...player(uid, name), element: "fire", stats: Array.from({ length: 9 }, () => [0, 0]), ...extra });
    const real = (uid, name, extra = {}) => ({ ...player(uid, name), element: "fire", stats: Array.from({ length: 9 }, () => [25, 50]), techniques: [[4, 5]], ...extra });
    const ambiguous = zero(3, "Two forms");
    const players = [
      zero(1, "Unique"), real(2, "Unique"),
      ambiguous, real(4, "Two forms"), real(5, "Two forms", { techniques: [[4, 10]] }),
      zero(6, "Has team"), real(7, "Has team"),
      zero(8, "Has location", { spots: [{ place: "a", at: null }] }), real(9, "Has location"),
      zero(10, "Has price", { search: [8, 65] }), real(11, "Has price"),
      zero(12, "Has relation", { recruitment: "relations", relationLinks: [2] }), real(13, "Has relation"),
      zero(14, "Has condition", { relationConditions: ["Synthetic condition"] }), real(15, "Has condition"),
      zero(16, "Different edition", { edition: "fire" }), real(17, "Different edition", { edition: "ice" }),
      zero(18, "Different position", { position: "GK" }), real(19, "Different position"),
      zero(20, "Different gender", { female: true }), real(21, "Different gender"),
      zero(22, "Not all zero", { stats: [[0, 1], ...Array.from({ length: 8 }, () => [0, 0])] }), real(23, "Not all zero"),
      zero(24, "Incomplete stats", { stats: [[0, 0]] }), real(25, "Incomplete stats"),
      zero(26, "Generic"), zero(27, "Generic"),
      zero(28, "Uncertain"), real(29, "Uncertain", { stats: Array.from({ length: 9 }, () => [0, 0]) }),
      zero(30, "Only one compatible"), real(31, "Only one compatible"), real(32, "Only one compatible", { position: "GK" }),
    ];
    const team = { id: 8, name: "Real team", captain: 6, formation: "4-4-2", players: [{ uid: 6, name: "Has team", position: "MF", element: "fire", shirt: 1, at: null }], matches: [] };
    const w = { ...world, game: "ie3", players, teams: [team] };
    const ix = indexWorld(w, points);
    assert.deepEqual(ix.roster.map((p) => p.uid), players.map((p) => p.uid).filter((uid) => uid !== 1 && uid !== 3));
    assert.equal(ix.players.get(1).uid, 2);
    assert.equal(ix.players.get(1).techniques.length, 1);
    assert.deepEqual(ix.players.get(1).stats[0], [25, 50]);
    assert.equal(ix.players.get(3), ambiguous, "no redirection to one of two playable forms");
    const filter = { query: "two forms", position: "", element: "", region: "", recruit: false, order: "game" };
    assert.deepEqual(listedPlayers(w, ix, filter, (s) => s.toLowerCase()).map((p) => p.uid), [4, 5]);
    const ds = indexWorld({ ...w, game: "ie2" }, points);
    assert.ok(ds.roster.some((p) => p.uid === 1));
    assert.ok(ds.roster.some((p) => p.uid === 3));
  });

  test("empty duplicate player merges cleanly into unique move-bearing record without collapsing distinct players", async () => {
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const teamA = { id: 1, name: "Raimon", captain: 10, formation: "4-4-2", players: [{ uid: 10, name: "Nelly", position: "FW", element: "fire", shirt: 1, at: null }], matches: [] };
    const teamB = { id: 2, name: "Kirkwood", captain: 21, formation: "4-4-2", players: [{ uid: 21, name: "Axel", position: "FW", element: "fire", shirt: 10, at: null }], matches: [] };
    const teamC = { id: 3, name: "NPC Club", captain: 11, formation: "4-4-2", players: [{ uid: 11, name: "Nelly", position: "FW", element: "fire", shirt: 2, at: null }], matches: [] };
    const w = {
      ...world,
      teams: [teamA, teamB, teamC],
      players: [
        // Nelly: one playable with moves, one empty duplicate with extra spot, nickname, alias and team (no stats)
        { ...player(10, "Nelly Raimon", [["a", [1, 2]]]), position: "FW", element: "fire", female: true, techniques: [[4, 5]] },
        { ...player(11, "Nelly Raimon", [["b", [3, 4]]]), position: "FW", element: "fire", female: true, nickname: "Manager", aliases: ["Natsumi"], profile: "Synthetic profile", techniques: [], stats: [] },
        // Axel: two move-bearing versions on different teams -> must NOT merge
        { ...player(20, "Axel Blaze"), position: "FW", element: "fire", techniques: [[4, 1]] },
        { ...player(21, "Axel Blaze"), position: "FW", element: "fire", techniques: [[4, 10]] },
        // Two empty duplicates with same name -> must NOT merge
        { ...player(30, "Scout"), position: "MF", techniques: [] },
        { ...player(31, "Scout"), position: "MF", techniques: [] },
        // Incompatible duplicate (different gender/position) -> must NOT merge
        { ...player(40, "Sam"), position: "GK", element: "earth", techniques: [[4, 3]] },
        { ...player(41, "Sam"), position: "FW", element: "wind", techniques: [] },
        // Conflicting non-empty stats with no teams -> must NOT merge
        { ...player(50, "Jude"), position: "MF", element: "wind", techniques: [[4, 8]], stats: [[10, 99]] },
        { ...player(51, "Jude"), position: "MF", element: "wind", techniques: [], stats: [[20, 80]] },
        // Empty primary nickname + "???" duplicate nickname -> must NOT propagate "???"
        { ...player(60, "Celia"), position: "MF", element: "wind", female: true, nickname: "", techniques: [[4, 2]], stats: [[5, 50]] },
        { ...player(61, "Celia"), position: "MF", element: "wind", female: true, nickname: "???", techniques: [], stats: [[5, 50]] },
      ],
    };
    const ix = indexWorld(w, points);
    assert.deepEqual(ix.roster.map((p) => p.uid), [10, 20, 21, 30, 31, 40, 41, 50, 51, 60]);
    // Deep link to duplicate uid resolves to merged primary
    const merged = ix.players.get(11);
    assert.equal(merged.uid, 10);
    assert.equal(merged.nickname, "Manager");
    assert.equal(merged.profile, "Synthetic profile");
    assert.deepEqual(merged.aliases, ["Natsumi"]);
    assert.deepEqual(merged.spots.map((s) => s.place), ["a", "b"]);
    assert.deepEqual(ix.teams.get(10).map((t) => t.name), ["Raimon", "NPC Club"]);
    assert.deepEqual(ix.waiting.get("b").map((p) => p.uid), [10]);
    // Placeholder nickname must not leak into merged primary or aliases
    assert.equal(ix.players.get(60).nickname, "");
    assert.equal(ix.players.get(60).aliases, undefined);
    assert.equal(ix.players.get(61).uid, 60);
    // Search matches by alias and nickname
    const all = { query: "", position: "", element: "", region: "", recruit: false, order: "game" };
    assert.deepEqual(listedPlayers(w, ix, { ...all, query: "natsumi" }, (s) => s.toLowerCase()).map((p) => p.uid), [10]);
    assert.deepEqual(listedPlayers(w, ix, { ...all, query: "manager" }, (s) => s.toLowerCase()).map((p) => p.uid), [10]);
  });

  test("base stat preview uses the cartridge percentage and does not invent a missing curve", async () => {
    const { previewStats } = await import("../src/lib/wiki.ts");
    const curve = Array.from({ length: 99 }, (_, i) => Math.floor(i * 100 / 98));
    const statCurves = [curve, curve];
    const p = { stats: [[40, 121], [103, 102], ...Array.from({ length: 7 }, () => [10, 90])], growth: Array(9).fill(1) };
    assert.deepEqual(previewStats({ statCurves }, p, 1), [40, 103, ...Array(7).fill(10)]);
    assert.deepEqual(previewStats({ statCurves }, p, 50), [80, undefined, ...Array(7).fill(50)]);
    assert.deepEqual(previewStats({ statCurves }, p, 99), [121, 102, ...Array(7).fill(90)]);
    assert.equal(previewStats({ statCurves }, { ...p, growth: [0] }, 50), undefined);
    assert.equal(previewStats({ statCurves }, { ...p, growth: Array(9).fill(5) }, 50), undefined);
    assert.equal(previewStats({}, p, 50), undefined);
    assert.equal(previewStats({ statCurves }, p, 100), undefined);
    const tab = sources("pages/wiki/PlayersTab.tsx");
    assert.match(tab, /previewStats\(world, player, level\)/);
    assert.match(sources("pages/wiki/PlayerComparison.tsx"), /comparePlayerStats\(world, player, other, at\)/);
    assert.match(tab, /type="range" min=\{1\} max=\{99\}/);
  });

  test("recruit notebook is edition-local, deduplicated and never invents prices", async () => {
    const { readNotebook, saveNotebook, favoritePlayers, toggleNotebook, recruitmentBudget } = await import("../src/lib/recruitNotebook.ts");
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const data = new Map(), storage = { getItem: (key) => data.get(key) ?? null, setItem: (key, value) => data.set(key, value) };
    saveNotebook("BEEF", [10, 10, 11, 12, 0, -4, 65536, 1.5], storage);
    saveNotebook("BEBF", [20], storage);
    assert.deepEqual(readNotebook("BEEF", storage), [10, 11, 12]);
    assert.deepEqual(readNotebook("BEBF", storage), [20]);
    assert.deepEqual(readNotebook("YEEF", storage), []);
    data.set("ie.wiki.recruitNotebook.bad", "{not JSON");
    assert.deepEqual(readNotebook("bad", storage), []);
    const w = { ...world, players: [
      { ...player(10, "Recruit", [["a", [1, 2]]]), position: "FW", techniques: [[4, 5]], search: [8, 65] },
      { ...player(11, "Recruit", [["a", [1, 2]]]), position: "FW", techniques: [], stats: [] },
      { ...player(12, "Mystery", [["b", null]]), search: [8, 0] },
      player(20, "Story starter"),
    ] };
    const ix = indexWorld(w, points), stored = [10, 11, 12, 20, 99];
    const favorites = favoritePlayers(ix, stored);
    assert.deepEqual([...favorites], [10, 12, 20]);
    assert.deepEqual(recruitmentBudget(ix, favorites), { recruitable: 2, knownCost: 65, unknownCost: 1 });
    assert.deepEqual(toggleNotebook(ix, stored, 10), [12, 20, 99], "remove every saved alias of the same visible player");
    assert.deepEqual(toggleNotebook(ix, [12, 20, 99], 11), [12, 20, 99, 10]);
    const filter = { query: "", position: "", element: "", region: "", recruit: true, favoriteOnly: true, order: "game" };
    assert.deepEqual(listedPlayers(w, ix, filter, (s) => s, favorites).map((p) => p.uid), [10, 12]);
    assert.deepEqual(listedPlayers(w, ix, { ...filter, recruit: false }, (s) => s, favorites).map((p) => p.uid), [10, 12, 20]);
  });

  test("recruit planner marks are manual, edition-local, aliased and budget the pending roles only", async () => {
    const { readNotebook, saveNotebook, favoritePlayers, readRecruitMarks, saveRecruitMarks, markedRecruits, toggleRecruitMark, recruitmentPlan } = await import("../src/lib/recruitNotebook.ts");
    const { indexWorld, listedPlayers } = await import("../src/lib/wiki.ts");
    const data = new Map(), storage = { getItem: (key) => data.get(key) ?? null, setItem: (key, value) => data.set(key, value) };
    saveNotebook("BEBF", [10, 11, 12, 20], storage);
    saveRecruitMarks("BEBF", [11, 11, -1, 0, 1.5, 65536, 20, 99], storage);
    saveRecruitMarks("BEEF", [12], storage);
    assert.deepEqual(readRecruitMarks("BEBF", storage), [11, 20, 99]);
    assert.deepEqual(readRecruitMarks("BEEF", storage), [12]);
    assert.deepEqual(readRecruitMarks("YEEF", storage), []);
    data.set("ie.wiki.recruitMarks.bad", "{invalid JSON");
    assert.deepEqual(readRecruitMarks("bad", storage), []);
    assert.deepEqual(readNotebook("BEBF", storage), [10, 11, 12, 20], "marks do not rewrite favorites");
    const w = { ...world, players: [
      { ...player(10, "Recruit", [["a", [1, 2]]]), position: "FW", techniques: [[4, 5]], search: [8, 65] },
      { ...player(11, "Recruit", [["a", [1, 2]]]), position: "FW", techniques: [], stats: [] },
      { ...player(12, "Mystery", [["b", null]]), position: "GK", search: [8, 0] },
      { ...player(13, "Another", [["a", [3, 4]]]), position: "DF", search: [3, 20] },
      player(20, "Story starter"),
    ] };
    const ix = indexWorld(w, points), favorites = favoritePlayers(ix, [10, 11, 12, 13, 20]);
    const marked = markedRecruits(ix, readRecruitMarks("BEBF", storage));
    assert.deepEqual([...marked], [10], "alias resolves, story member and missing UID ignored");
    assert.deepEqual(recruitmentPlan(ix, new Set([10, 11, 12, 13, 20]), marked), {
      total: 3, completed: 1, remaining: 2, knownCost: 20, unknownCost: 1, positions: { GK: 1, DF: 1, MF: 0, FW: 0 },
    });
    assert.deepEqual(toggleRecruitMark(ix, [10, 11, 20], 11), [20], "unmark removes aliases together");
    assert.deepEqual(toggleRecruitMark(ix, [10, 11], 20), [10, 11], "unmapped story member does not become a recruit mark");
    assert.deepEqual(toggleRecruitMark(ix, [], 99), []);
    const filter = { query: "", position: "", element: "", region: "", recruit: false, favoriteOnly: true, order: "game" };
    assert.deepEqual(listedPlayers(w, ix, { ...filter, plan: "pending" }, (s) => s, favorites, marked).map((p) => p.uid), [12, 13]);
    assert.deepEqual(listedPlayers(w, ix, { ...filter, plan: "done" }, (s) => s, favorites, marked).map((p) => p.uid), [10]);
    assert.deepEqual(listedPlayers(w, ix, { ...filter, favoriteOnly: false, plan: "done" }, (s) => s, favorites, marked).map((p) => p.uid), [10, 12, 13, 20]);
    assert.deepEqual(recruitmentPlan(ix, new Set([12, 13]), marked).completed, 0, "unbookmark does not delete or count a mark");
    assert.equal(recruitmentPlan(ix, favorites, marked).completed, 1, "rebookmark keeps the mark");
    assert.match(sources("pages/wiki/PlayersTab.tsx"), /checked=\{marked.has\(player.uid\)\}/);
    assert.match(sources("data/source.ts"), /wikiOffered: boolean = true;/);
  });

  test("direct relations keep condition text and resolve merged players without self or duplicate links", async () => {
    const { indexWorld, relatedPlayers } = await import("../src/lib/wiki.ts");
    const w = { ...world, players: [
      { ...player(10, "Recruit"), position: "FW", techniques: [[4, 5]], relationLinks: [20, 21, 10, 11], relationConditions: ["Condition one"] },
      { ...player(11, "Recruit"), position: "FW", techniques: [], stats: [], relationLinks: [20, 99], relationConditions: ["Condition one", "Condition two"], recruitment: "relations" },
      { ...player(20, "Friend"), position: "FW", techniques: [[4, 8]] },
      { ...player(21, "Friend"), position: "FW", techniques: [], stats: [] },
    ] };
    const ix = indexWorld(w, points);
    const recruit = ix.players.get(10);
    assert.deepEqual(recruit.relationConditions, ["Condition one", "Condition two"]);
    assert.equal(recruit.recruitment, "relations");
    assert.deepEqual(relatedPlayers(ix, recruit).map((p) => p.uid), [20]);
  });

  test("the wiki is a Solo page, and every key it uses is there in the six languages", () => {
    const nav = sources("components/Nav.tsx");
    assert.match(nav, /wikiOffered \? \[\["wiki", "map"\]/, "one switch shows or hides it");
    assert.match(sources("data/source.ts"), /const trying: boolean = .*env\?\.DEV === true && .*VITE_IE_TRIALS === "1";/, "only the development launcher, when asked");
    assert.ok(!nav.slice(nav.indexOf("export const multiPages")).includes('"wiki"'));
    const files = ["Wiki.tsx", ...["Map", "Players", "Teams", "Moves", "Items"].map((x) => `wiki/${x}Tab.tsx`)];
    const keys = files.flatMap((f) => [...sources(`pages/${f}`).matchAll(/"wiki\.(\w+)"/g)]).map((m) => m[1]);
    for (const l of ["en", "fr", "it", "es", "de", "ja"]) {
      const w = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${l}.json`), "utf8")).wiki;
      for (const k of keys) assert.ok(w[k] ?? w[`${k}_other`], `${l}: wiki.${k}`);
    }
  });
});

describe("src/lib/nativeMods.ts", () => {
  beforeEach(() => harness.resetStorage());
  const native = (extra = {}) => ({ id: "x", version: "1", apiVersion: 1, platforms: ["windows"], hooks: [], dependencies: [], hash: "abc", ...extra });

  test("the trust warning shows once per build of a mod, and never for a blocked one", () => {
    const m = { id: "x", name: "X", description: "", version: "1", author: "", enabled: false, native: native() };
    assert.ok(nativeModsLib.needsTrustPrompt(m, true));
    assert.ok(!nativeModsLib.needsTrustPrompt(m, false));
    assert.ok(!nativeModsLib.needsTrustPrompt({ ...m, native: undefined }, true));
    nativeModsLib.trustNative("abc");
    assert.ok(nativeModsLib.nativeTrusted("abc"));
    assert.ok(!nativeModsLib.needsTrustPrompt(m, true));
    // A new build (another hash) asks again.
    assert.ok(nativeModsLib.needsTrustPrompt({ ...m, native: native({ hash: "def" }) }, true));
    const blocked = { ...m, native: native({ hash: "zzz", problem: "apiNewer" }) };
    assert.ok(nativeModsLib.nativeBlocked(blocked) && !nativeModsLib.needsTrustPrompt(blocked, true));
  });

  test("unmet dependencies, the mock's refusal and the error text", async () => {
    const m = { id: "x", name: "X", description: "", version: "1", author: "", enabled: false,
      native: native({ dependencies: [{ id: "a", version: "", state: "ok" }, { id: "b", version: "1.2", state: "missing" }] }) };
    assert.deepEqual(nativeModsLib.unmetDependencies(m).map((d) => d.id), ["b"]);
    const t = (k, o) => (k === "errors.mods.nativeBlocked" ? `blocked ${o.id}: ${o.problem}` : k === "mods.native.problem.apiNewer" ? "newer" : o?.defaultValue ?? k);
    assert.equal(errors.errorText(new Error(JSON.stringify({ code: "mods.nativeBlocked", params: { id: "x", problem: "apiNewer" } })), t), "blocked x: newer");
    const page = readFileSync(join(srcDir, "pages", "Mods.tsx"), "utf8");
    for (const s of ["mods.native.badge", "NativeDetails", "nativeBlocked(", "mods.native.depsWarn"]) assert.ok(page.includes(s), s);
    const fr = JSON.parse(readFileSync(join(srcDir, "i18n", "locales", "fr.json"), "utf8")).mods.native;
    assert.ok(/n’installe que des mods de sources de confiance/.test(fr.trustText), "French says « tu »");
  });
});

// ---------- Community languages (src/i18n/catalog.ts) ----------

describe("community languages", () => {
  const { readLanguage, textsOf, authorsOf, nested, outdated, record } = i18nCatalog;
  const english = textsOf({ home: { play: "Play", by: "By {{name}}", old: "Old" }, saves: { count_one: "{{count}} save", count_other: "{{count}} saves" } });

  test("a text that is missing, empty or has other variables is left to English, and counted so", () => {
    const pl = textsOf({ _meta: { authors: ["someone"] }, home: { play: "Graj", by: "Autor {{imie}}", old: " " }, gone: "x", toString: "x" });
    const r = readLanguage("pl", pl, english);
    assert.deepEqual(r.usable, { "home.play": "Graj" });
    assert.deepEqual(r.badVariables, ["home.by"]);
    assert.deepEqual(r.unknown, ["gone", "toString"]);
    assert.deepEqual(r.missing, ["home.by", "home.old", "saves.count_one", "saves.count_other"]);
    assert.equal(r.done, 25, "one of four texts, plural forms counted as one");
    assert.deepEqual(nested(r.usable), { home: { play: "Graj" } });
  });

  test("a plural form left out takes the language's own general form", () => {
    const r = readLanguage("pl", { "saves.count_one": "{{count}} zapis", "saves.count_few": "{{count}} zapisy", "saves.count_other": "{{count}} zapisów" }, english);
    assert.equal(r.usable["saves.count_few"], "{{count}} zapisy");
    assert.equal(r.usable["saves.count_many"], "{{count}} zapisów");
    assert.deepEqual(r.unknown, []);
  });

  test("a changed English text is noticed until the translation changes too, or is read again", () => {
    const pl = { "home.play": "Graj", "home.old": "Stary" };
    const sources = record("pl", pl, english, {});
    assert.deepEqual(outdated("pl", pl, english, sources), []);
    const later = { ...english, "home.play": "Play now" };
    assert.deepEqual(outdated("pl", pl, later, sources), ["home.play"]);
    assert.deepEqual(outdated("pl", pl, later, record("pl", pl, later, sources)), ["home.play"], "recording alone does not hide it");
    assert.deepEqual(outdated("pl", pl, later, record("pl", pl, later, sources, ["home.play"])), []);
    const redone = { ...pl, "home.play": "Graj teraz" };
    assert.deepEqual(outdated("pl", redone, later, record("pl", redone, later, sources)), []);
  });

  test("the check reports a language made of one bare file, without an error", () => {
    const lines = i18nCheck.communityReport("nl", { home: { play: "Spelen" } }, { home: { play: "Play", stop: "Stop" } }, undefined, true).join("\n");
    assert.match(lines, /nl\.json\s+50 %\s+community, by \?: 1 in English/);
    assert.match(lines, /To translate \(1\)\n  home\.stop\n    English: Stop/);
  });

  test("every community file has a language code as its name, and its translators GitHub names", () => {
    const project = ["en", "fr", "it", "ja", "es", "de"];
    const community = readdirSync(join(srcDir, "i18n", "locales")).map((f) => f.replace(".json", "")).filter((c) => !project.includes(c));
    for (const code of community) {
      assert.doesNotThrow(() => new Intl.DisplayNames([code], { type: "language" }).of(code), code);
      authorsOf(JSON.parse(readFileSync(join(srcDir, "i18n", "locales", `${code}.json`), "utf8"))).forEach((a) => assert.match(a, /^[\w-]+$/));
    }
  });
});

// ---------- Saves race guards and quick-saves deduplication ----------

describe("saves race guards and quick-saves UI", () => {
  test("useSaves guards deleted, damaged, and quick-save loads against stale responses and resets on game switch", () => {
    const src = sources("app/useSaves.tsx");
    for (const [loader, setter] of [
      ["loadDeletedSaves", "setDeletedSaves"],
      ["loadDamagedSaves", "setDamaged"],
      ["loadStates", "setStates"],
    ]) {
      const block = src.match(new RegExp(`${loader}\\(code\\)\\.then\\([^\\n]*\\n\\s*\\.catch\\([^\\n]*\\}\\);`));
      assert.ok(block, `${loader} call missing`);
      assert.equal((block[0].match(/mine === filesRead\.current/g) ?? []).length, 2, `${loader} must guard both .then and .catch`);
      assert.equal((block[0].match(new RegExp(`\\b${setter}\\(`, "g")) ?? []).length, 2, `${loader} must update ${setter} in both .then and .catch`);
    }
    const reset = src.match(/useEffect\(\(\) => \{[\s\S]*?\}, \[game\.id\]\);/);
    assert.ok(reset, "game.id reset effect missing");
    assert.match(reset[0], /filesRead\.current\+\+/);
    assert.match(reset[0], /setStates\(null\)/);
    assert.match(reset[0], /setDamaged\(\[\]\)/);
    assert.match(reset[0], /setDeletedSaves\(null\)/);
  });

  test("NoSave3ds avoids rendering saves.states.button twice when quick > 0", () => {
    const src = sources("pages/Saves.tsx");
    const noSave3ds = src.slice(src.indexOf("export function NoSave3ds"));
    assert.match(noSave3ds, /<QuickSavesOnly count=\{quick\} onOpen=\{\(\) => onFiles\("states"\)\} \/>/);
    assert.match(noSave3ds, /\{!quick && states > 0 && <Sk[^>]*onClick=\{\(\) => onFiles\("states"\)\}>\{t\("saves\.states\.button"/);
    assert.equal((noSave3ds.match(/saves\.states\.button/g) ?? []).length, 1);
  });

  test("MatchesTab autoScript checks the IE3 4-a-side rule bucket threshold", () => {
    const src = sources("pages/editor/MatchesTab.tsx");
    assert.match(src, /m\.opponent === was\.opponent && \(m\.rule >= 80\) === \(was\.rule >= 80\)/);
  });
});

describe("Edition-bound editor requests", () => {
  test("DS edits and direct save read/write/restore carry exact selected code", async () => {
    const saveEdit = await import("../src/data/saveEdit.ts");
    harness.resetInvoke(async () => null);
    await source.editorData("BEBF");
    assert.deepEqual(harness.invokeCalls.at(-1), {cmd: "editor_data", args: {expectedCode: "BEBF"}});
    await source.editorSave([], [], [], [], [], [], [], [], "BEBF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEBF");
    await saveEdit.readSave("test.sav", "fr", "BEBF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEBF");
    await saveEdit.writeSave("test.sav", {}, "fr", "BEBF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEBF");
    await source.restoreBackup("test/1.sav", "BEBF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEBF");
    harness.resetInvoke();
  });
});

describe("Edition-bound mod actions", () => {
  test("picker, list, native hash, load order, trash and translation keep the original edition", async () => {
    harness.resetInvoke(async () => null);
    await source.loadMods("BEEF");
    assert.deepEqual(harness.invokeCalls.at(-1), {cmd: "list_mods", args: {expectedCode: "BEEF"}});
    await source.setModEnabled("a", true, "BEEF", "approved-local-hash");
    assert.deepEqual(harness.invokeCalls.at(-1), {cmd: "set_mod_enabled", args: {id: "a", on: true, expectedCode: "BEEF", expectedNativeHash: "approved-local-hash"}});
    await source.installMod("content://synthetic.provider/document/selected", "BEEF");
    assert.deepEqual(harness.invokeCalls.at(-1), {cmd: "install_mod", args: {path: "content://synthetic.provider/document/selected", expectedCode: "BEEF"}});
    await source.moveMod("a", -1, "BEEF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEEF");
    await source.uninstallMod("a", "BEEF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEEF");
    await source.loadDeletedMods("BEEF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEEF");
    await source.restoreMod("a", "BEEF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEEF");
    await source.setTranslation(null, "BEEF");
    assert.equal(harness.invokeCalls.at(-1).args.expectedCode, "BEEF");
    harness.resetInvoke();
  });
});
