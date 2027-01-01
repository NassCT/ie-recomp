// Automated unit tests for Launcher Comfort, Keyboard/Gamepad Polish, Accessibility & Performance
// (Gallery, Achievements, Mods, Settings, Dialogs, SaveEditor, MusicMenu).
// Uses Node 22 built-in `node:test` + `typescript` transpiler hook so real functions exported from
// `src/**/*.tsx` execute directly without extra test-runner dependencies.
import test, { describe } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { registerHooks } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import ts from "typescript";

const srcDir = import.meta.dirname;

/** The text of source files, or of every file of a folder: a page split in several files is one page. */
function sources(...paths) {
  return paths.flatMap((p) => {
    const full = join(srcDir, p);
    return statSync(full).isDirectory() ? readdirSync(full).sort().map((f) => readFileSync(join(full, f), "utf8")) : [readFileSync(full, "utf8")];
  }).join("\n");
}
const root = join(srcDir, "..");

// Minimal browser/Tauri globals required when importing TSX modules in Node.
globalThis.window ??= {
  addEventListener() {},
  removeEventListener() {},
  dispatchEvent() { return true; },
  setInterval: globalThis.setInterval.bind(globalThis),
  clearInterval: globalThis.clearInterval.bind(globalThis),
  open() {},
  screen: { width: 1920, height: 1080 },
};
globalThis.location ??= { search: "", hash: "" };
if (typeof globalThis.navigator === "undefined") {
  Object.defineProperty(globalThis, "navigator", {
    configurable: true,
    value: { getGamepads: () => [], userAgent: "Mozilla/5.0 (X11; Linux x86_64)", languages: ["en-US"], language: "en-US" },
  });
}

const STUBS = {
  "comfort-stub:react": `
    export const useState = (init) => [typeof init === "function" ? init() : init, () => {}];
    export const useEffect = () => {}; export const useLayoutEffect = () => {};
    export const useCallback = (fn) => fn;
    export const Fragment = Symbol.for("react.fragment"); export const useRef = (v) => ({ current: v });
    export const useMemo = (fn) => fn();
    export const useId = () => ":r0:";
    export const useSyncExternalStore = (_sub, get) => get();
    export const createContext = (value) => ({ Provider: ({ children }) => children, _value: value });
    export const useContext = (ctx) => ctx._value;
  `,
  "comfort-stub:react-jsx": `
    export const Fragment = Symbol("Fragment");
    export const jsx = (type, props) => ({ type, props });
    export const jsxs = (type, props) => ({ type, props });
  `,
  "comfort-stub:react-dom": `export const createPortal = (node) => node;`,
  "comfort-stub:react-i18next": `export const useTranslation = () => ({ t: (k) => k, i18n: { language: "en" } });`,
  "comfort-stub:i18next": `export default { t: (k) => k };`,
  "comfort-stub:i18n": `export const languages = () => []; export const setLanguage = () => {}; export default { t: (k) => k };`,
  "comfort-stub:tauri-core": `export const invoke = async () => null; export const convertFileSrc = (p) => "asset://" + p;`,
  "comfort-stub:tauri-event": `export const listen = async () => () => {};`,
  "comfort-stub:tauri-window": `export const getCurrentWindow = () => ({ minimize() {}, toggleMaximize() {}, close() {}, startDragging() {} });`,
  "comfort-stub:tauri-dialog": `export const open = async () => null; export const save = async () => null;`,
  "comfort-stub:asset": `export default "stub-asset";`,
};

const EXACT_STUBS = new Map([
  ["react", "comfort-stub:react"],
  ["react/jsx-runtime", "comfort-stub:react-jsx"],
  ["react-dom", "comfort-stub:react-dom"],
  ["react-i18next", "comfort-stub:react-i18next"],
  ["i18next", "comfort-stub:i18next"],
  ["@tauri-apps/api/core", "comfort-stub:tauri-core"],
  ["@tauri-apps/api/event", "comfort-stub:tauri-event"],
  ["@tauri-apps/api/window", "comfort-stub:tauri-window"],
  ["@tauri-apps/plugin-dialog", "comfort-stub:tauri-dialog"],
]);

const i18nEntry = join(srcDir, "i18n", "index.ts");

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (EXACT_STUBS.has(specifier)) {
      return { url: EXACT_STUBS.get(specifier), shortCircuit: true };
    }
    if (/\.(webp|png|jpg|svg|css|json)$/.test(specifier)) {
      return { url: "comfort-stub:asset", shortCircuit: true };
    }
    if (specifier.startsWith(".") && context.parentURL?.startsWith("file:")) {
      const baseDir = dirname(fileURLToPath(context.parentURL));
      const basePath = resolve(baseDir, specifier);
      const candidates = [basePath, `${basePath}.ts`, `${basePath}.tsx`, join(basePath, "index.ts"), join(basePath, "index.tsx")];
      for (const candidate of candidates) {
        if (existsSync(candidate) && statSync(candidate).isFile()) {
          if (candidate === i18nEntry) return { url: "comfort-stub:i18n", shortCircuit: true };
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
      const out = ts.transpileModule(raw, {
        fileName: fileURLToPath(url),
        compilerOptions: {
          module: ts.ModuleKind.ESNext,
          target: ts.ScriptTarget.ES2022,
          jsx: ts.JsxEmit.ReactJSX,
        },
      });
      return { format: "module", shortCircuit: true, source: out.outputText };
    }
    return nextLoad(url, context);
  },
});

const dialogs = await import("./components/Dialogs.tsx");
const gallery = await import("./pages/Gallery.tsx");
const achievementsPage = await import("./pages/Achievements.tsx");
const achievementsData = await import("./data/achievements.ts");
const modsPage = await import("./pages/Mods.tsx");
const settingsPage = await import("./pages/settings/sections.ts");
const scaleLib = await import("./lib/scale.ts");
const saveEditData = await import("./data/saveEdit.ts");

// ---------- 1. Gallery lightbox navigation, zoom, pan & focus return ----------

describe("Gallery comfort helpers and lightbox UX", () => {
  test("nextShotIndex wraps cleanly in both directions and handles invalid/empty inputs", () => {
    assert.equal(gallery.nextShotIndex(0, 1, 5), 1);
    assert.equal(gallery.nextShotIndex(4, 1, 5), 0);
    assert.equal(gallery.nextShotIndex(0, -1, 5), 4);
    assert.equal(gallery.nextShotIndex(2, -1, 5), 1);
    assert.equal(gallery.nextShotIndex(-1, 1, 3), 1);
    assert.equal(gallery.nextShotIndex(0, 1, 1), 0);
    assert.equal(gallery.nextShotIndex(0, 1, 0), -1);
  });

  test("toggleZoomLevel switches between fit (1x) and zoomed (2x) and clampPercent bounds pan coordinates", () => {
    assert.equal(gallery.toggleZoomLevel(1), 2);
    assert.equal(gallery.toggleZoomLevel(2), 1);
    assert.equal(gallery.toggleZoomLevel(1.5), 1);
    assert.equal(gallery.clampPercent(-12), 0);
    assert.equal(gallery.clampPercent(145), 100);
    assert.equal(gallery.clampPercent(42.5), 42.5);
    assert.equal(gallery.clampPercent(Number.NaN), 50);
  });

  test("Gallery.tsx wires lightbox ArrowLeft/ArrowRight/Home/End, zoom toggle, info footer, and focus return", () => {
    const src = readFileSync(join(srcDir, "pages", "Gallery.tsx"), "utf8");
    assert.ok(src.includes("useDialogFocus(lightboxRef"), "lightbox must trap Tab focus");
    assert.ok(src.includes("useDialogFocus(binRef, binOpen)"), "deleted screenshots modal must trap Tab focus");
    assert.ok(src.includes("wasLargeRef.current && !large"), "closing lightbox must return focus to active thumbnail");
    assert.ok(src.includes('e.key === "ArrowLeft" || e.key === "ArrowRight"'), "lightbox must handle Left/Right keyboard nav");
    assert.ok(src.includes('e.key === "Home"') && src.includes('e.key === "End"'), "lightbox must handle Home/End jump");
    assert.ok(src.includes("shot-viewport") && src.includes("shot-zoom"), "lightbox must expose smooth zoom UI");
    assert.ok(src.includes("shot-file") && src.includes("shot-pos"), "lightbox must show info footer and counter pill");
  });
});

// ---------- 2. Achievements points, dual-layer summary & filter polish ----------

describe("Achievements points summary, visual hierarchy, and keyboard filters", () => {
  test("achievementPoints totals match canonical Recomp Achievements catalogs (IE1=385, IE2=410, IE3=585)", () => {
    const ie1List = achievementsData.achievementsFor(undefined, "ie1");
    const ie2List = achievementsData.achievementsFor(undefined, "ie2");
    const ie3List = achievementsData.achievementsFor(undefined, "ie3");
    assert.equal(ie3List.length, 32);
    assert.equal(achievementsPage.summarizeAchievements(ie1List, "ie1").totalPoints, 385);
    assert.equal(achievementsPage.summarizeAchievements(ie2List, "ie2").totalPoints, 410);
    assert.equal(achievementsPage.summarizeAchievements(ie3List, "ie3").totalPoints, 585);
    assert.equal(achievementsPage.achievementPoints("chapter_10", "ie1"), 50);
    assert.equal(achievementsPage.achievementPoints("chapter_10", "ie2"), 25);
    assert.equal(achievementsPage.achievementPoints("story_finished", "ie2"), 50);
    assert.equal(achievementsPage.achievementPoints("first_4v4_win", "ie3"), 15);
    assert.equal(achievementsPage.achievementPoints("first_11v11_win", "ie3"), 20);
    assert.equal(achievementsPage.achievementPoints("chapter_02", "ie3"), 15);
    assert.equal(achievementsPage.achievementPoints("chapter_05", "ie3"), 20);
    assert.equal(achievementsPage.achievementPoints("chapter_09", "ie3"), 25);
    assert.equal(achievementsPage.achievementPoints("story_finished", "ie3"), 25);
  });

  test("summarizeAchievements accurately counts unlocked, in-progress, locked, earned points, and partial progress share", () => {
    const sample = [
      { id: "first_save", icon: "save", progress: 1 },     // 5 pts unlocked
      { id: "chapter_02", icon: "flag", progress: 1 },     // 5 pts unlocked
      { id: "level_25", icon: "bolt", progress: 0.5 },     // 10 pts in progress
      { id: "story_finished", icon: "trophy", progress: 0 }, // 50 pts locked
    ];
    const sum = achievementsPage.summarizeAchievements(sample, "ie2");
    assert.equal(sum.total, 4);
    assert.equal(sum.unlocked, 2);
    assert.equal(sum.inProgress, 1);
    assert.equal(sum.locked, 1);
    assert.equal(sum.pct, 50);
    assert.equal(sum.earnedPoints, 10);
    assert.equal(sum.totalPoints, 70);
    assert.equal(sum.unlockedShare, 0.5);
    assert.ok(sum.activeShare > sum.unlockedShare && sum.activeShare <= 1);

    const empty = achievementsPage.summarizeAchievements([], "ie3");
    assert.equal(empty.total, 0);
    assert.equal(empty.pct, 0);
    assert.equal(empty.earnedPoints, 0);
    assert.equal(empty.totalPoints, 0);
  });

  test("Achievements.tsx wires tablist arrow navigation, filter counts, points readout, and empty filter fallback", () => {
    const src = readFileSync(join(srcDir, "pages", "Achievements.tsx"), "utf8");
    assert.ok(src.includes('role="tablist"'), "filter bar must expose tablist semantics");
    assert.ok(src.includes('role="progressbar"'), "progress bar must expose progressbar semantics");
    assert.ok(src.includes("ach-pts") && src.includes("ach-pt"), "summary and cards must display canonical points");
    assert.ok(src.includes("<Empty"), "empty filtered views must render a clean Empty fallback");
    assert.ok(src.includes("onFiltersKeyDown") && src.includes("onGridKeyDown"), "keyboard filter and grid scrolling must be wired");
  });
});

// ---------- 3. Mods reorder shortcuts & conflict clarity ----------

describe("Mods reorder shortcuts and conflict visibility", () => {
  const sampleMods = [
    {
      id: "wide", name: "Widescreen", description: "Wide", version: "1.0", enabled: true, author: "A",
      conflicts: [{ id: "fast", name: "Fast", files: ["a.bin", "b.bin"], count: 2, wins: false }],
    },
    {
      id: "fast", name: "Fast", description: "Fast", version: "1.0", enabled: true, author: "B",
      conflicts: [{ id: "wide", name: "Widescreen", files: ["a.bin", "b.bin"], count: 2, wins: true }],
    },
    { id: "hdfont", name: "HD Font", description: "Font", version: "0.4", enabled: false, author: "C" },
  ];

  test("canMoveModInOrder checks enabled load-order boundaries accurately", () => {
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "wide", -1), false);
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "wide", 1), true);
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "fast", -1), true);
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "fast", 1), false);
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "hdfont", -1), false);
    assert.equal(modsPage.canMoveModInOrder(sampleMods, "hdfont", 1), false);
    assert.equal(modsPage.canMoveModInOrder([sampleMods[0]], "wide", 1), false);
  });

  test("countConflictingMods and totalConflictFiles aggregate conflict counts", () => {
    assert.equal(modsPage.countConflictingMods(sampleMods), 2);
    assert.equal(modsPage.totalConflictFiles(sampleMods[0]), 2);
    assert.equal(modsPage.totalConflictFiles(sampleMods[2]), 0);
  });

  test("modDescription tells how many changes an editor mod holds, older wordings included", () => {
    const say = (description) => modsPage.modDescription({ description }, (key, o) => `${key} ${o?.count}`);
    assert.equal(say("Made in the launcher's editor. Changes: 1."), "mods.editorChanges 1");
    assert.equal(say("4 players, special techniques, teams changed in the launcher's editor."), "mods.editorChanges 4");
    assert.equal(say("Changed in the launcher's editor: 1 players, 0 techniques, 2 teams, 3 items, shops."), "mods.editorChanges 6");
    assert.equal(say("12 new kits."), "12 new kits.");
  });

  test("Mods.tsx wires Alt+ArrowUp/Down reorder, conflict wins/loses hierarchy, and quick jump actions", () => {
    const src = readFileSync(join(srcDir, "pages", "Mods.tsx"), "utf8");
    assert.ok(src.includes('e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")'), "Alt+Up/Down keyboard reorder must be wired");
    assert.ok(src.includes('e.key === "[" || e.key === "]"'), "[ / ] keyboard reorder must be wired");
    assert.ok(src.includes("mod-conflict-pill"), "header must summarize conflicting mods");
    assert.ok(src.includes('c.wins ? "wins" : "loses"'), "conflict cards must distinguish winning vs overridden mods");
    assert.ok(src.includes("conflict-jump"), "conflict cards must let players jump directly to conflicting mod");
  });
});

// ---------- 4. Settings section navigation & DS/3DS controls ----------

