// Measure actual production JS on the initial static dependency path. Run
// `npx vite build --manifest` first, then `node scripts/startup-bundle.mjs --check`.
// Dynamic route chunks are measured separately; bytes are not startup timings.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { pathToFileURL } from "node:url";

export const deferredRouteEntries = [
  "Achievements", "Editor", "Gallery", "Mods", "Multiplayer", "Saves", "Settings", "Wiki",
].map((page) => `src/pages/${page}.tsx`);

export function startupGraph(manifest) {
  const keys = new Set();
  function visit(key) {
    if (keys.has(key)) return;
    if (!manifest[key]) throw new Error(`Missing manifest import: ${key}`);
    keys.add(key);
    for (const dep of manifest[key].imports ?? []) visit(dep);
  }
  for (const [key, chunk] of Object.entries(manifest)) if (chunk.isEntry) visit(key);
  const initial = new Set([...keys].map((key) => manifest[key].file).filter((file) => file.endsWith(".js")));
  const deferred = new Set(Object.values(manifest).map((chunk) => chunk.file).filter((file) => file.endsWith(".js") && !initial.has(file)));
  return { keys, initial, deferred };
}

export function routeProblems(manifest, html, graph) {
  return deferredRouteEntries.flatMap((entry) => {
    const chunk = manifest[entry];
    if (!chunk?.isDynamicEntry) return [`${entry} is not a dynamic entry`];
    if (graph.initial.has(chunk.file)) return [`${entry} in initial JS closure`];
    if (html.includes(chunk.file)) return [`${entry} appears in initial HTML`];
    return [];
  });
}

function summarize(root, files) {
  return [...files].sort().map((file) => {
    const js = readFileSync(join(root, file));
    return { file, bytes: js.length, gzip: gzipSync(js, { level: 9 }).length };
  });
}
function total(rows) {
  return rows.reduce((acc, r) => ({ bytes: acc.bytes + r.bytes, gzip: acc.gzip + r.gzip }), { bytes: 0, gzip: 0 });
}
export function run(root = "dist", check = false) {
  const manifest = JSON.parse(readFileSync(join(root, ".vite/manifest.json"), "utf8"));
  const graph = startupGraph(manifest);
  const initial = summarize(root, graph.initial);
  const deferred = summarize(root, graph.deferred);
  console.log(JSON.stringify({ initial: { ...total(initial), chunks: initial }, deferred: { ...total(deferred), chunks: deferred } }, null, 2));
  if (check) {
    const problems = routeProblems(manifest, readFileSync(join(root, "index.html"), "utf8"), graph);
    if (problems.length) {
      for (const problem of problems) console.error(problem);
      process.exitCode = 1;
    } else console.log("All eight deferred routes are outside the initial JS and HTML.");
  }
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) run("dist", process.argv.includes("--check"));
