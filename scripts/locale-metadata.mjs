// Derive the small language menu/credits metadata from the actual catalogs at
// build time. The same rules still validate each catalog when it is loaded.
import { readFileSync, readdirSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { authorsOf, readLanguage, textsOf } from "../src/i18n/catalog.ts";

export function localeMetadata(dir) {
  const files = readdirSync(dir).filter((name) => /^[\w-]+\.json$/.test(name)).sort();
  const english = textsOf(JSON.parse(readFileSync(join(dir, "en.json"), "utf8")));
  return files.map((name) => {
    const code = name.slice(0, -5);
    const file = JSON.parse(readFileSync(join(dir, name), "utf8"));
    return { code, done: readLanguage(code, textsOf(file), english).done, authors: authorsOf(file) };
  });
}

// Vite owns the derived data so adding/changing a community catalog needs no
// separately maintained registry. Development changes invalidate the metadata.
export function localeMetadataPlugin() {
  const virtual = "virtual:locale-metadata";
  const resolved = "\0" + virtual;
  let dir;
  return {
    name: "launcher-locale-metadata",
    configResolved(config) { dir = resolve(config.root, "src/i18n/locales"); },
    resolveId(id) { return id === virtual ? resolved : null; },
    load(id) {
      if (id !== resolved) return null;
      const metadata = localeMetadata(dir);
      for (const { code } of metadata) this.addWatchFile(join(dir, code + ".json"));
      return "export default " + JSON.stringify(metadata) + ";";
    },
    configureServer(server) {
      // The import.meta.glob in the client handles catalog additions/removals;
      // update the metadata on those events too.
      const changed = (file) => {
        if (!resolve(file).startsWith(dir + sep) || !file.endsWith(".json")) return;
        const module = server.moduleGraph.getModuleById(resolved);
        if (module) server.moduleGraph.invalidateModule(module);
        server.ws.send({ type: "full-reload" });
      };
      server.watcher.on("add", changed);
      server.watcher.on("unlink", changed);
    },
    handleHotUpdate(ctx) {
      if (!resolve(ctx.file).startsWith(dir + sep) || !ctx.file.endsWith(".json")) return;
      const module = ctx.server.moduleGraph.getModuleById(resolved);
      if (module) {
        ctx.server.moduleGraph.invalidateModule(module);
        return [...ctx.modules, module];
      }
    },
  };
}
