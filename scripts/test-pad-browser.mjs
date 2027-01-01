// Optional test of the launcher with a controller alone, in Chromium with Playwright (like test-mobile-browser.mjs):
// a controller is imitated, every page is gone through with its D-pad, in the size of a Steam Deck.
//   node scripts/test-pad-browser.mjs
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { createServer } from "vite";

let chromium;
try { ({ chromium } = createRequire(import.meta.url)("playwright")); }
catch { throw Error("Install Playwright in your test environment to run the optional browser test."); }

const buttons = { a: 0, b: 1, x: 2, y: 3, lb: 4, rb: 5, up: 12, down: 13, left: 14, right: 15 };

/** In the page: a controller, and a walk through everything it reaches. */
function imitate(id) {
  localStorage.setItem("language", "en");
  const pad = { id, index: 0, connected: true, mapping: "standard", axes: [0, 0, 0, 0], timestamp: 0, buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })) };
  let front = true;
  navigator.getGamepads = () => [pad, null, null, null];
  document.hasFocus = () => front;
  const frames = async (n) => { for (; n; n--) await new Promise((r) => requestAnimationFrame(r)); };
  const hold = (i, on) => { pad.buttons[i] = { pressed: on, value: +on }; return frames(2); };
  const press = async (i) => { await hold(i, true); await hold(i, false); };
  const name = (e) => !e || e === document.body ? "" : `${e.tagName.toLowerCase()} ${(e.getAttribute("aria-label") || e.innerText || e.title || e.value || "").trim().replace(/\s+/g, " ").slice(0, 50)}`;
  const layers = ".modal, [role=dialog], [role=alertdialog], .menu, .game-info";
  const controls = "button:not([disabled]), [role=switch][tabindex='0'], [role=slider][tabindex='0'], input:not([type=hidden]):not([disabled]), textarea:not([disabled]), select:not([disabled]), summary, a[href]";
  const list = () => [...([...document.querySelectorAll(layers)].pop() ?? document).querySelectorAll(controls)].filter((e) => {
    const r = e.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility === "visible" && !e.closest("[inert]") && (e.matches("summary") || !e.closest("details:not([open])"));
  });
  const ringed = (e) => [getComputedStyle(e), getComputedStyle(e, "::after"), ...(e.closest(".pick") ? [getComputedStyle(e.closest(".pick"), "::after")] : []), ...(e.nextElementSibling ? [getComputedStyle(e.nextElementSibling)] : [])]
    .some((s) => (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) > 0) || /255, 211, 77/.test(s.boxShadow + s.borderTopColor));
  const shown = (e) => { const r = e.getBoundingClientRect(); return r.bottom > 4 && r.top < innerHeight - 4 && r.right > 4 && r.left < innerWidth - 4; };
  window.pad = {
    hold, press, frames, list: () => list().map(name), at: () => name(document.activeElement), front: (on) => { front = on; return frames(2); },
    focus: (text) => list().find((e) => name(e).includes(text))?.focus(),
    walk: async (most = 200) => {
      const seen = new Set(), next = [], lost = [];
      const add = (e) => {
        if (!e || e === document.body || seen.has(e)) return;
        seen.add(e); next.push(e);
        if (!shown(e)) lost.push(`${name(e)}: out of sight`);
        else if (!ringed(e)) lost.push(`${name(e)}: no ring`);
      };
      for (const d of [13, 15, 12]) { await press(d); add(document.activeElement); }
      while (next.length && seen.size < most) {
        const e = next.shift();
        for (const d of [12, 13, 14, 15]) {
          if (!e.isConnected) break;
          e.focus(); e.scrollIntoView({ block: "nearest" });
          await press(d); add(document.activeElement);
        }
      }
      // The second slider of a pair has its number beside it.
      return { missing: list().filter((e) => !seen.has(e) && !(e.type === "range" && seen.has(e.previousElementSibling))).map(name), lost };
    },
  };
}

const server = await createServer({ logLevel: "error", server: { host: "127.0.0.1", port: 0, strictPort: true } });
await server.listen();
const browser = await chromium.launch();
const open = async (query, { tabs = 0, id = "Xbox 360 Controller (STANDARD GAMEPAD Vendor: 045e Product: 028e)" } = {}) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  page.on("pageerror", (e) => { throw e; });
  await page.addInitScript(imitate, id);
  await page.goto(`${server.resolvedUrls.local[0]}?${query}`);
  await page.locator(".app .main").waitFor();
  await page.waitForTimeout(1200);
  const press = (...names) => page.evaluate(async (l) => { for (const i of l) await window.pad.press(i); }, names.map((n) => buttons[n]));
  for (; tabs; tabs--) await press("rb");
  await page.waitForTimeout(600);
  return { page, press, at: () => page.evaluate(() => window.pad.at()), focus: (t) => page.evaluate((x) => window.pad.focus(x), t) };
};

