// Head parity (discovery/search-pages, "Head parity"): when a reader moves
// around the site in the app, the document title is the pre-rendered page's.
//
// The site has no client-side router: every in-app move (the palette, a hub
// link, a "send to" hand-off) loads the destination's own pre-rendered
// document, and no script retitles a page afterwards. This drives those three
// moves in a real browser and, on arrival and again after the calculator has
// hydrated, run, and been edited, compares document.title with the <title>
// the build wrote into that route's HTML file.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { serveBuiltSite, web } from './site.mjs';

/** The <title> the build wrote for a route, with its entities decoded. */
function prerendered(pathname) {
  const html = readFileSync(join(web, 'dist', pathname, 'index.html'), 'utf8');
  const raw = /<title>([^<]*)<\/title>/.exec(html)?.[1];
  assert.ok(raw, `${pathname} has a <title>`);
  return raw
    .replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n)))
    .replace(/&#x([0-9a-f]+);/gi, (_, n) => String.fromCodePoint(parseInt(n, 16)))
    .replaceAll('&quot;', '"').replaceAll('&#39;', "'").replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&');
}

test('every in-app move lands on a document titled as the pre-rendered page', { timeout: 180_000 }, async (t) => {
  const origin = await serveBuiltSite(t);
  const browser = await chromium.launch({ headless: true });
  t.after(() => browser.close());
  const context = await browser.newContext({ serviceWorkers: 'block' });
  const page = await context.newPage();
  const checked = [];

  async function expectParity(how) {
    const pathname = new URL(page.url()).pathname;
    assert.equal(await page.title(), prerendered(pathname), `${how}: ${pathname} on arrival`);
    // Hydrate, compute, and edit: the permalink is rewritten as the reader
    // types, and the title must not move with it.
    const field = page.locator('form.inputs input[type="text"][id^="field-"]').first();
    if (await field.count()) {
      await page.waitForSelector('.answer .value');
      await field.fill('1');
      await page.waitForTimeout(600);
      assert.notEqual(new URL(page.url()).hash, '#example', `${how}: the edit reached the permalink`);
    }
    assert.equal(await page.title(), prerendered(pathname), `${how}: ${pathname} after hydrating and editing`);
    checked.push(`${how} → ${pathname}`);
  }

  // 1. The command palette, from the home page.
  await page.goto(`${origin}/`);
  await page.locator('body').click({ position: { x: 5, y: 5 } });
  await page.keyboard.press('/');
  const palette = page.locator('dialog.palette');
  await palette.waitFor();
  await palette.locator('input[type="search"]').fill('density altitude');
  await palette.locator('[role="option"]').first().waitFor();
  await Promise.all([page.waitForURL((u) => u.pathname !== '/'), page.keyboard.press('Enter')]);
  await expectParity('palette');

  // 2. A hub's task list, from a group page to one of its tools.
  await page.goto(`${origin}/aviation/airspeed/`);
  const toolLink = page.locator('main a[href^="/aviation/airspeed/"]:not([href="/aviation/airspeed/"])').first();
  await Promise.all([page.waitForURL((u) => u.pathname !== '/aviation/airspeed/'), toolLink.click()]);
  await expectParity('hub link');

  // 3. A "send to" hand-off from one tool's answer into another tool.
  await page.goto(`${origin}/navigation/geodesic/inverse/#example`);
  await page.waitForSelector('.answer .facts .send-open');
  await page.locator('.answer .facts .send-open').first().click();
  const target = page.locator('.send-to a').first();
  await target.waitFor();
  await Promise.all([page.waitForURL((u) => u.pathname !== '/navigation/geodesic/inverse/'), target.click()]);
  await expectParity('send to');

  assert.equal(checked.length, 3, checked.join('; '));
});

test('no page script retitles a document', () => {
  // The browser test above samples three moves; this holds the rest: nothing
  // in the shipped source assigns document.title, and no client router (which
  // would swap pages without loading their pre-rendered head) is wired in.
  const src = join(web, 'src');
  const offenders = [];
  for (const file of sources(src)) {
    const text = readFileSync(file, 'utf8');
    if (/document\.title\s*=(?!=)/.test(text)) offenders.push(`${file.slice(src.length)} assigns document.title`);
    if (/astro:transitions|<ClientRouter|<ViewTransitions/.test(text)) offenders.push(`${file.slice(src.length)} uses a client router`);
  }
  assert.deepEqual(offenders, []);
});

function sources(dir, out = []) {
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) sources(p, out);
    else if (/\.(js|mjs|svelte|astro|ts)$/.test(f)) out.push(p);
  }
  return out;
}
