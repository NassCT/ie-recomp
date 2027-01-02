// Optional rendered smoke test for the launcher, using Chromium and Playwright.
// This starts the real Vite entry point with its explicitly labelled demo data;
// it never invokes a native module, opens cartridges or writes a game save.
// Run with Playwright available to Node, and optionally:
//   IE_TEST_CHROMIUM=/path/to/chromium node scripts/test-mobile-browser.mjs
// Screenshots go to a temporary directory, never to the repository.
import assert from "node:assert/strict";
import { mkdtemp, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createRequire } from "node:module";
import { createServer } from "vite";

let chromium;
try { ({ chromium } = createRequire(import.meta.url)("playwright")); }
catch { throw Error("Install Playwright in your test environment to run the optional browser smoke test."); }
const output = process.env.IE_TEST_SCREENSHOTS || await mkdtemp(join(tmpdir(), "ie-mobile-preview-"));
await mkdir(output, { recursive: true });

const server = await createServer({ server: { host: "127.0.0.1", port: 0, strictPort: true } });
await server.listen();
const url = server.resolvedUrls.local[0];
let browser;
try {
  browser = await chromium.launch({
    ...(process.env.IE_TEST_CHROMIUM ? { executablePath: process.env.IE_TEST_CHROMIUM } : {}),
    headless: true,
  });
  for (const [width, height, mobile] of [[320, 720, true], [393, 873, true], [873, 393, true], [1280, 720, false]]) {
    const prefix = `${width}x${height}`;
    const context = await browser.newContext({ viewport: { width, height }, isMobile: mobile, hasTouch: mobile, locale: "fr-FR" });
    try {
      const page = await context.newPage();
      await page.addInitScript(() => localStorage.setItem("language", "fr"));
      const problems = [];
      page.on("pageerror", (e) => problems.push(e.message));
      await page.goto(url);
      await page.locator(".main > .hero").waitFor({ state: "visible" });
      await page.evaluate(() => document.fonts.ready);
      assert.equal(await page.locator(".mobile-dock").isVisible(), mobile);
      assert.equal(await page.locator(".tbar > .nav").isVisible(), !mobile);
      assert.equal(await page.locator(".mobile-transfer").count(), 0, "native import is not simulated in the browser");
      const bounds = await page.evaluate(() => ({
        viewport: innerWidth, height: innerHeight,
        doc: document.documentElement.scrollWidth,
        main: document.querySelector(".main").getBoundingClientRect().toJSON(),
        dock: document.querySelector(".mobile-dock").getBoundingClientRect().toJSON(),
        tabs: Array.from(document.querySelectorAll(".dock-tab")).map((e) => e.getBoundingClientRect().toJSON()),
      }));
      assert.ok(bounds.doc <= bounds.viewport + 1, `${prefix}: horizontal overflow`);
      if (mobile) assert.ok(bounds.main.width > 0 && bounds.main.height > 100, `${prefix}: main content too small`);
      if (mobile) {
        assert.equal(bounds.tabs.length, 5, "Home, My game, Mods, Wiki and Settings");
        for (const r of bounds.tabs) assert.ok(r.width >= 44 && r.height >= 44, `${prefix}: undersized touch tab`);
        assert.equal(await page.locator(".mobile-preview").isVisible(), true, "label sample data in every mobile preview");
        if (width > height) assert.ok(bounds.dock.left > bounds.main.right - 1, "landscape dock is a side rail");
        else assert.ok(bounds.dock.top >= bounds.main.bottom - 1, "portrait dock is below content");
      }
      await page.screenshot({ path: join(output, `${prefix}-home-demo.png`) });
      if (mobile) {
        await page.locator(".mobile-dock .dock-tab").nth(1).click();
        await page.locator(".subnav").waitFor({ state: "visible" });
        await page.screenshot({ path: join(output, `${prefix}-saves-demo.png`) });
        await page.locator(".subnav button").last().click();
        await page.locator(".gallery-filters, .page.gallery, .empty-card").first().waitFor({ state: "visible" });
        await page.locator(".mobile-dock .dock-tab").last().click();
        const section = page.locator(".mobile-section select");
        // SideMenu's label wraps the select in some themes.
        const picker = await section.count() ? section : page.locator("select.mobile-section");
        await picker.waitFor({ state: "visible" });
        const options = await picker.locator("option").evaluateAll((els) => els.map((e) => e.value));
        assert.ok(options.length > 3, "settings sections must remain available");
        await picker.selectOption(options[options.length - 1]);
        assert.equal(await picker.inputValue(), options[options.length - 1]);
        await page.screenshot({ path: join(output, `${prefix}-settings-demo.png`) });
        await page.locator(".tbar .support-button").click();
        await page.locator(".mobile-support").waitFor({ state: "visible" });
        await page.keyboard.press("Escape");
        await page.locator(".mobile-support").waitFor({ state: "hidden" });
      }
      assert.deepEqual(problems, [], `${prefix}: browser page errors`);
      console.log(`Rendered and checked ${prefix} (${mobile ? "touch" : "desktop"}; browser demo data).`);
    } finally { await context.close(); }
  }
  console.log(`Preview screenshots: ${output}`);
} finally {
  await browser?.close();
  await server.close();
}
