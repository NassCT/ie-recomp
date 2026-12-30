// Small, deterministic helpers shared by bootstrap, language switching and tests.
import { nested, readLanguage, textsOf } from "./catalog";

type Catalog = Record<string, unknown>;
type Loader = () => Promise<{ default: Catalog }>;
type Loaded = ReturnType<typeof nested>;

/** English is always loaded for community fallback. Other catalogs load once
 * on demand, with the original plural and placeholder validation. Failed loads
 * are never cached, so a later selection can retry. */
export function createCatalogStore(englishFile: Catalog, loaders: Record<string, Loader>) {
  const english = textsOf(englishFile);
  const loaded: Record<string, Loaded> = { en: nested(readLanguage("en", english, english).usable) };
  const pending = new Map<string, Promise<Loaded>>();
  const accepts = (code: string) => code === "en" || Object.hasOwn(loaders, code);
  const load = (code: string): Promise<Loaded> => {
    if (Object.hasOwn(loaded, code)) return Promise.resolve(loaded[code]);
    const existing = pending.get(code);
    if (existing) return existing;
    if (!accepts(code)) return Promise.reject(new Error("Unsupported locale"));
    const request = Promise.resolve().then(loaders[code]).then(({ default: raw }) => {
      const result = nested(readLanguage(code, textsOf(raw), english).usable);
      loaded[code] = result;
      return result;
    }).finally(() => pending.delete(code));
    pending.set(code, request);
    return request;
  };
  return { accepts, load, loaded };
}

/** The first React render waits for this choice. If a valid packaged locale
 * cannot load, use English without inventing a translation or overwriting the
 * player's saved language preference. */
export async function initialLocale(preferred: string, load: (code: string) => Promise<Loaded>): Promise<string> {
  try {
    await load(preferred);
    return preferred;
  } catch {
    await load("en");
    return "en";
  }
}

/** Slow older imports must not switch language after a newer selection.
 * Activations themselves run serially so even an asynchronous i18n provider
 * cannot finish out of order. An unsuccessful new choice keeps the current
 * complete catalog rather than showing keys or partial English. */
export function localeSwitcher(load: (code: string) => Promise<Loaded>, activate: (code: string, catalog: Loaded) => Promise<void>) {
  let latest = 0;
  let activation: Promise<unknown> = Promise.resolve();
  return async (code: string): Promise<boolean> => {
    const turn = ++latest;
    try {
      const catalog = await load(code);
      if (turn !== latest) return false;
      const work = activation.then(async () => {
        if (turn !== latest) return false;
        await activate(code, catalog);
        return true;
      });
      // One rejected activation never blocks a subsequent choice.
      activation = work.catch(() => {});
      return await work;
    } catch { return false; }
  };
}
