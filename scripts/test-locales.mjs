import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { registerHooks } from "node:module";
import i18next from "i18next";
import { localeMetadata } from "./locale-metadata.mjs";
import { authorsOf, nested, readLanguage, textsOf } from "../src/i18n/catalog.ts";

// Node 22 strips types; the application's extensionless TS import needs the
// same resolution used by Vite. i18next itself is real, not a test stub.
registerHooks({
  resolve(specifier, context, next) {
    if (specifier === "./catalog" && context.parentURL?.endsWith("/lazyCatalogs.ts")) return next("./catalog.ts", context);
    return next(specifier, context);
  },
});
const { createCatalogStore, initialLocale, localeSwitcher } = await import("../src/i18n/lazyCatalogs.ts");

const dir = join(import.meta.dirname, "../src/i18n/locales");
const codes = readdirSync(dir).filter((file) => file.endsWith(".json")).map((file) => file.slice(0, -5)).sort();
const read = (code) => JSON.parse(readFileSync(join(dir, code + ".json"), "utf8"));
const en = read("en");
const english = textsOf(en);
const baseline = (code) => nested(readLanguage(code, textsOf(read(code)), english).usable);
const fixture = () => {
  const calls = [];
  const loaders = Object.fromEntries(codes.filter((c) => c !== "en").map((code) => [code, async () => {
    calls.push(code);
    return { default: read(code) };
  }]));
  return { calls, ...createCatalogStore(en, loaders) };
};

test("build metadata and every lazy resource exactly match the original full-catalog rules", async () => {
  const store = fixture();
  assert.deepEqual(Object.keys(store.loaded), ["en"]);
  assert.deepEqual(store.calls, []);
  assert.deepEqual(localeMetadata(dir), codes.map((code) => ({
    code, done: readLanguage(code, textsOf(read(code)), english).done, authors: authorsOf(read(code)),
  })));
  assert.deepEqual(await store.load("en"), baseline("en"));
  for (const code of codes.filter((c) => c !== "en")) {
    const first = store.load(code);
    assert.equal(first, store.load(code), "concurrent readers share one import");
    assert.deepEqual(await first, baseline(code), code);
    assert.deepEqual(await store.load(code), baseline(code), code + " retained");
  }
  assert.deepEqual(store.calls, codes.filter((c) => c !== "en"));
  assert.equal(store.accepts("unknown"), false);
  await assert.rejects(store.load("unknown"), /Unsupported locale/);
});

test("first render waits only for the chosen catalog; failed startup falls back and can retry", async () => {
  const store = fixture();
  assert.equal(await initialLocale("fr", store.load), "fr");
  assert.deepEqual(store.calls, ["fr"]);
  assert.deepEqual(Object.keys(store.loaded), ["en", "fr"]);
  let attempts = 0;
  const failing = createCatalogStore(en, { ja: async () => {
    if (++attempts === 1) throw new Error("unavailable");
    return { default: read("ja") };
  } });
  assert.equal(await initialLocale("ja", failing.load), "en");
  assert.deepEqual(Object.keys(failing.loaded), ["en"]);
  assert.equal(await initialLocale("ja", failing.load), "ja");
  assert.equal(attempts, 2);
});

test("real i18next displays the same full, community and English fallback texts after switches", async () => {
  const store = fixture();
  const start = await initialLocale("fr", store.load);
  const instance = i18next.createInstance();
  await instance.init({
    resources: Object.fromEntries(Object.entries(store.loaded).map(([code, value]) => [code, { translation: value }])),
    lng: start, fallbackLng: "en", returnNull: false, interpolation: { escapeValue: false },
  });
  const eager = i18next.createInstance();
  await eager.init({
    resources: Object.fromEntries(codes.map((code) => [code, { translation: baseline(code) }])),
    lng: start, fallbackLng: "en", returnNull: false, interpolation: { escapeValue: false },
  });
  const choose = localeSwitcher(store.load, async (code, resource) => {
    instance.addResourceBundle(code, "translation", resource);
    await instance.changeLanguage(code);
  });
  for (const code of codes) {
    assert.equal(await choose(code), true);
    await eager.changeLanguage(code);
    assert.equal(instance.language, code);
    // Compare every actual catalog key, not synthetic sample translations.
    for (const key of Object.keys(english)) assert.equal(instance.t(key), eager.t(key), code + ":" + key);
    for (const count of [0, 1, 2, 5, 21]) assert.equal(instance.t("saves.count", { count }), eager.t("saves.count", { count }));
  }
});

test("a slower earlier choice cannot override the latest choice, and a failed request keeps the active language", async () => {
  const deferred = new Map(), committed = [];
  const select = localeSwitcher((code) => new Promise((resolve, reject) => deferred.set(code, { resolve, reject })), async (code) => {
    committed.push(code);
  });
  const earlier = select("fr"), later = select("ja");
  deferred.get("ja").resolve({});
  assert.equal(await later, true);
  deferred.get("fr").resolve({});
  assert.equal(await earlier, false);
  const fails = select("de");
  deferred.get("de").reject(new Error("network"));
  assert.equal(await fails, false);
  assert.deepEqual(committed, ["ja"]);
});

test("asynchronous activations remain ordered, and rejection never poisons the queue", async () => {
  const events = [];
  let unblock, started;
  const activationStarted = new Promise((resolve) => { started = resolve; });
  const select = localeSwitcher(async () => ({}), async (code) => {
    events.push("start " + code);
    if (code === "fr") {
      started();
      await new Promise((resolve) => { unblock = resolve; });
    }
    if (code === "de") throw new Error("activation");
    events.push("done " + code);
  });
  const first = select("fr");
  await activationStarted;
  const middle = select("es");
  const last = select("ja");
  unblock();
  assert.equal(await first, true);
  assert.equal(await middle, false);
  assert.equal(await last, true);
  assert.equal(await select("de"), false);
  assert.equal(await select("it"), true);
  assert.deepEqual(events, ["start fr", "done fr", "start ja", "done ja", "start de", "start it", "done it"]);
});

test("the actual launcher entry point renders only after locale bootstrap", () => {
  const source = readFileSync(join(dir, "../../main.tsx"), "utf8");
  assert.ok(source.indexOf("localeReady.then") < source.indexOf("createRoot(document"));
  assert.ok(!source.includes('import "./i18n"'));
});
