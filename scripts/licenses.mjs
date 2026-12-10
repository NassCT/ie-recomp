// Writes src/data/licenses.json: the open-source components built into the launcher and their
// licences, shown in Settings › Credits. Run it after changing a dependency:
//   node scripts/licenses.mjs
// Rust: the crates the Windows launcher is built with (`cargo metadata`, normal dependencies of
// the launcher, followed through Cargo.lock; build and test tools are left out). Interface: the
// packages of package.json's "dependencies" and theirs, from node_modules (dev tools left out).
// The list is committed, so that building the launcher needs no network.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
  { cwd: join(root, "src-tauri"), maxBuffer: 64 << 20, encoding: "utf8" }));
const packages = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const self = meta.resolve.root;
const seen = new Set();
const walk = (id) => {
  for (const d of nodes.get(id)?.deps ?? []) {
    if (!d.dep_kinds.some((k) => k.kind === null) || seen.has(d.pkg)) continue;
    seen.add(d.pkg);
    walk(d.pkg);
  }
};
walk(self);
const rust = [...seen].map((id) => packages.get(id)).map((p) => [p.name, p.version, (p.license ?? "see its repository").replace(/\//g, " OR ")]);

const js = [];
const visit = (name, from) => {
  if (js.some(([n]) => n === name)) return;
  let dir = join(from, "node_modules", name);
  let pkg;
  try { pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")); }
  catch { dir = join(root, "node_modules", name); pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")); }
  js.push([pkg.name, pkg.version, typeof pkg.license === "string" ? pkg.license : pkg.license?.type ?? "see its repository"]);
  for (const d of Object.keys(pkg.dependencies ?? {})) visit(d, dir);
};
const app = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
for (const d of Object.keys(app.dependencies)) visit(d, root);

const sort = (l) => l.sort((a, b) => a[0].localeCompare(b[0]) || a[1].localeCompare(b[1]));
const direct = {
  rust: packages.get(self).dependencies.filter((d) => d.kind === null).map((d) => d.name),
  js: Object.keys(app.dependencies),
};
writeFileSync(join(root, "src/data/licenses.json"), JSON.stringify({ direct, rust: sort(rust), js: sort(js) }, null, 0).replace(/\],\[/g, "],\n[") + "\n");
console.log(`src/data/licenses.json: ${rust.length} crates, ${js.length} packages`);