describe("Settings section jump focus, sidebar navigation, and compact diagrams", () => {
  const ids = ["display", "controls", "saves", "launcher", "accessibility", "advanced", "credits"];

  test("nextSettingsSection handles ArrowDown, ArrowUp, wrap-around, Home, End, and empty lists", () => {
    assert.equal(settingsPage.nextSettingsSection(ids, "display", "ArrowDown"), "controls");
    assert.equal(settingsPage.nextSettingsSection(ids, "display", "ArrowUp"), "credits");
    assert.equal(settingsPage.nextSettingsSection(ids, "credits", "ArrowDown"), "display");
    assert.equal(settingsPage.nextSettingsSection(ids, "saves", "Home"), "display");
    assert.equal(settingsPage.nextSettingsSection(ids, "saves", "End"), "credits");
    assert.equal(settingsPage.nextSettingsSection(ids, "saves", "Enter"), null);
    assert.equal(settingsPage.nextSettingsSection([], "display", "ArrowDown"), null);
  });

  test("Settings.tsx resets scroll on section switch, focuses options on Search jump, and wires PageUp/PageDown", () => {
    const src = sources("pages/Settings.tsx", "pages/settings");
    assert.ok(src.includes("optsRef.current.scrollTop = 0"), "switching section must reset options scroll position");
    assert.ok(src.includes("if (!open) return;"), "Search section jump must move focus cleanly");
    assert.ok(src.includes("<SideMenu") && sources("components/SideMenu.tsx").includes('role="tablist" aria-orientation="vertical"'), "Settings sidebar must expose vertical tablist semantics");
    assert.ok(src.includes('e.key === "PageDown"') && src.includes('e.key === "PageUp"'), "Settings must support PageUp/PageDown scrolling");
    assert.ok(src.includes("<Binder settings={g} onChange={save} is3ds={ctr} online={multi} />"), "Settings must render both DS and 3DS controls diagrams");
  });

  test("rendererApis excludes d3d12 on 3DS Windows, keeps d3d12 for DS and metal on macOS, and falls back legacy 3DS d3d12 to auto", () => {
    const winUa = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
    const macUa = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";
    const linuxUa = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36";
    assert.deepEqual(scaleLib.rendererApis(winUa, false), ["auto", "d3d11", "d3d12", "vulkan", "opengl"]);
    assert.deepEqual(scaleLib.rendererApis(winUa, true), ["auto", "d3d11", "vulkan", "opengl"]);
    assert.deepEqual(scaleLib.rendererApis(macUa, true), ["auto", "metal", "vulkan", "opengl"]);
    assert.deepEqual(scaleLib.rendererApis(linuxUa, true), ["auto", "vulkan", "opengl"]);
    assert.equal(scaleLib.effectiveRendererApi("d3d12", true), "auto");
    assert.equal(scaleLib.effectiveRendererApi("d3d12", false), "d3d12");
  });
});

// ---------- 5. Dialogs, SaveEditor & MusicMenu focus trap & compact CSS ----------

describe("Dialogs, SaveEditor, and MusicMenu focus trap and compact layout guards", () => {
  test("nextTabTarget wraps forward and backward across focusable elements", () => {
    class FakeEl {
      constructor(id) { this.id = id; }
    }
    globalThis.HTMLElement ??= FakeEl;
    const a = new globalThis.HTMLElement();
    const b = new globalThis.HTMLElement();
    const c = new globalThis.HTMLElement();
    const list = [a, b, c];
    assert.equal(dialogs.nextTabTarget(list, a, false), b);
    assert.equal(dialogs.nextTabTarget(list, c, false), a);
    assert.equal(dialogs.nextTabTarget(list, a, true), c);
    assert.equal(dialogs.nextTabTarget(list, b, true), a);
    assert.equal(dialogs.nextTabTarget(list, null, false), a);
    assert.equal(dialogs.nextTabTarget(list, null, true), c);
    assert.equal(dialogs.nextTabTarget([], a, false), null);
  });

  test("Dialogs, MusicMenu, SaveEditor, and stylesheets wire focus trapping, ARIA, and compact 640px safety", () => {
    const dialogsSrc = readFileSync(join(srcDir, "components", "Dialogs.tsx"), "utf8");
    const musicSrc = readFileSync(join(srcDir, "components", "MusicMenu.tsx"), "utf8");
    const saveEditSrc = readFileSync(join(srcDir, "components", "SaveEditor.tsx"), "utf8");
    const comfortCss = ["compact", "base"].map((f) => readFileSync(join(srcDir, "styles", `${f}.css`), "utf8")).join("\n");
    const saveEditCss = readFileSync(join(srcDir, "styles", "save-edit.css"), "utf8");

    assert.ok(dialogsSrc.includes("export function useDialogFocus"), "Dialogs.tsx must export useDialogFocus");
    assert.ok(dialogsSrc.includes('aria-live={note.error ? "assertive" : "polite"}'), "Toast must set aria-live");
    assert.ok(dialogsSrc.includes("(danger || safe) && btns.length > 1 ? btns[1] : btns[0]"), "Danger Confirm must focus Cancel safely");
    assert.ok(dialogsSrc.includes('e.key === "Enter" || e.key === " "'), "BugReport screenshot dropzone must activate via keyboard");

    assert.ok(musicSrc.includes("useDialogFocus(menuRef"), "MusicMenu must trap focus and restore on close");
    assert.ok(musicSrc.includes("aria-valuetext"), "MusicMenu range sliders must expose aria-valuetext");
    assert.ok(musicSrc.includes("onQueueKeyDown"), "MusicMenu queue must support ArrowUp/ArrowDown navigation");

    assert.ok(saveEditSrc.includes("useDialogFocus(box, true)"), "SaveEditor must trap focus and restore on close");
    assert.ok(saveEditSrc.includes("aria-invalid={!ok}"), "SaveEditor numeric inputs must set aria-invalid");
    assert.ok(saveEditSrc.includes('e.key.toLowerCase() === "s"'), "SaveEditor must support Ctrl+S / Cmd+S");

    assert.ok(comfortCss.includes("@media (max-height: 660px)"), "compact.css must cap modal height on compact viewports");
    assert.ok(comfortCss.includes("@media (prefers-reduced-motion: reduce)"), "base.css must honor reduced motion");
    assert.ok(saveEditCss.includes("@media (max-height: 660px)"), "save-edit.css must keep SaveEditor above footer at 640px height");
  });
});

// ---------- 6. SaveEditor 6-technique state, diff, filtering, serialization & UI guards ----------

describe("SaveEditor 6-technique state, diff, filtering, and serialization", () => {
  const sampleCatalog = [
    [143, "Tornade de Feu", "shoot"],
    [146, "Main Céleste", "catch"],
    [162, "Main Magique", "catch"],
    [180, "Dribble Rafale", "dribble"],
    [215, "Muraille Géante", "block"],
    [265, "Blizzard Éternel", "shoot"],
    [310, "Économies", "skill"],
    [400, "ゴッドハンド", "catch"],
  ];

  const makeView = (game = "ie2") => ({
    game,
    editable: true,
    checked: true,
    money: 5000,
    friendship: 600,
    teamLevel: 24,
    named: true,
    items: [{ id: 1, count: 5, name: "Eau minérale", kind: "drink", locked: false }],
    catalog: [[1, "Eau minérale", "drink"]],
    techniques: sampleCatalog,
    players: [
      { uid: 1, name: "Mark Evans", level: 24, xp: 2520, place: 1, editable: true, techniques: [146, 162, 0, 0, 0, 0] },
      { uid: 10, name: "Axel Blaze", level: 23, xp: 2300, place: 2, editable: true, techniques: [143, 0, 0, 0, 0, 0] },
    ],
    ie1Settings: game === "ie1" ? { sound: 0, bButton: 0 } : undefined,
  });

  const makeDraft = (view) => ({
    money: String(view.money),
    friendship: String(view.friendship),
    items: Object.fromEntries(view.items.map((i) => [i.id, String(i.count)])),
    levels: Object.fromEntries(view.players.map((p) => [p.uid, String(p.level)])),
    techniques: saveEditData.initialTechniqueDraft(view.players),
    sound: view.ie1Settings ? view.ie1Settings.sound : null,
    bButton: view.ie1Settings ? view.ie1Settings.bButton : null,
  });

  test("normalizeTechniqueSlots, setTechniqueSlot, techniqueSlotsEqual, and countLearnedTechniques handle boundaries cleanly", () => {
    assert.deepEqual(saveEditData.normalizeTechniqueSlots(undefined), [0, 0, 0, 0, 0, 0]);
    assert.deepEqual(saveEditData.normalizeTechniqueSlots([146, -1, 70000, 162]), [146, 0, 0, 162, 0, 0]);
    assert.deepEqual(saveEditData.normalizeTechniqueSlots([1, 2, 3, 4, 5, 6, 7]), [1, 2, 3, 4, 5, 6]);

    const updated = saveEditData.setTechniqueSlot([146, 162, 0, 0, 0, 0], 2, 265);
    assert.deepEqual(updated, [146, 162, 265, 0, 0, 0]);
    assert.equal(saveEditData.countLearnedTechniques(updated), 3);

    const cleared = saveEditData.setTechniqueSlot(updated, 1, 0);
    assert.deepEqual(cleared, [146, 0, 265, 0, 0, 0]);
    assert.equal(saveEditData.countLearnedTechniques(cleared), 2);
    assert.equal(saveEditData.techniqueSlotsEqual(updated, cleared), false);
    assert.deepEqual(saveEditData.setTechniqueSlot(cleared, 9, 143), cleared);
  });

  test("diffPlayerTechniques and buildSaveEdit track dirty state and serialize minimal IE2 and IE1 payloads", () => {
    for (const game of ["ie2", "ie1"]) {
      const view = makeView(game);
      const draft = makeDraft(view);

      // No edits yet -> clean state.
      const initial = saveEditData.buildSaveEdit(view, draft);
      assert.equal(initial.valid, true);
      assert.equal(initial.hasChanges, false);
      assert.deepEqual(initial.edit.techniques, []);

      // Edit Mark's slot 3 to Blizzard Éternel (265) and clear slot 2 -> dirty + exact 6-slot tuple.
      draft.techniques[1] = saveEditData.setTechniqueSlot(
        saveEditData.setTechniqueSlot(draft.techniques[1], 2, 265),
        1,
        0,
      );
      const changed = saveEditData.buildSaveEdit(view, draft);
      assert.equal(changed.valid, true);
      assert.equal(changed.hasChanges, true);
      assert.deepEqual(changed.edit.techniques, [[1, [146, 0, 265, 0, 0, 0]]]);
      assert.deepEqual(changed.edit.levels, []);

      // Reverting Mark back to original slots clears dirty state.
      draft.techniques[1] = [146, 162, 0, 0, 0, 0];
      const reverted = saveEditData.buildSaveEdit(view, draft);
      assert.equal(reverted.valid, true);
      assert.equal(reverted.hasChanges, false);
      assert.deepEqual(reverted.edit.techniques, []);
    }
  });

  test("buildSaveEdit serializes IE3 names, training bonuses and owned items (1..99) without a cartridge", () => {
    const stats = { fpBonus: 10, tpBonus: 12, kick: 1, body: 2, guard: 3, control: 4, speed: 5, guts: 6, stamina: 7 };
    const view = {
      ...makeView("ie2"),
      game: "ie3",
      named: false,
      techniques: [],
      catalog: [],
      items: [{ id: 3, count: 4, name: "", kind: "", locked: false }],
      summary: { code: "AXGP", player: "Mark", team: "Raimon", chapter: 3, finished: false, members: 3, playFrames: 0, location: "Gate" },
      players: [{ uid: 1, name: "", level: 3, xp: 45, place: 1, editable: false, techniques: [422, 0, 0, 0, 0, 0], ie3Stats: stats }],
    };
    const draft = {
      ...makeDraft(view),
      playerName: "Mark",
      teamName: "Raimon",
      stats: saveEditData.initialStatsDraft(view.players),
    };
    assert.deepEqual(draft.stats[1], { fpBonus: "10", tpBonus: "12", kick: "1", body: "2", guard: "3", control: "4", speed: "5", guts: "6", stamina: "7" });
    assert.equal(saveEditData.buildSaveEdit(view, draft).hasChanges, false);

    draft.playerName = "  Groß Éric ";
    draft.teamName = "Raimon Test";
    draft.items = { 3: "42" };
    draft.stats = { 1: { ...draft.stats[1], fpBonus: "999", stamina: "255" } };
    draft.levels = { 1: "10" };
    const changed = saveEditData.buildSaveEdit(view, draft);
    assert.equal(changed.valid, true);
    assert.equal(changed.edit.playerName, "Groß Éric");
    assert.equal(changed.edit.teamName, "Raimon Test");
    assert.deepEqual(changed.edit.items, [[3, 42]]);
    assert.deepEqual(changed.edit.ie3Stats, [[1, { ...stats, fpBonus: 999, stamina: 255 }]]);
    assert.deepEqual(changed.edit.levels, [], "levels need the cartridge");

    for (const bad of [
      { items: { 3: "0" } },
      { items: { 3: "100" } },
      { playerName: "   " },
      { playerName: "A".repeat(24) },
      { teamName: "B".repeat(23) },
      { stats: { 1: { ...draft.stats[1], fpBonus: "1000" } } },
      { stats: { 1: { ...draft.stats[1], kick: "256" } } },
    ]) {
      assert.equal(saveEditData.buildSaveEdit(view, { ...draft, ...bad }).valid, false, JSON.stringify(bad));
    }
    // Items not owned are never added on IE3.
    assert.deepEqual(saveEditData.buildSaveEdit(view, { ...draft, items: { 3: "4", 9: "5" } }).edit.items, []);
  });

  test("buildSaveEdit serializes IE3 technique use counters (0..255) and only the players that changed", () => {
    const view = {
      ...makeView("ie2"),
      game: "ie3",
      named: false,
      techniques: [],
      catalog: [],
      items: [],
      summary: { code: "AXGP", player: "Mark", team: "Raimon", chapter: 3, finished: false, members: 2, playFrames: 0 },
      players: [
        { uid: 1, name: "", level: 3, xp: 45, place: 1, editable: false, techniques: [422, 17, 0, 0, 0, 0], moveEvolutionUses: [40, 3, 0, 0, 0, 0] },
        { uid: 2, name: "", level: 5, xp: 90, place: 2, editable: false, techniques: [9, 0, 0, 0, 0, 0], moveEvolutionUses: [7, 0, 0, 0, 0, 0] },
      ],
    };
    const draft = { ...makeDraft(view), playerName: "Mark", teamName: "Raimon", evolution: saveEditData.initialEvolutionDraft(view.players) };
    assert.deepEqual(draft.evolution[1], ["40", "3", "0", "0", "0", "0"]);
    assert.equal(saveEditData.buildSaveEdit(view, draft).hasChanges, false);

    draft.evolution = { ...draft.evolution, 1: saveEditData.setEvolutionUse(draft.evolution[1], 1, "255") };
    const changed = saveEditData.buildSaveEdit(view, draft);
    assert.equal(changed.valid, true);
    assert.equal(changed.hasChanges, true);
    assert.deepEqual(changed.edit.moveEvolutionUses, [[1, [40, 255, 0, 0, 0, 0]]]);

    for (const bad of ["256", "-1", "x", ""]) {
      const d = { ...draft, evolution: { ...draft.evolution, 2: saveEditData.setEvolutionUse(draft.evolution[2], 0, bad) } };
      assert.equal(saveEditData.buildSaveEdit(view, d).valid, false, bad);
    }
    // The stages, as the game writes them.
    assert.deepEqual(saveEditData.evolutionStages([422, "L", [20, 40]]), [{ label: "L2", uses: 20 }, { label: "L3", uses: 40 }]);
    assert.deepEqual(saveEditData.evolutionStages([120, "+", [15, 33]]).map((s) => s.label), ["+1", "+2"]);
    const l = saveEditData.evolutionStages([422, "L", [20, 40, 60, 90]]);
    assert.deepEqual(["0", "19", "20", "89", "90", "255", "", "300", "1e2"].map((n) => saveEditData.stageUses(l, n)), [0, 0, 20, 60, 90, 90, 0, 0, 0]);
    // DS saves never send counters.
    const ds = makeView("ie2");
    assert.equal(saveEditData.buildSaveEdit(ds, { ...makeDraft(ds), evolution: { 1: ["9", "0", "0", "0", "0", "0"] } }).edit.moveEvolutionUses, undefined);
    assert.deepEqual(saveEditData.normalizeEvolutionUses([300, -1, 2.5, 4]), [0, 0, 0, 4, 0, 0]);
  });

  test("buildSaveEdit rejects unknown technique IDs and ignores technique edits without cartridge or when read-only", () => {
    const view = makeView("ie2");
    const draft = makeDraft(view);
    draft.techniques[1] = [146, 9999, 0, 0, 0, 0];
    const invalid = saveEditData.buildSaveEdit(view, draft);
    assert.equal(invalid.valid, false);
    assert.equal(invalid.hasChanges, true);

    const unnamedView = { ...view, named: false, techniques: [] };
    const unnamed = saveEditData.buildSaveEdit(unnamedView, draft);
    assert.equal(unnamed.valid, true);
    assert.equal(unnamed.hasChanges, false);
    assert.deepEqual(unnamed.edit.techniques, []);

    const readOnlyView = { ...view, editable: false };
    const readOnly = saveEditData.buildSaveEdit(readOnlyView, draft);
    assert.equal(readOnly.hasChanges, false);
  });

  test("filterTechniques supports kind filters, accent/case folding, numeric IDs, and Japanese names", () => {
    assert.equal(saveEditData.filterTechniques(sampleCatalog, "", "all").length, sampleCatalog.length);
    assert.deepEqual(
      saveEditData.filterTechniques(sampleCatalog, "", "catch").map(([id]) => id),
      [146, 162, 400],
    );
    assert.deepEqual(
      saveEditData.filterTechniques(sampleCatalog, "main celeste", "all").map(([id]) => id),
      [146],
    );
    assert.deepEqual(
      saveEditData.filterTechniques(sampleCatalog, "economies", "skill").map(([id]) => id),
      [310],
    );
    assert.deepEqual(
      saveEditData.filterTechniques(sampleCatalog, "#265", "all").map(([id]) => id),
      [265],
    );
    assert.deepEqual(
      saveEditData.filterTechniques(sampleCatalog, "ゴッド", "all").map(([id]) => id),
      [400],
    );
    assert.deepEqual(saveEditData.filterTechniques(sampleCatalog, "Tornade", "catch"), []);
  });

  test("SaveEditor.tsx and save-edit.css wire technique panel, nested Escape close, picker search, and compact guards", () => {
    const src = readFileSync(join(srcDir, "components", "SaveEditor.tsx"), "utf8");
    const css = readFileSync(join(srcDir, "styles", "save-edit.css"), "utf8");
    assert.ok(src.includes("useModalClose(() => setExpandedUid(null), expandedUid !== null)"), "Esc must collapse technique panel before closing dialog");
    assert.ok(src.includes("buildSaveEdit("), "SaveEditor must use buildSaveEdit for unified dirty/validation tracking");
    assert.ok(src.includes("se-tech-panel") && src.includes("se-tech-slots") && src.includes("se-tech-picker"), "SaveEditor must render 6 slots and searchable picker");
    assert.ok(css.includes(".modal.confirm.save-edit.has-tech"), "save-edit.css must widen dialog cleanly when editing techniques");
    assert.ok(css.includes("@media (max-width: 860px)") && css.includes("@media (max-height: 660px)"), "save-edit.css must guard narrow and compact viewports");
  });
});


