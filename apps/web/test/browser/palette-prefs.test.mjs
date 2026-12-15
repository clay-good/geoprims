// Preference actions (web/command-palette, "Preference actions";
// add-palette-preferences): Field mode, number format, and coordinate format
// are set from the palette and survive a reload; the old motion override is ignored.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { serveBuiltSite } from './site.mjs';

test('the palette sets Field mode, number format, and coordinate format', { timeout: 120_000 }, async (t) => {
  const origin = await serveBuiltSite(t);
  const browser = await chromium.launch({ headless: true });
  t.after(() => browser.close());
  const context = await browser.newContext({ serviceWorkers: 'block', reducedMotion: 'no-preference' });
  const page = await context.newPage();
  const stored = (k) => page.evaluate((key) => JSON.parse(localStorage.getItem(key) ?? 'null'), k);
  const palette = page.locator('dialog.palette');
  const choose = async (query, title) => {
    await page.keyboard.press('Control+k');
    await palette.waitFor();
    await palette.locator('input[type="search"]').fill(query);
    const option = palette.locator('[role="option"]', { hasText: title });
    await option.first().waitFor();
    assert.equal(await option.count(), 1, `${query} offers "${title}"`);
    await option.click();
  };

  await page.goto(`${origin}/aviation/altimetry/density-altitude/`);
  await page.waitForSelector('.answer');
  assert.equal(await page.locator('.steps').first().isVisible(), false, 'no step buttons by default');

  await choose('>field', 'Turn Field mode on');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.field), 'on');
  assert.ok(await page.locator('.steps').first().isVisible(), 'Field mode shows step buttons');
  await page.reload();
  await page.waitForSelector('.answer');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.field), 'on', 'Field mode survives a reload');
  await choose('>field', 'Turn Field mode off');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.field), undefined);
  assert.equal(await stored('gp-field-mode'), false);

  await choose('>numbers comma', 'Numbers: 1.234,5');
  assert.equal(await stored('gp-number-format'), 'decimal-comma');
  await choose('>numbers point', 'Numbers: 1,234.5');
  assert.equal(await stored('gp-number-format'), 'decimal-point');

  await choose('>coordinates mgrs', 'Coordinates: MGRS');
  assert.equal(await stored('gp-coord-format'), 'mgrs');

  await page.evaluate(() => localStorage.setItem('gp-motion', '"reduce"'));
  await page.reload();
  await page.waitForSelector('.answer');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.motion), undefined, 'a stored motion override is ignored');
});