try {
  const places = [["", 0], ["", 1], ["", 3], ["", 4], ["", 5], ["", 7], ["empty=1", 0], ["game=AXGP", 0], ["game=AXGP", 1], ["add", 0], ["failedstart=2", 0], ["logs", 0], ["bug=filled", 0], ["prep=error", 0]];
  for (const [query, tabs] of places) {
    const { page } = await open(query, { tabs });
    const { missing, lost } = await page.evaluate(() => window.pad.walk());
    const where = `?${query}, tab ${tabs}`;
    assert.deepEqual(missing, [], `${where}: never reached`);
    assert.deepEqual(lost.filter((l) => !l.startsWith("pre ")), [], `${where}: the focus is not seen`);
    console.log(`ok  ${where}`);
    await page.close();
  }

  // What was held when the window comes back was for the game; nothing acts while the game is in front.
  {
    const { page, press } = await open("", { tabs: 0 });
    const tab = () => page.evaluate(() => document.querySelector(".nav .sk.on")?.textContent);
    const home = await tab();
    await page.evaluate(() => window.pad.front(false));
    await press("rb", "rb");
    assert.equal(await tab(), home, "the launcher moved behind the game");
    await page.evaluate(async () => { await window.pad.hold(5, true); await window.pad.front(true); await window.pad.frames(40); });
    assert.equal(await tab(), home, "a button held since the game acted in the launcher");
    await page.evaluate(() => window.pad.hold(5, false));
    await press("rb");
    assert.notEqual(await tab(), home, "the controller is lost after the game");
    console.log("ok  from the launcher to the game and back");
    await page.close();
  }

  // The list of mods: the focus and the selection go together, then leave the list at its end.
  {
    const { page, press, at } = await open("", { tabs: 4 });
    const on = () => page.evaluate(() => { const row = document.querySelector(".row.selected"); return row === document.activeElement ? [...document.querySelectorAll(".row")].indexOf(row) : -1; });
    await page.evaluate(() => document.querySelector(".row").focus());
    const seen = [];
    for (let i = await on(); i >= 0 && seen.length < 20; i = await on()) { seen.push(i); await press("down"); await page.waitForTimeout(60); }
    assert.ok(seen.length > 1 && seen.every((n, i) => n === i), `the list of mods: ${seen}, then ${await at()}`);
    console.log("ok  the list of mods");
    await page.close();
  }

  // A name written, a cartridge chosen.
  {
    const { page, press, at, focus } = await open("files", { tabs: 1 });
    await press("right");
    await focus("More");
    await press("a");
    await focus("Rename");
    await press("a");
    await page.waitForTimeout(200);
    await press("a");
    await page.waitForTimeout(200);
    for (const key of ["H", "i"]) { await page.evaluate((k) => [...document.querySelectorAll(".pad-row button")].find((b) => b.textContent === k).focus(), key); await press("a"); }
    await press("y", "x");
    await page.evaluate(() => [...document.querySelectorAll(".pad-row button")][0].focus());
    await press("a", "b");
    assert.equal(await page.locator(".modal input").inputValue(), "Hi1");
    assert.equal(await page.locator(".pad-keyboard").count(), 0);
    await press("b");
    assert.equal(await page.locator(".modal").count(), 0);
    console.log("ok  a name written");
    await page.close();
    const files = await open("files&add");
    await files.focus("Choose the file");
    await files.press("a");
    await files.page.waitForTimeout(300);
    assert.match(await files.at(), /\.nds/);
    await files.press("b");
    assert.equal(await files.page.locator(".pad-files").count(), 0);
    console.log("ok  a file chosen");
    // The smallest window: its buttons stay in it.
    await files.page.setViewportSize({ width: 1000, height: 600 });
    await files.page.reload();
    await files.page.waitForTimeout(1200);
    await files.focus("Choose the file");
    await files.press("a");
    await files.page.waitForTimeout(300);
    assert.ok(await files.page.evaluate(() => document.querySelector(".pad-files").getBoundingClientRect().bottom <= innerHeight));
    await files.page.close();
  }
} finally {
  await browser.close();
  await server.close();
}