describe("Settings › Accessibility (roadmap 2.3.e)", () => {
  test("the title bar folds as little as possible, and the tabs keep their icons", async () => {
    const { firstFit, lastStep } = await import(pathToFileURL(join(srcDir, "lib", "fit.ts")).href);
    let at = -1;
    assert.equal(firstFit((s) => { at = s; }, () => true), 0);
    assert.equal(firstFit((s) => { at = s; }, () => at >= 3), 3);
    assert.equal(firstFit((s) => { at = s; }, () => false), lastStep);
    const css = readdirSync(join(srcDir, "styles")).map((f) => readFileSync(join(srcDir, "styles", f), "utf8")).join("\n");
    assert.doesNotMatch(css, /\.nav \.sk[^,{}]*\.ic[^{}]*\{ display: none/);
    for (let s = 1; s <= lastStep; s++) assert.ok(css.includes(`[data-fit~="${s}"]`), `step ${s}`);
  });

  test("sizes, zoom and the switches' classes", async () => {
    const a11y = await import(pathToFileURL(join(srcDir, "lib", "accessibility.ts")).href);
    assert.deepEqual(a11y.uiScales, [80, 90, 100, 110, 125, 150]);
    assert.equal(a11y.zoomOf(undefined), 1);
    assert.equal(a11y.zoomOf(125), 1.25);
    assert.equal(a11y.zoomOf(400), 1, "a size not offered gives 100 %");
    // The window gives the first size: 100 % up to 1280 × 720, 115 % at 1080p, never over 150 %.
    assert.equal(a11y.windowZoom(1100, 680), 1);
    assert.equal(a11y.windowZoom(1280, 720), 1);
    assert.equal(a11y.windowZoom(1920, 1080), 1.15);
    assert.equal(a11y.windowZoom(3440, 720), 1, "a wide but low window keeps its size");
    assert.equal(a11y.windowZoom(3840, 2160), 1.5);
    assert.equal(a11y.launcherZoom(90, 1920, 1080), 1.03);
    assert.equal(a11y.launcherZoom(150, 1920, 1080), 1.73);
    assert.equal(a11y.motionReduced({ reduceMotion: true }), true);
    assert.equal(a11y.contrastRaised({ highContrast: true }), true);
    assert.equal(a11y.contrastRaised({}), false);
    const rust = readFileSync(join(root, "src-tauri", "src", "settings.rs"), "utf8");
    assert.ok(rust.includes("pub const UI_SCALES: [u16; 6] = [80, 90, 100, 110, 125, 150];"), "the Rust list must match lib/accessibility.ts");
  });

  test("styles, settings page, capability and landmarks", () => {
    const css = ["base", "tokens", "forced-colors"].map((f) => readFileSync(join(srcDir, "styles", `${f}.css`), "utf8")).join("\n");
    assert.ok(css.includes("html.reduce-motion *") && css.includes("html.high-contrast {"), "the styles must cover both switches");
    // High contrast: white text on the chosen, blue and orange fills, 4.5:1 at least (WCAG AA).
    const fills = css.slice(css.indexOf("White text stands on these fills"), css.indexOf("html.high-contrast.theme-victory {"));
    const light = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
    const colors = fills.match(/#[0-9a-f]{6}/g);
    assert.ok(colors.length >= 8, "the high contrast fills are in tokens.css");
    for (const hex of colors) assert.ok(1.05 / (light(hex) + 0.05) >= 4.5, `white on ${hex} must reach 4.5:1`);
    assert.ok(css.includes("@media (forced-colors: active)"), "the switches and bars must be seen with the system's own colors");
    assert.ok(css.includes(".sr-only {"), "base.css must hide screen-reader-only text");
    const settings = sources("pages/Settings.tsx", "pages/settings");
    assert.ok(settings.includes('["accessibility", "eye"]') && settings.includes("<AccessibilitySection"), "Settings must show the Accessibility section");
    assert.ok(settings.includes("<ToggleLabel.Provider value={name}>"), "a row's switch must be named after the row");
    const caps = readFileSync(join(root, "src-tauri", "capabilities", "default.json"), "utf8");
    assert.ok(caps.includes("core:webview:allow-set-webview-zoom"), "the interface size needs the webview zoom permission");
    const app = sources("App.tsx", "app");
    assert.ok(app.includes('<main className="main"') && app.includes("useEffect(followAccessibility, [])"), "App must have a main landmark and follow the settings");
  });
});

// ---------- Touch navigation: actual React structure and the shared inventory ----------
describe("Mobile launcher shell and navigation", () => {
  const game = (id, family, ready = true, current = false) => ({ id, game: family, nameKey: "games.ie1", region: "FR", languages: ["fr"], art: "", ready, current, supported: true });

  test("the touch dock selects the same Solo tabs, including Settings but not hidden Wiki", async () => {
    const { MobileNav, tabs } = await import("./components/Nav.tsx");
    const selected = [];
    const tree = MobileNav({ page: "randomizer", mode: "solo", onPage: (p) => selected.push(p) });
    const buttons = tree.props.children;
    assert.equal(buttons.length, tabs.length + 2);
    assert.equal(buttons.filter((b) => b.props["aria-current"] === "page").length, 1);
    buttons.forEach((b) => b.props.onClick());
    assert.deepEqual(selected, ["home", ...tabs.map((tab) => tab.pages[0]), "settings"]);
    assert.ok(!selected.includes("wiki"), "the mobile interface must not expose the hidden Wiki");
    const online = MobileNav({ page: "account", mode: "multi", requests: 2, onPage: () => {} });
    assert.equal(online.props.children.length, 6);
    assert.equal(online.props.children.filter((b) => b.props["aria-current"] === "page").length, 1);
  });

  test("the game selector is locked independently by unknown inventory or an active online operation", async () => {
    const { GameButton } = await import("./components/GameButton.tsx");
    for (const inventoryUnknown of [false, true]) {
      for (const locked of [false, true]) {
        const button = GameButton({ game: game("BEEF", "ie2"), open: false, onClick() {}, inventoryUnknown, locked });
        assert.equal(button.props.disabled, inventoryUnknown || locked);
        if (inventoryUnknown) {
          assert.equal(button.props.title, "games.inventoryUnknown");
          assert.match(button.props["aria-label"], /games.inventoryUnknown/);
        }
      }
    }
    const nav = sources("components/TitleBar.tsx");
    assert.match(nav, /<ModeSwitch mode=\{mode\} locked=\{modeLocked\}/);
    assert.match(nav, /<GameButton[^\n]*inventoryUnknown=\{inventoryUnknown\} locked=\{modeLocked\}/);
  });

  test("the mobile library contains only ready supported games, one installed edition per family", async () => {
    const { MobileLibrary } = await import("./components/MobileLibrary.tsx");
    const games = [game("YEEF", "ie1"), game("BEEF", "ie2"), game("BEBF", "ie2", true, true), game("AXGP", "ie3", false), { ...game("YEEJ", "ie1"), supported: false }];
    const selected = [];
    let added = 0;
    const tree = MobileLibrary({ games, current: "BEBF", onPick: (id) => selected.push(id), onAdd: () => added++ });
    const [head, cards] = tree.props.children;
    head.props.children[1].props.onClick();
    assert.equal(added, 1);
    const buttons = cards.props.children;
    assert.equal(buttons.length, 2);
    assert.equal(buttons.filter((b) => b.props["aria-pressed"]).length, 1);
    buttons.forEach((b) => b.props.onClick());
    assert.deepEqual(selected, ["YEEF", "BEBF"]);
    assert.equal(MobileLibrary({ games: [game("AXGP", "ie3", false)], current: "", onPick() {}, onAdd() {} }), null);
  });

  test("the library follows the exact selected ready edition, not a stale family preference", async () => {
    const { MobileLibrary } = await import("./components/MobileLibrary.tsx");
    const games = [game("BEEF", "ie2", true, true), game("BEBF", "ie2")];
    const selected = [];
    const tree = MobileLibrary({ games, current: "BEBF", onPick: id => selected.push(id), onAdd() {} });
    const cards = tree.props.children[1].props.children;
    assert.equal(cards.length, 1);
    assert.equal(cards[0].props["aria-pressed"], true);
    cards[0].props.onClick();
    assert.deepEqual(selected, ["BEBF"]);
    const unsupported = MobileLibrary({ games: [games[0], { ...games[1], supported: false }], current: "BEBF", onPick() {}, onAdd() {} });
    assert.equal(unsupported.props.children[1].props.children[0].props["aria-pressed"], false);
    const unknown = MobileLibrary({ games, current: "BEBF", disabled: true, onPick() {}, onAdd() {} });
    assert.equal(unknown.props.children[1].props.children[0].props.disabled, true);
  });

  test("ready home actions precede the secondary library in actual DOM order, preparation retains context", () => {
    const app = sources("App.tsx"), home = sources("pages/Home.tsx"), css = sources("styles/mobile.css");
    const dom = app.slice(app.indexOf('<main className="main"'));
    assert.equal((app.match(/<MobileLibrary /g) ?? []).length, 1);
    assert.equal((app.match(/<MobilePreparationState /g) ?? []).length, 1);
    assert.match(dom, /\{prepping && homeLibrary\}[\s\S]*?<Preparation visible=\{home\}/);
    assert.match(dom, /<Home [\s\S]*?<HomeNew [\s\S]*?\{!prepping && homeLibrary\}/);
    assert.match(home, /<Act label=\{t\(launchLabel\(playPhase, play, running\)\)\} busy=\{running\} onClick=\{onPlay\} \/>[\s\S]*?\{children\}/);
    // Real damaged/quick-state warnings are still before the action, not silently hidden.
    assert.equal((home.match(/<Damaged [^\n]+\n\s*<Hero /g) ?? []).length, 2);
    assert.doesNotMatch(css, /\.hero-damaged\s*\{[^}]*order:/);
    assert.match(css, /\.main > \.hero \{ margin-top: 0;/);
    assert.match(css, /\.library-cards \{ display: grid; grid-template-columns: repeat\(auto-fit/);
    assert.doesNotMatch(css, /\.library-cards\s*\{[^}]*overflow-x:/);
    assert.match(css, /\.hero-acts > \.act \{[^}]*min-height: 56px/);
    assert.match(css, /\.app \.hero-acts \{ position: relative; inset: auto; margin: 0;/); // arcade absolute / victory spacing
    assert.match(css, /\.main > \.hero \{[^}]*height: auto; min-height: 0;/);
    assert.match(css, /\.hero > \.hero-acts \{ grid-column: 2; grid-row: 1 \/ span 4/);
    // The desktop absolute hero and existing hidden mobile-library rule stay in use.
    assert.match(sources("styles/home.css"), /\.hero \{ position: absolute;/);
    assert.match(css, /^\.mobile-dock, \.mobile-library,[\s\S]*?display: none;/m);
  });

  test("section picker includes every desktop section, grouped and controlled by the active section", async () => {
    const { SideMenu } = await import("./components/SideMenu.tsx");
    const parts = [{ id: "display", icon: "monitor", label: "Display", head: "Game" }, { id: "sound", icon: "speaker", label: "Sound" }, { id: "about", icon: "info", label: "About", head: "Launcher" }];
    const selected = [];
    const tree = SideMenu({ label: "Settings", parts, on: "sound", into: { current: null }, onPick: (p) => selected.push(p) });
    const picker = tree.props.children[0].props.children[1];
    assert.equal(picker.props["aria-label"], "Settings");
    assert.equal(picker.props.value, "sound");
    assert.deepEqual(picker.props.children.flatMap((group) => group.props.children.map((o) => o.props.value)), ["display", "sound", "about"]);
    picker.props.onChange({ target: { value: "about" } });
    assert.deepEqual(selected, ["about"]);
  });

  test("mobile layout switches the shell, respects safe areas and does not leave desktop overlays clipped", async () => {
    const { MOBILE_LAYOUT } = await import("./lib/mobile.ts");
    const css = sources("styles/mobile.css");
    assert.ok(css.includes(`@media ${MOBILE_LAYOUT}`));
    assert.ok(css.includes('grid-template-areas: "header" "section" "main" "dock"'));
    assert.ok(css.includes('grid-template-areas: "header header" "section dock" "main dock"'));
    assert.ok(css.includes("env(safe-area-inset-bottom)"));
    assert.ok(css.includes(".mobile-dock, .mobile-library, .mobile-section"));
    assert.ok(css.includes(".tbar > .nav, .tbar .wc, .tbar .desktop-settings { display: none; }"));
    assert.ok(css.includes(".ds-art, .ds-lines, .ds-hot { display: none; }"));
    assert.ok(css.includes(".app > .menu:not(.search-box), .hero-change .menu.saves"));
    assert.ok(readFileSync(join(root, "index.html"), "utf8").includes("viewport-fit=cover"));
  });
});

describe("Native Android module transfer", () => {
  const valid = { installed: ["BEEF"], errors: [], cancelled: false };
  test("subscribes before invoking, reports only native progress and prevents concurrent receives", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    const calls = [], progress = [];
    let finish;
    const transfer = mobileTransfer({
      subscribe: async (cb) => {
        calls.push("listen");
        cb({ phase: "connect", gameCode: "", percent: 0 });
        cb({ phase: "download", gameCode: "BEEF", percent: 47.6 });
        cb({ phase: "install", gameCode: "BEEF", percent: 101 });
        cb({ phase: "download", gameCode: "BEEF", percent: NaN });
        return () => calls.push("unlisten");
      },
      receive: async (scan) => {
        calls.push(scan ? "scan" : "file");
        return new Promise((resolve) => { finish = resolve; });
      },
      cancel: async () => { calls.push("cancel"); return true; },
    });
    const first = transfer.begin(true, (p) => progress.push(p));
    assert.equal(await transfer.begin(false, () => {}), null);
    // Native invocation follows asynchronous listener registration.
    await Promise.resolve(); await Promise.resolve();
    assert.deepEqual(calls, ["listen", "scan"]);
    assert.equal(await transfer.cancel(), true);
    finish(valid);
    assert.deepEqual(await first, valid);
    assert.deepEqual(progress.map((p) => p.percent), [0, 48, 100]);
    assert.deepEqual(calls, ["listen", "scan", "cancel", "unlisten"]);
    assert.equal(await transfer.cancel(), false);
  });

  test("an error or cancelled picker releases the transfer and its listener", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    let attempts = 0, unlisten = 0;
    const transfer = mobileTransfer({
      subscribe: async () => () => { unlisten++; },
      receive: async (scan) => {
        assert.equal(scan, false);
        if (!attempts++) throw Error("cancelled by native picker");
        return { installed: [], errors: [], cancelled: true };
      },
      cancel: async () => true,
    });
    await assert.rejects(transfer.begin(false, () => {}), /cancelled/);
    assert.equal(await transfer.cancel(), false);
    assert.equal(unlisten, 1);
    assert.deepEqual(await transfer.begin(false, () => {}), { installed: [], errors: [], cancelled: true });
    assert.equal(unlisten, 2);
  });

  test("only the native host exposes import actions; progress and partial failures reflect actual payloads", async () => {
    const { MobileTransfer } = await import("./components/MobileTransfer.tsx");
    const scans = [];
    const transfer = {
      available: false, active: null, result: null,
      begin: (scan) => scans.push(scan), cancel: () => {}, dismiss: () => {},
    };
    assert.equal(MobileTransfer({ transfer, disabled: false }), null);
    transfer.available = true;
    const tree = MobileTransfer({ transfer, disabled: false });
    tree.props.children[1].props.children.forEach((action) => action.props.onClick());
    assert.deepEqual(scans, [true, false]);
    const disabled = MobileTransfer({ transfer, disabled: true });
    assert.ok(disabled.props.children[1].props.children.every((action) => action.props.disabled));
    transfer.active = { scan: true, progress: { phase: "download", gameCode: "BEEF", percent: 37 }, cancelling: false, cancelError: null };
    const dialog = MobileTransfer({ transfer, disabled: true });
    const modal = dialog.props.children[1];
    assert.equal(modal.props.role, "dialog");
    assert.equal(modal.props["aria-modal"], "true");
    const meter = modal.props.children[1].props.children.props.children[1];
    assert.equal(meter.props["aria-valuenow"], 37);
    transfer.active = null;
    transfer.result = { installed: ["BEEF"], errors: ["A second module failed"], cancelled: true };
    const result = MobileTransfer({ transfer, disabled: false }).props.children[2];
    assert.equal(result.props.role, "status");
    assert.match(JSON.stringify(result), /A second module failed/);
  });
});

describe("Native Android cartridge association", () => {
  test("the library provides an optional association for the real selected game only", async () => {
    const { MobileLibrary } = await import("./components/MobileLibrary.tsx");
    const { MobileCartridgeAction, MobileCartridgeBusy } = await import("./components/MobileCartridge.tsx");
    const ds = { id: "BEEF", game: "ie2", nameKey: "games.fire", region: "FR", art: "", ready: true, current: true };
    const ctr = { ...ds, id: "AXGP", game: "ie3", platform: "3ds" };
    let invoked = 0;
    const link = { game: ds, busy: false, disabled: false, onLink: () => invoked++ };
    const library = MobileLibrary({ games: [ds], current: ds.id, onPick() {}, onAdd() {}, link });
    const action = library.props.children[2];
    assert.equal(action.type, MobileCartridgeAction);
    assert.equal(action.props.game.id, ds.id);
    const button = MobileCartridgeAction(link);
    button.props.onClick();
    assert.equal(invoked, 1);
    assert.match(JSON.stringify(button), /mobileCartridge.detail/);
    const big = MobileCartridgeAction({ ...link, game: ctr, busy: true });
    assert.match(JSON.stringify(big), /mobileCartridge.detailLarge/);
    assert.equal(big.props.disabled, true);
    assert.equal(big.props["aria-busy"], true);
    const without = MobileLibrary({ games: [ds], current: ds.id, onPick() {}, onAdd() {} });
    assert.equal(without.props.children[2], undefined);
    const modal = MobileCartridgeBusy().props.children[1];
    assert.equal(modal.props.role, "dialog");
    assert.doesNotMatch(JSON.stringify(modal), /progressbar|aria-valuenow/, "no invented percentage");
  });
});

describe("Mobile usability and honest platform capabilities", () => {
  test("native-specific actions are not enabled in the mobile-sized browser preview", async () => {
    const { isAndroidHost } = await import("./lib/mobile.ts");
    const { usesNativeTextScale } = await import("./lib/accessibility.ts");
    for (const detect of [isAndroidHost, usesNativeTextScale]) {
      assert.equal(detect(false, "Mozilla Android"), false);
      assert.equal(detect(true, "Mozilla Windows"), false);
      assert.equal(detect(true, "Mozilla Android 15"), true);
    }
    const tokens = sources("styles/tokens.css");
    assert.ok(tokens.includes("--text-scale: 1"));
    assert.ok(tokens.includes("calc(17px * var(--text-scale))"));
    const app = sources("App.tsx");
    assert.ok(app.includes('!inTauri && <p className="mobile-preview">'));
  });

  test("private Android folders offer a truthful alternative without invoking the desktop shell", async () => {
    const { PrivateFolder } = await import("./components/PrivateFolder.tsx");
    let opened = 0;
    const common = { label: "Open folder", onOpen: () => opened++ };
    const pc = PrivateFolder({ ...common, nativeAndroid: false });
    pc.props.onClick();
    assert.equal(opened, 1);
    for (const alternative of ["export", "save", "share"]) {
      const phone = PrivateFolder({ ...common, alternative, nativeAndroid: true });
      assert.equal(phone.props.role, "note");
      assert.equal(phone.props.onClick, undefined);
      assert.match(JSON.stringify(phone), new RegExp(`mobileFiles.folder${alternative[0].toUpperCase()+alternative.slice(1)}`));
    }
    assert.equal(opened, 1);
    const settings = sources("pages/settings/Saves.tsx");
    assert.ok(settings.includes('desc={android ? t("mobileFiles.oldInstall")'));
    assert.ok(settings.includes('disabled={android || importing || writing} onClick={importOld}'));
    assert.ok(sources("pages/settings/Advanced.tsx").includes('android ? onRebuild().catch(fail)'));
    assert.ok(sources("App.tsx").includes("setReprepareFor(game)"));
    assert.ok(sources("App.tsx").includes("start(path, { any: false, reprepareCode: target.id })"));
  });

  test("Gallery uses a single touch tap, native sharing and pointer panning, without changing desktop double-click", () => {
    const gallery = sources("pages/Gallery.tsx");
    assert.ok(gallery.includes("if (isMobileLayout()) setLarge(true)"));
    assert.ok(gallery.includes("onDoubleClick={() => { setSel(s.id); setLarge(true); }}"));
    assert.ok(gallery.includes('t(android ? "mobileFiles.shareOpened" : "gallery.copied")'));
    assert.ok(gallery.includes("onPointerDown={onStagePointer} onPointerMove={onStageMove}"));
    assert.ok(gallery.includes("suppressTouchClick.current"), "prevent a synthetic click after touch gestures");
    const css = sources("styles/mobile.css");
    assert.match(sources("styles/gallery.css"), /\.shot-viewport\.zoomed \{[^}]*touch-action: none/);
    assert.ok(css.includes(".mod-row .toggle { width: 56px; height: 44px"));
    assert.ok(sources("pages/Saves.tsx").includes('revealMobile(".saves-page > .detail")'));
    assert.ok(sources("pages/Mods.tsx").includes('revealMobile(".mod-detail", true)'));
  });

  test("native installation with no byte count remains indeterminate", async () => {
    const { MobileTransfer } = await import("./components/MobileTransfer.tsx");
    const transfer = { available: true, active: { scan: false, progress: { phase: "install", gameCode: "", percent: 0 }, cancelling: false, cancelError: null }, result: null, begin() {}, cancel() {}, dismiss() {} };
    const dialog = MobileTransfer({ transfer, disabled: true });
    assert.match(JSON.stringify(dialog), /mobileTransfer.install/);
    assert.doesNotMatch(JSON.stringify(dialog), /progressbar|aria-valuenow/);
  });
});

describe("Cloud confirmation is tied to current cartridge", () => {
  test("edition changes remount local save view and ignore stale refreshes", () => {
    const saves = sources("pages/Saves.tsx");
    assert.equal((saves.match(/<CloudSaves key=\{game.id\}/g) || []).length, 2);
    assert.ok(sources("components/account/AccountPanel.tsx").includes("<CloudOnly key={game?.id}"));
    const cloud = sources("components/account/CloudSaves.tsx");
    assert.ok(cloud.includes("turn === refreshTurn.current"));
    assert.ok(cloud.includes("active.current = false; ++refreshTurn.current"));
    assert.ok(cloud.includes('errorCode(e) === "cloud.errors.conflictChanged"'));
  });
});

// These are synthetic lines using the exact DS/3DS format specifiers in the
// engine sources, deliberately not copies of a player's log.
describe("Latest game session diagnostics", () => {
  const end = (reason = "closed the window") => `[session] end  1h02m03s  12345 frames  reason: ${reason}  game saves: 2  savestates: 3 saved, 1 loaded  seconds with FPS drops: 7  last screen: example`;
  const audio = "[audio] 19 underruns (803 ms of silence), 3 frames dropped, 2 device events; queue target 75 ms";

  test("reads the final DS counters and never guesses omitted metrics", async () => {
    const { sessionHealth } = await import("./lib/sessionHealth.ts");
    const log = ["[session] start  test", audio, end()].join("\n");
    const h = sessionHealth(log);
    assert.deepEqual(h, {
      status: "closed",
      summary: { durationSeconds: 3723, frames: 12345, gameSaves: 2, statesSaved: 3, statesLoaded: 1, fpsDropSeconds: 7, hangs: null },
      audio: { underruns: 19, silenceMs: 803, droppedFrames: 3, deviceEvents: 2, queueTargetMs: 75 },
      truncated: false,
    });
  });

  test("3DS file prefix, cumulative pacing, and absent optional counters", async () => {
    const { sessionHealth } = await import("./lib/sessionHealth.ts");
    const lines = [
      "      0 12:00:00| [session] start  test",
      "    120 12:00:02| [pacing] audio: 7 underruns (140 ms of silence), 7 refills, 2 dropped; queue min 0.1 ms, target 90 ms",
      "    240 12:00:04| [pacing] audio: 12 underruns (200 ms of silence), 8 refills, 3 dropped; queue min 0.1 ms, target 90 ms",
      "    240 12:00:04| [audio] the sound ran out 5 times in the last second (queue target 90 ms)",
      "    240 12:00:04| [session] end  0h00m04s  240 frames  reason: the game ended  game saves: 0  last screen: none",
    ];
    const h = sessionHealth(lines.join("\r\n"));
    assert.equal(h.status, "closed");
    assert.equal(h.audio, null, "pacing is not a final audio summary");
    assert.deepEqual(h.summary, { durationSeconds: 4, frames: 240, gameSaves: 0, statesSaved: null, statesLoaded: null, fpsDropSeconds: null, hangs: null });
    const withAudio = sessionHealth([...lines.slice(0, -1), audio, lines.at(-1)].join("\n"));
    assert.equal(withAudio.audio.underruns, 19);
  });

  test("a new session after restart never inherits the preceding session or audio", async () => {
    const { sessionHealth } = await import("./lib/sessionHealth.ts");
    const previous = ["[session] start  test", audio, end("restarted from the menu")];
    const current = sessionHealth([...previous, "[session] start  test", "[pacing] audio: 1 underruns (10 ms of silence), 1 refills, 0 dropped; queue min 0.1 ms, target 90 ms"].join("\n"));
    assert.deepEqual(current, { status: "incomplete", summary: null, audio: null, truncated: false });
    const crash = sessionHealth([...previous, "[session] start  test", "[session] end  reason: stopped without closing  exit code: 1"].join("\n"));
    assert.equal(crash.status, "unexpected");
    assert.equal(crash.summary, null);
    assert.equal(crash.audio, null);
    const boot = sessionHealth([...previous, "[boot] ARM9 02000000..02001000, entry 02000000"].join("\n"));
    assert.equal(boot.status, "incomplete");
    assert.equal(boot.summary, null);
    const newStart = sessionHealth([...previous, "[session] log 2026-01-01_12-00-00"].join("\n"));
    assert.equal(newStart.status, "incomplete");
    const currentEnded = sessionHealth([...previous, "[session] start  test", "[session] end  0h00m01s  60 frames  reason: crashed  game saves: 0  last screen: none"].join("\n"));
    assert.equal(currentEnded.status, "crash");
    assert.equal(currentEnded.summary.durationSeconds, 1);
    assert.equal(currentEnded.audio, null);
  });

  test("crashes without a summary are identified without manufacturing duration, audio or FPS", async () => {
    const { sessionHealth } = await import("./lib/sessionHealth.ts");
    for (const fatal of ["[fatal] test at frame 10; the game stopped", "fatal: test failure"]) {
      const current = sessionHealth(["[session] start  test", fatal].join("\n"));
      assert.deepEqual(current, { status: "crash", summary: null, audio: null, truncated: false });
    }
    const interrupted = sessionHealth(end("terminated by signal"));
    assert.equal(interrupted.status, "interrupted");
    assert.equal(interrupted.summary.frames, 12345);
  });

  test("a truncated tail may contain a real summary; partial, overflowing and unrelated lines are not numbers", async () => {
    const { sessionHealth } = await import("./lib/sessionHealth.ts");
    const h = sessionHealth(end(), true);
    assert.equal(h.truncated, true);
    assert.equal(h.summary.durationSeconds, 3723);
    assert.equal(h.audio, null);
    for (const bad of [
      "[session] end  1h02m03s  12345 frames",
      end().replace("02m", "99m"),
      end().replace("12345 frames", "999999999999999999999 frames"),
      "[session] end  1h02m03s  12345 frames  reason: stopped",
      'unexpected text "[session] end  0h00m01s  60 frames  reason: crashed  game saves: 1  last screen: none"',
    ]) {
      const h = sessionHealth(bad, true);
      assert.equal(h.summary, null);
      assert.equal(h.audio, null);
    }
    const invalidAudio = sessionHealth(audio.replace("19 underruns", "99999999999999999 underruns"));
    assert.equal(invalidAudio.audio, null);
    const last = sessionHealth(["[session] start  test", audio, audio.replace("19 underruns", "21 underruns"), end()].join("\n"));
    assert.equal(last.audio.underruns, 21, "final record, not a sum");
  });

  test("late success and late failure from a different log cannot replace the selection", async () => {
    const { readWhileSelected } = await import("./lib/sessionHealth.ts");
    const pending = new Map(), values = [], errors = [];
    const read = (name) => new Promise((resolve, reject) => pending.set(name, { resolve, reject }));
    const done = (name, value) => values.push([name, value]);
    const failed = (name, error) => errors.push([name, error]);
    const stopA = readWhileSelected("A", read, done, failed);
    stopA();
    const stopB = readWhileSelected("B", read, done, failed);
    pending.get("B").resolve("B text");
    pending.get("A").resolve("stale A text");
    await Promise.resolve();
    assert.deepEqual(values, [["B", "B text"]]);
    stopB();
    const stopC = readWhileSelected("C", read, done, failed);
    stopC();
    const stopD = readWhileSelected("D", read, done, failed);
    pending.get("C").reject(Error("stale error"));
    pending.get("D").reject(Error("selected error"));
    await Promise.resolve();
    await Promise.resolve();
    assert.equal(errors.length, 1);
    assert.equal(errors[0][0], "D");
    stopD();
    const source = sources("components/Dialogs.tsx");
    assert.ok(source.includes("loaded?.name === sel"));
    assert.ok(source.includes("return readWhileSelected(sel, (name) => readLog(name, log.game)"));
  });

  test("the summary labels preview data, exposes real counts and stays beside the raw log", async () => {
    const { SessionHealth } = await import("./components/SessionHealth.tsx");
    const tree = SessionHealth({ log: { text: end(), truncated: true, size: 12 }, preview: true });
    const serialized = JSON.stringify(tree);
    assert.match(serialized, /app.preview/);
    assert.match(serialized, /logs.health.truncated/);
    assert.match(serialized, /1:02:03/);
    assert.match(serialized, /logs.health.unknown/);
    assert.ok(sources("components/Dialogs.tsx").includes('aria-label={t("logs.health.rawLog")}'));
    assert.ok(sources("styles/mobile.css").includes(".health-more summary { min-height: 44px; }"));
  });
});

describe("Organised desktop file shortcuts", () => {
  test("prepared game, artwork and cartridge shortcuts resolve to their actual directories", () => {
    const native = readFileSync(join(root, "src-tauri/src/commands/launcher.rs"), "utf8");
    assert.ok(native.includes('game: d.game().display().to_string()'));
    assert.ok(native.includes('"game" => shots::open_folder(&dirs().game())'));
    assert.ok(native.includes('"artwork" => shots::open_folder(&dirs().art_of(game::version()))'));
    assert.ok(native.includes('"cartridge" => shots::open_folder(&dirs().cartridge())'));
    const settings = sources("pages/settings/Saves.tsx");
    assert.ok(settings.includes('["artwork", paths?.artwork]'));
    assert.ok(settings.includes('["cartridge", paths?.cartridge]'));
    assert.ok(settings.includes('title={path ?? undefined}'));
    assert.ok(native.includes('(!cfg!(target_os = "android")).then('), "private Android folders are not exposed");
  });
  test("layout status is read only from the actual desktop override; normal installations make no claim", () => {
    const native = readFileSync(join(root, "src-tauri/src/commands/launcher.rs"), "utf8");
    const backend = readFileSync(join(root, "src-tauri/src/desktop_layout.rs"), "utf8");
    const settings = sources("pages/settings/Saves.tsx");
    assert.ok(native.includes("desktop_layout::override_status()"));
    assert.ok(native.includes('serde(rename = "layoutStatus", skip_serializing_if = "Option::is_none")'));
    assert.ok(backend.includes('var_os("IE_RECOMP_DIR")'));
    assert.ok(backend.includes("if organised(root)"));
    assert.ok(backend.includes('copy_in_progress(&root.join("game"))'));
    assert.ok(settings.includes("!android && paths?.layoutStatus"));
    assert.doesNotMatch(sources("data/source.ts").split("export async function folders()")[1].split("export async function importInstall")[0],
      /layoutStatus:\s*"/, "the browser never invents a real migration status");
  });
});

describe("Mobile library actual last session", () => {
  test("only a real valid timestamp is displayed, never a placeholder date", async () => {
    const { MobileLibrary } = await import("./components/MobileLibrary.tsx");
    const base = { id: "YEEF", game: "ie1", nameKey: "games.ie1", region: "FR", ready: true, supported: true, art: "a12", current: true };
    const props = { current: "YEEF", onPick() {}, onAdd() {} };
    const withLog = MobileLibrary({ ...props, games: [{ ...base, lastSession: Date.UTC(2026, 11, 29, 12) }] });
    assert.match(JSON.stringify(withLog), /games.lastSession/);
    for (const lastSession of [undefined, 0, -1, Number.NaN, Number.MAX_VALUE]) {
      const noLog = MobileLibrary({ ...props, games: [{ ...base, lastSession }] });
      assert.doesNotMatch(JSON.stringify(noLog), /games.lastSession/);
    }
  });
});

describe("Real graphics profiles", () => {
  test("light preserves the DS modern font and never changes gameplay or frame pacing", async () => {
    const { graphicsPresetChanges } = await import("./lib/graphicsPresets.ts");
    const input = { "video.text_font": "modern", "video.fps_cap": "60", "audio.volume": "20" };
    const light = graphicsPresetChanges("light", input, false, true);
    assert.deepEqual(light, { "video.resolution_3d": "2", "video.smooth_textures": "false", "video.hd_textures": "false", "video.post_aa": "off" });
    assert.equal(graphicsPresetChanges("light", input, true, true)["video.resolution_3d"], "1");
    assert.equal(graphicsPresetChanges("light", {}, false, false)["video.resolution_3d"], "1");
  });
  test("adaptive stays within real renderer capabilities and custom is honest", async () => {
    const { graphicsPresetChanges, activeGraphicsPreset, graphicsPresets } = await import("./lib/graphicsPresets.ts");
    for (const ctr of [false, true]) for (const gpu of [false, true]) for (const p of graphicsPresets) {
      const values = graphicsPresetChanges(p, {}, ctr, gpu);
      assert.equal(activeGraphicsPreset(values, ctr, gpu), p);
      assert.equal(values["video.post_aa"], p === "adaptive" && gpu ? "smaa" : "off");
      assert.equal(activeGraphicsPreset({ ...values, "video.hd_textures": "true" }, ctr, gpu), null);
    }
  });
});

describe("Serialized settings writes", () => {
  test("coalesces waiting slider changes only for the same edition", async () => {
    const { settingsQueue } = await import("./lib/settingsQueue.ts");
    const calls = [], finishes = [];
    const queue = settingsQueue((changes, expected) => new Promise(resolve => {
      calls.push({ changes, expected }); finishes.push(resolve);
    }));
    const a = queue.write({ volume: "10" }, "BEEF");
    const b = queue.write({ volume: "20" }, "BEEF");
    const c = queue.write({ volume: "30", fps: "60" }, "BEEF");
    const d = queue.write({ volume: "40" }, "AXGP");
    assert.deepEqual(calls, [{ changes: { volume: "10" }, expected: "BEEF" }]);
    finishes.shift()({ volume: "10" }); await a;
    assert.deepEqual(calls[1], { changes: { volume: "30", fps: "60" }, expected: "BEEF" });
    finishes.shift()({ volume: "30", fps: "60" }); assert.deepEqual(await b, await c);
    assert.deepEqual(calls[2], { changes: { volume: "40" }, expected: "AXGP" });
    finishes.shift()({ volume: "40" }); await d; await queue.idle();
  });
  test("a failed earlier edition cannot block later writes or leave reads waiting", async () => {
    const { settingsQueue } = await import("./lib/settingsQueue.ts");
    const queue = settingsQueue(async (changes, expected) => {
      if (expected === "old") throw Error("edition changed");
      return changes;
    });
    const old = queue.write({ volume: "10" }, "old");
    const fresh = queue.write({ volume: "20" }, "new");
    await assert.rejects(old, /edition changed/);
    assert.deepEqual(await fresh, { volume: "20" }); await queue.idle();
  });
});

describe("Touch search, keyboard viewport and overlay focus", () => {
  test("search selection remains valid with no results and a changing asynchronous list", async () => {
    const { searchSelection } = await import("./lib/search.ts");
    assert.equal(searchSelection(0, 0, 1), -1);
    assert.equal(searchSelection(-1, 0, -1), -1);
    assert.equal(searchSelection(-1, 4), 0);
    assert.equal(searchSelection(12, 3), 2);
    assert.equal(searchSelection(2, 3, 1), 2);
    assert.equal(searchSelection(0, 3, -1), 0);
    assert.equal(searchSelection(1, 3, 1), 2);
  });

  test("visual viewport accounts for keyboard and pan without treating pinch zoom as keyboard", async () => {
    const { touchViewport } = await import("./lib/mobile.ts");
    assert.deepEqual(touchViewport(840, 840, 0), { height: 840, top: 0, bottom: 0, compact: false });
    assert.deepEqual(touchViewport(840, 490, 0), { height: 490, top: 0, bottom: 350, compact: false });
    assert.deepEqual(touchViewport(400, 180, 20), { height: 180, top: 20, bottom: 200, compact: true });
    assert.deepEqual(touchViewport(240, 240, 0), { height: 240, top: 0, bottom: 0, compact: true });
    assert.equal(touchViewport(840, 420, 10, 2), null);
    assert.equal(touchViewport(0, 100, 0), null);
    assert.equal(touchViewport(400, NaN, 0), null);
  });

  test("disabled, negative-tabindex, hidden and zero-area controls cannot trap keyboard focus", async () => {
    const { isTabbable } = await import("./lib/dialogFocus.ts");
    const el = (patch = {}) => ({ tabIndex: 0, matches: () => false, closest: () => null, getBoundingClientRect: () => ({ width: 44, height: 28 }), ...patch });
    assert.equal(isTabbable(el()), true);
    assert.equal(isTabbable(el({ tabIndex: -1 })), false);
    assert.equal(isTabbable(el({ matches: () => true })), false);
    assert.equal(isTabbable(el({ closest: () => ({}) })), false);
    assert.equal(isTabbable(el({ getBoundingClientRect: () => ({ width: 0, height: 0 }) })), false);
  });

  test("search is a named closable dialog and consumes IME composition without opening a record", () => {
    const search = sources("components/Search.tsx");
    assert.match(search, /aria-modal="true"/);
    assert.match(search, /useDialogFocus\(box, true, \{ initialFocus: input \}\)/);
    assert.match(search, /nativeEvent\.isComposing/);
    assert.match(search, /search-close[^\n]*aria-label=\{t\("app.close"\)\}/);
    assert.match(search, /type="search" enterKeyHint="search" aria-label=/);
    assert.match(search, /role="combobox" aria-autocomplete="list"/);
    assert.match(search, /aria-activedescendant=\{selected >= 0 \? optionId\(selected\) : undefined\}/);
    assert.match(search, /role="option" id=\{optionId\(i\)\} tabIndex=\{-1\}/);
    const css = sources("styles/mobile.css");
    assert.match(css, /var\(--touch-vp-bottom, 0px\)/);
    assert.match(css, /html\[data-compact-touch-viewport\] \.modal \{ overflow-y: auto/);
    assert.match(css, /:where\(html:not\(\[data-touch-portrait\]\)\) \.app/);
    assert.match(sources("lib/mobile.ts"), /window.screen.orientation\?\.type.startsWith\("portrait"\)/);
    assert.match(sources("lib/nav.ts"), /if \(top\) trapTab\(top, e\)/);
  });
});

describe("Gallery touch gesture arbitration and bounded zoom", () => {
  const size = { width: 400, height: 300 };
  const p = (x, y) => ({ x, y });

  test("at fit: horizontal swipe navigates once, vertical scroll and short drags never zoom", async () => {
    const { GalleryGesture, FIT_VIEW } = await import("./lib/galleryGestures.ts");
    const g = new GalleryGesture();
    g.down(1, p(300, 100), FIT_VIEW, size);
    assert.deepEqual(g.move(1, p(200, 104), size), {});
    assert.deepEqual(g.up(1, p(100, 110), FIT_VIEW, size), { swipe: 1 });
    assert.deepEqual(g.up(1, p(100, 110), FIT_VIEW, size), {}, "duplicate release cannot navigate twice");
    g.down(2, p(100, 110), FIT_VIEW, size);
    assert.deepEqual(g.up(2, p(250, 130), FIT_VIEW, size), { swipe: -1 });
    g.down(3, p(100, 100), FIT_VIEW, size);
    assert.deepEqual(g.up(3, p(170, 240), FIT_VIEW, size), {}, "vertical gesture is not a swipe or tap");
    g.down(4, p(100, 100), FIT_VIEW, size);
    assert.deepEqual(g.up(4, p(115, 100), FIT_VIEW, size), {}, "short drag is not a tap");
    g.down(5, p(100, 100), FIT_VIEW, size);
    assert.deepEqual(g.up(5, p(102, 102), FIT_VIEW, size), { tap: p(102, 102) });
  });

  test("zoom anchor preserves image location and bounded relative pan is never a page swipe", async () => {
    const { GalleryGesture, FIT_VIEW, MAX_ZOOM, anchoredZoom, stepZoom } = await import("./lib/galleryGestures.ts");
    assert.deepEqual(anchoredZoom(FIT_VIEW, 2, p(100, 75), p(100, 75), size), { zoom: 2, x: 25, y: 25 });
    const center = { zoom: 2, x: 50, y: 50 };
    const pan = anchoredZoom(center, 2, p(100, 100), p(140, 130), size);
    assert.equal(pan.zoom, 2);
    assert.ok(Math.abs(pan.x - 40) < 1e-8 && Math.abs(pan.y - 40) < 1e-8);
    assert.deepEqual(anchoredZoom(center, 2, p(0, 0), p(1000, -1000), size), { zoom: 2, x: 0, y: 100 });
    assert.equal(stepZoom(center, 100).zoom, MAX_ZOOM);
    assert.deepEqual(stepZoom(center, -100), FIT_VIEW);
    const g = new GalleryGesture();
    g.down(1, p(100, 100), center, size);
    const result = g.up(1, p(220, 100), center, size);
    assert.equal(result.view.zoom, 2);
    assert.ok(Math.abs(result.view.x - 20) < 1e-8 && Math.abs(result.view.y - 50) < 1e-8);
    assert.ok(!result.swipe && !result.tap);
  });

  test("pinch is anchored and bounded, its surviving finger pans but cannot tap or swipe", async () => {
    const { GalleryGesture, FIT_VIEW, MAX_ZOOM } = await import("./lib/galleryGestures.ts");
    const g = new GalleryGesture();
    g.down(1, p(150, 150), FIT_VIEW, size);
    g.down(2, p(250, 150), FIT_VIEW, size);
    const v1 = g.move(2, p(350, 150), size).view;
    assert.equal(v1.zoom, 2);
    assert.equal(v1.x, 37.5, "moving midpoint translates while zooming");
    const v2 = g.move(1, p(0, 150), size).view;
    assert.equal(v2.zoom, MAX_ZOOM);
    const released = g.up(2, p(350, 150), v2, size);
    assert.equal(released.view.zoom, MAX_ZOOM);
    const last = g.up(1, p(160, 150), released.view, size);
    assert.ok(last.view && !last.swipe && !last.tap);
    assert.equal(g.active, false);
    g.down(3, p(10, 10), FIT_VIEW, size);
    g.down(4, p(90, 10), FIT_VIEW, size);
    assert.deepEqual(g.move(4, p(15, 10), size), { view: FIT_VIEW });
    g.up(4, p(15, 10), FIT_VIEW, size);
    assert.deepEqual(g.up(3, p(190, 10), FIT_VIEW, size), {}, "pinch back to fit must not turn into a swipe");
  });

  test("pointer cancellation, third finger and changed viewport discard the gesture safely", async () => {
    const { GalleryGesture, FIT_VIEW } = await import("./lib/galleryGestures.ts");
    const g = new GalleryGesture();
    g.down(1, p(200, 100), FIT_VIEW, size);
    g.cancel(1);
    assert.deepEqual(g.up(1, p(0, 100), FIT_VIEW, size), {});
    g.down(2, p(100, 100), FIT_VIEW, size);
    g.down(3, p(200, 100), FIT_VIEW, size);
    g.down(4, p(300, 100), FIT_VIEW, size);
    assert.deepEqual(g.move(3, p(250, 100), size), {});
    for (const id of [4, 3, 2]) assert.deepEqual(g.up(id, p(0, 100), FIT_VIEW, size), {});
    g.down(5, p(200, 100), FIT_VIEW, size);
    assert.deepEqual(g.up(5, p(0, 100), FIT_VIEW, { width: 300, height: 400 }), {});
    g.down(6, p(200, 100), FIT_VIEW, size);
    g.down(7, p(210, 100), FIT_VIEW, size);
    g.cancel(7);
    assert.deepEqual(g.up(6, p(0, 100), FIT_VIEW, size), {});
  });

  test("real lightbox wires pointer lifecycle, suppresses touch clicks, gives named zoom buttons, and lets fit scroll vertically", () => {
    const src = sources("pages/Gallery.tsx"), css = sources("styles/gallery.css");
    assert.match(src, /onPointerUp=\{onStageUp\} onPointerCancel=\{onStageCancel\} onLostPointerCapture=\{onStageCancel\}/);
    assert.match(src, /suppressTouchClick\.current \|\| native\.pointerType === "touch"/);
    assert.match(src, /result\.swipe && shown\.length > 1/);
    assert.match(src, /aria-label=\{t\("gallery.zoomOut"\)\} disabled=\{zoom <= 1\}/);
    assert.match(src, /aria-label=\{t\("gallery.zoomIn"\)\} disabled=\{zoom >= MAX_ZOOM\}/);
    assert.match(css, /\.shot-viewport \{[^}]*touch-action: pan-y/);
    assert.match(css, /\.shot-viewport\.zoomed \{[^}]*touch-action: none/);
    assert.match(css, /\.shot-viewport\.is-gesturing \.shot-big \{ transition: none/);
    assert.match(sources("styles/mobile.css"), /\.modal\.shot-view \{ overflow-y: auto; overscroll-behavior: contain/);
  });
});

describe("Mobile editor panes, honest numeric drafts and responsive controls", () => {
  test("virtual rows use their real touch size and resize keys, without changing desktop spacing", async () => {
    const { editorRowHeight } = await import("./lib/editorTouch.ts");
    assert.equal(editorRowHeight(38, false), 38);
    assert.equal(editorRowHeight(42, false), 42);
    assert.equal(editorRowHeight(38, true), 48);
    assert.equal(editorRowHeight(42, true), 48);
    const parts = sources("pages/editor/parts.tsx"), shops = sources("pages/editor/ShopsTab.tsx"), css = sources("styles/mobile.css");
    assert.match(parts, /useEditorRowHeight\(38\)/);
    assert.match(parts, /useEditorRowHeight\(42\)/);
    assert.match(shops, /useEditorRowHeight\(42\)/);
    assert.match(parts, /itemHeight=\{rowHeight\} gap=\{4\}/);
    assert.match(shops, /itemHeight=\{rowHeight\} gap=\{4\}/);
    assert.match(css, /\.ed \.wk-lines \.mv, \.ed \.wk-lines \.who \{ height: 48px; min-height: 48px/);
    assert.match(css, /\.ed \.wk-list \{ min-height: 0; max-height: none/);
  });

  test("opening, closing and repeated choices reveal the correct actual editor pane", async () => {
    const { pickerPane, editorPaneSelector } = await import("./lib/editorTouch.ts");
    assert.equal(pickerPane(false, true), "list");
    assert.equal(pickerPane(true, false), "detail");
    assert.equal(pickerPane(true, true), null, "multi-add remains in the picker");
    assert.equal(pickerPane(false, false), null);
    assert.equal(editorPaneSelector("list"), ".ed .wk-list");
    assert.equal(editorPaneSelector("detail"), ".ed .ed-record");
    assert.equal(editorPaneSelector("pitch"), ".ed .ed-pitch-group");
    for (const tab of ["Players", "Teams", "Moves", "Matches", "Shops"]) {
      const page = sources(`pages/editor/${tab}Tab.tsx`);
      assert.match(page, /ed-record" tabIndex=\{-1\}/);
      assert.match(page, /<EditorBack \/>/);
    }
    assert.match(sources("pages/editor/parts.tsx"), /if \(pane\) showEditorPane\(pane\)/);
    assert.match(sources("lib/editorTouch.ts"), /el\.focus\(\{ preventScroll: true \}\)/);
    assert.match(sources("pages/editor/TeamsTab.tsx"), /useChoosing<true>\(team\?\.id, false\)/, "formation mode does not open the picker");
  });

  test("numeric draft accepts full-width digits, never misreads decimal/negative paste or displays a false clamped value", async () => {
    const { editorNumber } = await import("./lib/editorTouch.ts");
    assert.deepEqual(editorNumber("１２", 8, 1, 99), { text: "12", gave: 12, invalid: false });
    assert.deepEqual(editorNumber("00012", 8, 1, 99), { text: "12", gave: 12, invalid: false });
    assert.deepEqual(editorNumber("999", 8, 1, 99), { text: "99", gave: 99, invalid: false });
    assert.deepEqual(editorNumber("", 8, 1, 99), { text: "", gave: 8, invalid: true });
    assert.deepEqual(editorNumber("0", 8, 1, 99), { text: "0", gave: 8, invalid: true });
    assert.deepEqual(editorNumber("0", 8, 0, 99), { text: "0", gave: 0, invalid: false });
    assert.deepEqual(editorNumber("-5", 8, 0, 99), { text: "-5", gave: 8, invalid: true });
    assert.deepEqual(editorNumber("1.5", 8, 0, 99), { text: "1.5", gave: 8, invalid: true });
    const parts = sources("pages/editor/parts.tsx");
    assert.match(parts, /enterKeyHint="done"/);
    assert.match(parts, /aria-invalid=\{draft\?\.invalid \|\| undefined\}/);
    assert.match(parts, /e\.nativeEvent\.isComposing/);
    assert.match(parts, /e\.currentTarget\.blur\(\)/);
  });

  test("small screens lay out fields and real 44px item actions without clipping, with a pitch that fits and an accessible roster", () => {
    const css = sources("styles/mobile.css"), team = sources("pages/editor/TeamsTab.tsx"), editor = sources("pages/Editor.tsx");
    assert.match(css, /\.ed \.ed-val \{ grid-template-columns: 24px minmax\(0, 1fr\) 64px/);
    assert.match(css, /\.ed-shop \.its \{ grid-template-columns: minmax\(0, 1fr\)/);
    assert.match(css, /\.ed-it-acts button \{ width: 44px; height: 44px/);
    // The whole pitch is on the screen: no width of its own, nothing to slide, and four cards fit beside each other.
    assert.doesNotMatch(css, /\.ed-pitch-wrap[^}]*(?:overflow-x|min-width: [1-9])/);
    assert.match(team, /size\[0\] \/ 4\) - 3/);
    assert.match(team, /ed-touch-roster/);
    assert.match(team, /dragRef\.current/);
    assert.match(team, /s\.id !== e\.pointerId/);
    assert.match(team, /onLostPointerCapture=\{cancel\}/);
    assert.match(team, /label=\{t\("editor.nudgeLeft"\)\}/);
    assert.match(editor, /saving\.current \|\| !\(pending \|\| book\.again\)/);
    assert.match(editor, /inert=\{busy\} aria-busy=\{busy\}/);
    assert.match(editor, /editor3dsData\(lang, game.id\)/);
    assert.match(editor, /editorData\(game.id\)/);
    assert.match(editor, /editorSave\([^\n]*game.id\)/);
    assert.match(editor, /drafts.get\(key\) === draft/);
    assert.match(sources("pages/editor/PlayersTab.tsx"), /<SaveEditor gameCode=\{gameCode\}/);
    assert.match(css, /\.editor-work-bar, \.rando-work-bar \{ position: sticky/);
    assert.match(css, /\.ed\[aria-busy="false"\] \+ \.editor-work-bar:has\(\.act:disabled\) \{ position: static/);
    assert.match(css, /html\[data-compact-touch-viewport\]/);
  });
});

describe("Mobile randomizer interaction and edition-aware mods", () => {
  test("rapid input or IME cannot launch a duplicate generation or change its draft while busy", () => {
    const randomizer = sources("components/Randomizer.tsx");
    assert.match(randomizer, /if \(!ok \|\| generating\.current\) return;\s*generating\.current = true;/);
    assert.match(randomizer, /randomizerGenerate\(seed\.trim\(\), \{ \.\.\.\(ie3 \? opt3 : opt\) \}, gameCode\)/);
    assert.match(randomizer, /readOnly=\{busy\}/);
    assert.match(randomizer, /onChange=\{busy \? undefined :/);
    assert.match(randomizer, /!e\.nativeEvent\.isComposing && e\.nativeEvent\.keyCode !== 229/);
  });

  test("spoiler and copy asynchronous results are ignored when the displayed request is no longer current", () => {
    const randomizer = sources("components/Randomizer.tsx");
    assert.match(randomizer, /randomizerSpoiler\(spoilerOf, gameCode\)/);
    assert.match(randomizer, /spoilerTurn\.current === turn/);
    assert.match(randomizer, /copyTurn\.current !== turn/);
    assert.match(randomizer, /seedInput\.current\?\.select\(\)/);
    assert.match(randomizer, /"randomizer.copySelect"/);
  });

  test("mod links reveal the new detail rather than leaving touch users on a different row", () => {
    const mods = sources("pages/Mods.tsx");
    assert.match(mods, /<Randomizer gameCode=\{gameCode\}/);
    assert.match(mods, /selectAndReveal\(c\.id, true, true\)/);
    assert.match(mods, /onJump=\{\(id\) => selectAndReveal\(id, true, true\)\}/);
    assert.match(mods, /revealMobile\("\.mod-detail", true\)/);
  });
});

describe("Verified runtime display and notification settings parity", () => {
  test("desktop window sizing applies only to actual scaled layouts, including integer scale on a second monitor", async () => {
    const { displayScreenControls } = await import("./lib/scale.ts");
    for (const ctr of [false, true]) {
      const plain = displayScreenControls(ctr, false, false);
      for (const layout of ["stacked", "side-by-side"]) {
        assert.equal(plain.showWindowScale(layout), true);
        assert.equal(plain.showIntegerScale(layout), true);
      }
      for (const layout of ["single", "hybrid", "phone", undefined]) {
        assert.equal(plain.showWindowScale(layout), false);
        assert.equal(plain.showIntegerScale(layout), false);
      }
      const wide = displayScreenControls(ctr, true, false);
      assert.equal(wide.showWindowScale("stacked"), false);
      assert.equal(wide.showIntegerScale("stacked"), false);
      const second = displayScreenControls(ctr, true, true);
      assert.equal(second.showWindowScale("stacked"), false);
      assert.equal(second.showIntegerScale("hybrid"), true);
      assert.equal(second.showPip("single"), false);
      assert.equal(wide.showPip("hybrid"), ctr, "only 3DS uses its PiP flag in effective widescreen Single layout");
    }
  });

  test("3DS font values match actual traced game and Barlow font implementations; DS phone hides unavailable settings", () => {
    const display = sources("pages/settings/Display.tsx");
    assert.match(display, /values=\{\["ds", "game_hd", "sharp"\]\} labels=\{\[t\("settings.textFont.original"\), t\("settings.textFont.originalSharp"\), "Barlow"\]\}/);
    assert.match(display, /dsPhone \? <p className="opt-note">\{t\("settings.mobile.originalFont"\)\}/);
    assert.match(display, /\(!android \|\| ctr\) && <Opt k="vsync"/);
    assert.match(display, /showWindowScale\(g\["video.layout"\]\) && <Opt k="windowScale"/);
    assert.match(display, /showIntegerScale\(g\["video.layout"\]\) && <Opt k="integerScale"/);
    assert.match(display, /t\("settings.cameraZoom.desc3ds"\)/);
    assert.match(display, /apis.includes\(configuredApi\) \? configuredApi : undefined/);
    assert.match(display, /supportedGpuApis\.map/);
    assert.match(display, /apiValue === "auto" \? t\("settings.hdTextures.autoConditional"\)/);
    assert.match(sources("components/Binder.tsx"), /settings.binder.unusedTriggers3ds/);
  });

  test("achievement notices use the actual shared runtime preference, and muted sound cannot change the background toggle", () => {
    const accessibility = sources("pages/settings/Accessibility.tsx"), sound = sources("pages/settings/Sound.tsx");
    assert.match(accessibility, /g\["ui.achievement_popups"\] !== undefined/);
    assert.match(accessibility, /k="gameA11y.achievementPopups">\{toggle\("ui.achievement_popups"\)\}/);
    assert.match(sources("pages/settings/sections.ts"), /"achievementPopups"/);
    assert.match(sound, /k="sound.muteUnfocused"[^\n]*onChange=\{muted \? undefined :/);
    assert.match(sources("pages/settings/Launcher.tsx"), /disabled=\{!themesOffered\}/);
    assert.match(sources("app/useSearchItems.ts"), /k !== "pip" \|\| ctr/);
    const controls = sources("pages/settings/Controls.tsx");
    assert.match(controls, /setPadChoice\(choice, false\)/);
    assert.match(controls, /save\(\{ "ui.button_icons": choice \}\)/);
    assert.match(controls, /setPad\(savedPad as PadChoice\)/);
    assert.match(controls, /value=\{padChoices.indexOf\(pad\)\} disabled=\{!g\}/);
  });
});

describe("Local session comparison", () => {
  const end = "[session] end  0h01m30s  5000 frames  reason: closed the window  game saves: 0  seconds with FPS drops: 15  last screen: example";
  const audio = "[audio] 9 underruns (120 ms of silence), 0 frames dropped, 0 device events; queue target 75 ms";
  test("compares distinct logs of the exact edition only", async () => {
    const { comparableLogs } = await import("./lib/sessionHealth.ts");
    const first = { name: "A", game: "ie1" }, second = { name: "B", game: "ie1" };
    assert.deepEqual(comparableLogs(first, [first, second, { name: "C", game: "ie1jp" }, { name: "A", game: "ie2firestorm" }]), [second]);
  });
  test("wall-clock underruns per minute only when duration and final audio are known", async () => {
    const { sessionHealth, sessionRates } = await import("./lib/sessionHealth.ts");
    assert.deepEqual(sessionRates(sessionHealth(`${audio}\n${end}`)), { duration: 90, fpsDrops: 15, underruns: 9, underrunsPerMinute: 6, silenceMs: 120 });
    assert.equal(sessionRates(sessionHealth(end)).underrunsPerMinute, null);
    assert.equal(sessionRates(sessionHealth(audio)).underrunsPerMinute, null);
    assert.equal(sessionRates(sessionHealth(`${audio}\n${end.replace("01m30s", "00m00s")}`)).underrunsPerMinute, null);
    assert.equal(sessionRates(sessionHealth(`${audio.replace("9 underruns", "0 underruns")}\n${end}`)).underrunsPerMinute, 0);
  });
  test("scale only from explicit DS and 3DS log events, never inferred fixed settings", async () => {
    const { recordedResolution } = await import("./lib/sessionHealth.ts");
    assert.equal(recordedResolution(end), null);
    assert.deepEqual(recordedResolution(`[video] 3D resolution: auto, from x2\n[session] start  test\n[video] 3D resolution (auto): x2 -> x1 (a frame's work 7.0 ms, 5.0 ms of it at the 3D resolution, frame 16.7 ms)\n[3d] resolution: x1\n${end}`), { scale: 1, autoObserved: true });
    assert.deepEqual(recordedResolution(`[session] start  test\n 0 12:00:00| video: 3D resolution: auto, starting at x3\nvideo: 3D resolution (auto): x3 -> x2 (work 1.0 ms, scaled 0.1 ms, budget 16.6 ms)\n${end}`), { scale: 2, autoObserved: true });
    assert.deepEqual(recordedResolution(`[3d] resolution: x2\n${end}`), { scale: 2, autoObserved: false });
    assert.equal(recordedResolution(`[3d] resolution: x2\n${end}\n[session] start  different`), null);
    assert.equal(recordedResolution(`[3d] resolution: x2\n${end}\n[session] log 2026-01-01_00-00-00-2`), null);
  });
});

describe("Edition-bound log export and report attachments", () => {
  test("copy and export carry the exact selected stem across picker and IPC", () => {
    const source = sources("data/source.ts");
    const exp = source.slice(source.indexOf("export async function exportLog("), source.indexOf("export async function reportInfo("));
    assert.ok(exp.indexOf("const { name, game: expectedGame } = l") < exp.indexOf("await save("));
    assert.match(exp, /invoke<boolean>\("export_log", \{ name, path, expectedGame \}\)/);
    assert.match(exp, /invoke<boolean>\("export_log", \{ name, expectedGame, defaultName, filterTitle \}\)/);
    assert.match(source, /invoke\("copy_log", \{ name, expectedGame \}\)/);
    assert.match(sources("components/Dialogs.tsx"), /copyLog\(log.name, log.game\)/);
  });
  test("report form captures edition and explicit log, never auto-attaches another edition", () => {
    const dialogs = sources("components/Dialogs.tsx");
    assert.match(dialogs, /const reportGame = useRef\(game\).current/);
    assert.match(dialogs, /l.find\(\(x\) => x.game === reportGame.stem\) \?\? null/);
    assert.match(dialogs, /logGame: withLog && log \? log.game : undefined, gameCode: reportGame.id/);
    assert.match(dialogs, /const snapshot = report\(\);\n +void saveReport\(snapshot\)/);
    assert.match(dialogs, /disabled=\{busy \|\| mismatchedLog\}/);
  });
});

describe("Touch account profile and one-time code handling", () => {
  test("birth-year validation rejects partial and future input instead of parsing a different irreversible year", async () => {
    const { birthYearInput } = await import("./lib/accountInputs.ts");
    assert.equal(birthYearInput("2005", 2026), 2005);
    assert.equal(birthYearInput(" ２００５ ", 2026), 2005);
    for (const bad of ["", "200x", "2005.5", "2005a", "2e03", "0000", "2027", "05"]) assert.equal(birthYearInput(bad, 2026), null);
  });
  test("authenticator code retains leading zeros, grouped and fullwidth digits, rejects partial/non-code input", async () => {
    const { totpCodeInput } = await import("./lib/accountInputs.ts");
    assert.equal(totpCodeInput(" ００１ ２３４ "), "001234");
    assert.equal(totpCodeInput("000000"), "000000");
    for (const bad of ["", "12345", "1234567", "123-456", "a123456"]) assert.equal(totpCodeInput(bad), null);
  });
  test("request gate rejects duplicate touch submits and releases after completion", async () => {
    const { requestGate } = await import("./lib/accountInputs.ts");
    const gate = requestGate(), separate = requestGate();
    assert.equal(gate.enter(), true);
    assert.equal(gate.enter(), false);
    assert.equal(separate.enter(), true);
    gate.leave();
    assert.equal(gate.enter(), true);
    assert.match(sources("components/account/useRequest.ts"), /if \(!gate.enter\(\)\) return;/);
    assert.match(sources("components/account/useRequest.ts"), /finally \{\n +gate.leave\(\)/);
  });
  test("account dialog focuses/restores, same-phone secret has explicit copy and selectable fallback, responsive QR", () => {
    const modal = sources("components/account/AccountWindow.tsx"), profile = sources("components/account/Profile.tsx");
    assert.match(modal, /useDialogFocus\(box, true\)/);
    assert.match(modal, /ref=\{box\} tabIndex=\{-1\}/);
    assert.match(profile, /readOnly value=\{value\}/);
    assert.match(profile, /navigator.clipboard.writeText\(value\)/);
    assert.match(profile, /field\?\.focus\(\); field\?\.select\(\)/);
    assert.match(profile, /account.twoFactor.copyManual/);
    assert.match(sources("styles/account.css"), /\.cloud-qr \{ box-sizing: border-box; width: min\(192px, 100%\)/);
    assert.match(sources("styles/mobile.css"), /\.modal.confirm.cloud-modal \.bd \{ flex: 1 1 auto; min-height: 0; max-height: none/);
    assert.match(sources("styles/mobile.css"), /\.cloud-kv \{ grid-template-columns: minmax\(0, 1fr\)/);
  });
});

describe("Android transfer cancellation lifecycle", () => {
  const cancelled = { installed: [], errors: [], cancelled: true };
  const installed = { installed: ["YEEF"], errors: [], cancelled: false };
  const flush = async () => { await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); };
  test("cancel before listener registration finishes returns locally and never opens the old picker", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    const listeners = [], received = [], nativeCancels = [], progress = [], retired = [];
    const transfer = mobileTransfer({
      subscribe: cb => new Promise(resolve => listeners.push({ cb, resolve })),
      receive: async scan => { received.push(scan); return installed; },
      cancel: async () => { nativeCancels.push(true); return true; },
    });
    const a = transfer.begin(true, p => progress.push(p));
    assert.equal(await transfer.cancel(), true);
    assert.deepEqual(await a, cancelled);
    assert.deepEqual(received, []);
    assert.deepEqual(nativeCancels, []);
    const b = transfer.begin(false, p => progress.push(p));
    listeners[0].cb({ phase: "download", gameCode: "BEEF", percent: 99 });
    listeners[0].resolve(() => retired.push("old"));
    listeners[1].resolve(() => retired.push("new"));
    assert.deepEqual(await b, installed);
    assert.deepEqual(received, [false]);
    assert.deepEqual(progress, []);
    assert.deepEqual(retired, ["old", "new"]);
  });
  test("late subscription rejection after local cancel never starts native work", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    let rejectRegistration, receives = 0;
    const transfer = mobileTransfer({
      subscribe: () => new Promise((_, reject) => { rejectRegistration = reject; }),
      receive: async () => { receives++; return installed; },
      cancel: async () => { throw Error("should not reach native"); },
    });
    const a = transfer.begin(true, () => {});
    assert.equal(await transfer.cancel(), true);
    assert.deepEqual(await a, cancelled);
    rejectRegistration(Error("event transport closed"));
    await flush();
    assert.equal(receives, 0);
  });

  test("cancel at listener completion boundary cleans the installed listener exactly once", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    let register, off = 0, receives = 0;
    const transfer = mobileTransfer({
      subscribe: () => new Promise(resolve => { register = resolve; }),
      receive: async () => { receives++; return installed; },
      cancel: async () => { throw Error("should not reach native"); },
    });
    const a = transfer.begin(true, () => {});
    register(() => { off++; });
    await Promise.resolve(); // registration handler has the listener, receive has not started yet
    assert.equal(await transfer.cancel(), true);
    assert.deepEqual(await a, cancelled);
    assert.equal(receives, 0);
    assert.equal(off, 1);
  });

  test("receive completion cannot release a still-running cancellation into the next transfer", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    let finishReceive, finishCancel, oldProgress;
    let cancels = 0, receives = 0;
    const progress = [];
    const transfer = mobileTransfer({
      subscribe: async cb => { oldProgress = cb; return () => {}; },
      receive: () => { receives++; return new Promise(resolve => { finishReceive = resolve; }); },
      cancel: () => { cancels++; return new Promise(resolve => { finishCancel = resolve; }); },
    });
    const a = transfer.begin(true, p => progress.push(p)); await flush();
    const c = transfer.cancel(); const duplicate = transfer.cancel(); await flush();
    assert.equal(c, duplicate); assert.equal(cancels, 1);
    finishReceive(installed); await flush();
    assert.equal(await transfer.begin(false, () => {}), null);
    oldProgress({ phase: "install", gameCode: "YEEF", percent: 100 });
    assert.deepEqual(progress, []);
    finishCancel(false);
    assert.equal(await c, false);
    assert.deepEqual(await a, installed);
    const b = transfer.begin(false, () => {}); await flush();
    assert.equal(receives, 2);
    finishReceive(installed);
    assert.deepEqual(await b, installed);
  });
  test("failed native cancel can be retried; progress after completion is ignored", async () => {
    const { mobileTransfer } = await import("./lib/mobileTransfer.ts");
    let finishReceive, callback, attempt = 0; const progress = [];
    const transfer = mobileTransfer({
      subscribe: async cb => { callback = cb; return () => {}; },
      receive: () => new Promise(resolve => { finishReceive = resolve; }),
      cancel: async () => { if (attempt++ === 0) throw Error("not available yet"); return true; },
    });
    const a = transfer.begin(true, p => progress.push(p)); await flush();
    await assert.rejects(transfer.cancel(), /not available yet/);
    assert.equal(await transfer.cancel(), true);
    finishReceive(cancelled); assert.deepEqual(await a, cancelled);
    callback({ phase: "install", gameCode: "YEEF", percent: 90 });
    assert.deepEqual(progress, []);
    assert.equal(await transfer.cancel(), false);
  });
});

describe("Android native-code mod capability", () => {
  test("unsupported native manifest cannot request trust or enable, data-only unaffected", async () => {
    const { nativeBlocked, needsTrustPrompt } = await import("./lib/nativeMods.ts");
    const unsupported = { id: "synthetic", enabled: false, native: { hash: "fixture", problem: "androidUnsupported" } };
    assert.equal(nativeBlocked(unsupported), true);
    assert.equal(needsTrustPrompt(unsupported, true), false);
    assert.equal(nativeBlocked({ id: "data", enabled: false }), false);
    const page = sources("pages/Mods.tsx"), controls = sources("app/useMods.tsx"), language = sources("pages/settings/Language.tsx");
    assert.match(page, /blocked && !x.enabled \? <span className="mod-toggle-blocked"/);
    assert.match(page, /mods.native.androidUnsupportedShort/);
    assert.match(controls, /on && nativeBlocked\(target\)/);
    assert.match(language, /chosen\?\.native\?\.problem === "androidUnsupported"/);
  });
});

describe("Verified Android library inventory", () => {
  const first = [{ id: "YEEF", current: true, ready: true }, { id: "BEEF", current: false, ready: true }];
  test("a failed inventory preserves the last verified list and selection but closes the safety gate", async () => {
    const { versionPicker } = await import("./lib/cartridges.ts");
    let next = first, shown = [], states = [];
    const picker = versionPicker({ load: async () => { if (next instanceof Error) throw next; return next; }, set: async () => {}, show: f => { shown = f(shown); }, onState: s => states.push(s.phase) });
    assert.equal(picker.verified(), false);
    assert.equal(await picker.reload(), true);
    assert.equal(picker.verified(), true);
    next = Error("inventory unavailable");
    await assert.rejects(picker.reload(), /unavailable/);
    assert.equal(picker.verified(), false);
    assert.equal(picker.shown(), "YEEF");
    assert.deepEqual(shown, first);
    assert.deepEqual(states, ["checking", "ready", "checking", "unknown"]);
    next = first.map(g => ({ ...g, ready: false }));
    assert.equal(await picker.reload(), true);
    assert.equal(picker.verified(), true);
    assert.ok(shown.every(g => !g.ready)); // genuinely no installed games
  });
  test("stale inventory success and failure cannot verify or invalidate a later snapshot", async () => {
    const { versionPicker } = await import("./lib/cartridges.ts");
    const requests = [], states = []; let shown = [];
    const picker = versionPicker({ load: () => new Promise((resolve, reject) => requests.push({ resolve, reject })), set: async () => {}, show: f => { shown = f(shown); }, onState: s => states.push(s.phase) });
    const a = picker.reload(), b = picker.reload();
    requests[1].resolve(first); assert.equal(await b, true);
    requests[0].reject(Error("old error")); assert.equal(await a, false);
    assert.equal(picker.verified(), true);
    const c = picker.reload(), d = picker.reload();
    requests[3].reject(Error("new error")); await assert.rejects(d, /new error/);
    requests[2].resolve([]); assert.equal(await c, false);
    assert.equal(picker.verified(), false);
    assert.deepEqual(shown, first);
    assert.equal(picker.shown(), "YEEF");
    assert.deepEqual(states, ["checking", "checking", "ready", "checking", "checking", "unknown"]);
  });
  test("read completing during a pending edition choice cannot reopen Play", async () => {
    const { versionPicker } = await import("./lib/cartridges.ts");
    let finishChoice, shown = [];
    const picker = versionPicker({ load: async () => first, set: () => new Promise(resolve => { finishChoice = resolve; }), show: f => { shown = f(shown); } });
    await picker.reload();
    const choice = picker.choose("BEEF");
    assert.equal(picker.verified(), false);
    assert.equal(await picker.reload(), false);
    assert.equal(picker.verified(), false);
    finishChoice(); assert.equal(await choice, true);
    assert.equal(picker.shown(), "BEEF");
    assert.equal(picker.verified(), false);
    await picker.reload(); assert.equal(picker.verified(), true);
  });
  test("unknown inventory blocks launch and selection, keeps disabled mobile cards and a retry path", () => {
    const app = sources("App.tsx"), library = sources("components/MobileLibrary.tsx"), title = sources("components/GameButton.tsx");
    assert.match(app, /inventoryUnverified = \(\) => android && !picker.verified\(\)/);
    assert.match(app, /if \(prepping \|\| inventoryUnverified\(\)\)/);
    assert.match(app, /readinessUnknown=\{ready === null \|\| inventoryUnknown\} onRetry=\{onRefresh\}/);
    assert.match(app, /const prepping = [^;]*inventoryUnknown[^;]*;/);
    assert.match(app, /const running = launchBusy\(playPhase\)/);
    assert.match(app, /\(!prepping \|\| inventoryUnknown\).*<MobileLibrary.*disabled=\{inventoryUnknown \|\| running\}/);
    assert.match(app, /home && !prepping && <Home /);
    assert.match(app, /home && !prepping && <HomeNew /);
    assert.match(library, /disabled=\{disabled \|\| link\?\.busy\}/);
    assert.match(title, /disabled=\{inventoryUnknown \|\| locked\}/);
    assert.match(sources("data/source.ts"), /let knownGames: Game\[\] = inTauri \? \[\] : mock.games/);
  });
  test("unknown update inventory is not portable and not eligible for self-update", async () => {
    const { canSelfUpdate, availableUpdate } = await import("./lib/updates.ts");
    const status = { launcher: { current: "1", latest: "2" }, kit: {}, inventoryUnknown: true, portable: false, error: "inventory" };
    assert.equal(canSelfUpdate(status), false);
    assert.equal(availableUpdate(status), null);
    assert.equal(canSelfUpdate({ ...status, inventoryUnknown: false }), true);
  });
});

describe("Tablet editor and randomizer cartridge capability", () => {
  const ds = { id: "YEEF", game: "ie1", platform: "nds", editor: true, tableEditor: true, ready: true };
  const ie3 = { id: "AXGP", game: "ie3", platform: "3ds", editor: false, tableEditor: true, ready: true };
  test("supported tables stay supported without a private source; GO is never the IE3 route", async () => {
    const { isIe3, randomizerFor, tableToolState } = await import("./lib/randomizer.ts");
    for (const game of [ds, ie3]) {
      assert.equal(randomizerFor(game), true);
      assert.equal(tableToolState({ ...game, cartridgeLinked: false }, true), "needsCartridge");
      assert.equal(tableToolState({ ...game, cartridgeLinked: true }, true), "ready");
      assert.equal(tableToolState({ ...game, cartridgeLinked: true }, true, true), "checking");
      assert.equal(tableToolState(game, false), "ready"); // desktop keeps its established source handling
    }
    for (const id of ["AE4P", "AEDP"]) {
      const go = { id, platform: "3ds", game: "iego", editor: true, tableEditor: true, ready: true, cartridgeLinked: true };
      assert.equal(isIe3(go), false);
      assert.equal(randomizerFor(go), false);
      assert.equal(tableToolState(go, true), "unsupported");
      assert.equal(isIe3({ id, platform: "3ds" }), false);
    }
    assert.equal(tableToolState({ ...ds, ready: false, cartridgeLinked: true }, true), "needsGame");
    assert.equal(isIe3({ id: "AXGP", platform: "3ds" }), true);
    assert.equal(tableToolState({ id: "YEEJ", platform: "nds", editor: false }, true), "unsupported");
  });
  test("no editor read/write or randomizer generation is offered before the exact source is linked", () => {
    const editor = sources("pages/Editor.tsx"), randomizer = sources("components/Randomizer.tsx"), notice = sources("components/TableToolsNotice.tsx"), app = sources("App.tsx");
    assert.match(editor, /if \(toolState !== "ready"\) return;/);
    assert.match(editor, /if \(toolState !== "ready" \|\| !book/);
    assert.match(editor, /<TableToolsNotice state=\{toolState\} link=\{cartridgeLink\}/);
    assert.match(randomizer, /if \(toolState !== "ready"\) return;\s*if \(!ok \|\| generating\.current\) return;\s*generating\.current = true;/);
    assert.match(randomizer, /disabled=\{!ok \|\| toolState !== "ready"\}/);
    assert.match(notice, /link \? <MobileCartridgeAction \{\.\.\.link\} \/>/);
    assert.match(app, /linkMobileCartridge\(game.id\)/);
    assert.match(sources("data/source.ts"), /export const wikiOffered: boolean = false/);
  });
});

describe("Game launch lifecycle", () => {
  async function launchHarness(native = true) {
    const { gameLaunchLifecycle } = await import("./lib/gameLaunch.ts");
    const phases = [], closed = [], reads = [];
    const lifecycle = gameLaunchLifecycle({
      native, publish: (phase) => phases.push(phase), closed: (...args) => closed.push(args),
      read: () => new Promise((resolve, reject) => reads.push({ resolve, reject })),
    });
    lifecycle.attach();
    const status = (phase) => { const read = lifecycle.reconcile(); reads.at(-1).resolve(phase); return read; };
    const finishRead = async (phase) => { reads.at(-1).resolve(phase); await Promise.resolve(); };
    return { lifecycle, phases, closed, reads, status, finishRead };
  }
  test("one synchronous slot prevents a second start; accepted is not active and only the lease opens play", async () => {
    const h = await launchHarness();
    assert.equal(h.lifecycle.begin("BEEF"), null); // initial WebView verification
    await h.status("idle");
    const token = h.lifecycle.begin("BEEF");
    assert.ok(token);
    assert.equal(h.lifecycle.begin("BEEF"), null);
    h.lifecycle.settle(token, true, "new.sav");
    await h.finishRead("accepted");
    assert.equal(h.phases.at(-1), "accepted");
    assert.equal(h.lifecycle.busy(), true);
    await h.status("active");
    assert.equal(h.phases.at(-1), "active");
    await h.status("closing");
    assert.equal(h.lifecycle.busy(), true);
    await h.status("idle");
    assert.deepEqual(h.closed, [["new.sav", "BEEF"]]);
    assert.equal(h.lifecycle.busy(), false);
  });
  test("a fast exit before the reply does not reopen the game or lose the fresh save", async () => {
    const h = await launchHarness();
    await h.status("idle");
    const token = h.lifecycle.begin("BEEF");
    await h.status("active");
    await h.status("idle");
    assert.equal(h.lifecycle.busy(), true);
    assert.deepEqual(h.closed, []);
    h.lifecycle.settle(token, true, "fresh.sav");
    await h.finishRead("idle");
    assert.equal(h.phases.at(-1), "idle");
    assert.deepEqual(h.closed, [["fresh.sav", "BEEF"]]);
    await h.status("idle"); // delayed duplicate event only rechecks
    assert.deepEqual(h.closed, [["fresh.sav", "BEEF"]]);
    assert.ok(h.lifecycle.begin("BEBF"));
    h.lifecycle.settle(token, true, "stale.sav");
    assert.equal(h.lifecycle.busy(), true);
  });
  test("mount/focus recovery and unknown status are conservative, not a local countdown", async () => {
    const h = await launchHarness();
    const first = h.lifecycle.reconcile();
    h.reads.at(-1).reject(new Error("lease unavailable"));
    await first;
    assert.equal(h.phases.at(-1), "unknown");
    assert.equal(h.lifecycle.begin("BEEF"), null);
    await h.status("active");
    assert.equal(h.lifecycle.busy(), true);
    const stale = h.lifecycle.reconcile();
    const late = h.reads.at(-1);
    await h.status("idle");
    late.resolve("active"); await stale;
    assert.equal(h.phases.at(-1), "idle");
    assert.deepEqual(h.closed, [[null, undefined]]);
    assert.equal(h.lifecycle.busy(), false);
    h.lifecycle.detach();
    h.lifecycle.attach();
    await h.status("active");
    assert.equal(h.lifecycle.busy(), true);
  });
  test("failure and an accepted-but-unconfirmed activity never claim gameplay", async () => {
    const h = await launchHarness();
    await h.status("idle");
    const failed = h.lifecycle.begin("BEEF");
    h.lifecycle.settle(failed, false, null);
    await h.finishRead("failed");
    assert.equal(h.phases.at(-1), "failed");
    assert.equal(h.lifecycle.busy(), false);
    assert.deepEqual(h.closed, []);
    const accepted = h.lifecycle.begin("BEEF");
    h.lifecycle.settle(accepted, true, null);
    await h.finishRead("unconfirmed");
    assert.equal(h.phases.at(-1), "unconfirmed");
    assert.equal(h.lifecycle.busy(), false);
    assert.ok(!h.phases.includes("active"));
    await h.status({ running: false }); // old/invalid bridge response is not proof of idle
    assert.equal(h.phases.at(-1), "unknown");
    assert.equal(h.lifecycle.busy(), true);
  });
  test("an actual online acceptance is rechecked even when the child already exited", async () => {
    const h = await launchHarness();
    await h.status("idle");
    const remote = h.lifecycle.remoteAccepted();
    h.reads.at(-1).resolve("idle");
    await remote;
    assert.equal(h.phases.at(-1), "idle");
    assert.deepEqual(h.closed, [[null, undefined]]);
    await h.status("idle");
    assert.equal(h.closed.length, 1);
  });
  test("native command binds edition before any backup or rename; reattachment uses the lease", () => {
    const app = sources("App.tsx"), hook = sources("app/useGameLaunch.ts");
    const rust = readFileSync(join(import.meta.dirname, "../src-tauri/src/commands/playing.rs"), "utf8");
    const mobile = readFileSync(join(import.meta.dirname, "../src-tauri/src/mobile.rs"), "utf8");
    const wrapper = sources("data/source.ts");
    assert.ok(app.includes("startGame(id, force, expectedCode)"));
    assert.ok(app.includes("gameLaunch.begin(expectedCode)"));
    assert.ok(wrapper.includes('invoke<string>("play", { save: save ?? null, force, expectedCode })'));
    assert.match(rust, /PLAY_SELECTION\.lock\(\)[\s\S]*?game::require_edition\(v, expected_code\.as_deref\(\)\)\?[\s\S]*?OPS\.reserve_game\(\)/);
    assert.match(rust, /reserve_play_expected\(expected_code\.as_deref\(\)\)\?[\s\S]*?backups::backup_dir/);
    assert.match(mobile, /fn reserve_play_expected[\s\S]*?VERSION_SELECTED.lock\(\)[\s\S]*?require_edition\(v, expected\)\?[\s\S]*?OPS.reserve_game\(\)/);
    assert.match(mobile, /Err\(_\) => watch.set\("unknown"\)/);
    assert.ok(hook.includes('["game-launch-status", "game-exited"]'));
    assert.ok(hook.includes('window.addEventListener(GAME_STARTED, remoteAccepted)'));
    assert.ok(hook.includes('lifecycle.remoteAccepted()'));
    assert.ok(app.includes('void onlineCloseApproved().catch(fail)'));
    assert.ok(hook.includes('window.addEventListener("focus", read)'));
    assert.ok(hook.includes('document.addEventListener("visibilitychange", visible)'));
    assert.ok(!app.includes("setRunning(inTauri)"));
  });
});
