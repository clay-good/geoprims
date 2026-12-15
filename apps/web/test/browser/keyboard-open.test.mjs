// Sticky answer above the keyboard (ux/mobile-and-field, "Keyboard open"), on
// the real density-altitude page in iOS emulation (WebKit, iPhone 13) and
// Android emulation (Chromium, Pixel 7).
//
// What is emulated: no Playwright engine opens a software keyboard, so the
// keyboard here is the one thing a real one does to a page that this feature
// reads. While a text field has focus, the visual viewport is shorter than the
// window by the keyboard's height and fires `resize`, as Safari on iOS and
// Chrome on Android (whose default since Chrome 108 resizes only the visual
// viewport) both do. Everything else is the shipped page: its layout, its
// worker, its debounced recompute, and real key presses into the OAT field.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { chromium, devices, webkit } from 'playwright';
import { serveBuiltSite } from './site.mjs';

const ROUTE = '/aviation/altimetry/density-altitude/';
// Keyboard heights in CSS px: the iPhone's English keyboard with its
// suggestion bar, and Gboard on a Pixel, each with some margin.
const PHONES = [
  { name: 'iOS', engine: webkit, device: devices['iPhone 13'], keyboard: 336 },
  { name: 'Android', engine: chromium, device: devices['Pixel 7'], keyboard: 320 },
];

/** Installed before any page script: the visual viewport loses `px` while a text field has focus. */
function emulateKeyboard(px) {
  const viewport = window.visualViewport;
  const height = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(viewport), 'height').get;
  let open = 0;
  Object.defineProperty(viewport, 'height', { configurable: true, get: () => height.call(viewport) - open });
  const typing = (el) => el?.matches?.('input:not([type=checkbox]):not([type=radio]):not([type=range]):not([type=file]), textarea');
  const set = (to) => {
    if (to === open) return;
    open = to;
    viewport.dispatchEvent(new Event('resize'));
  };
  document.addEventListener('focusin', (e) => set(typing(e.target) ? px : 0));
  document.addEventListener('focusout', () => setTimeout(() => set(typing(document.activeElement) ? px : 0)));
}

for (const phone of PHONES) {
  test(`${phone.name}: editing OAT with the keyboard open keeps the updated answer above it`, { timeout: 120_000 }, async (t) => {
    const origin = await serveBuiltSite(t);
    const browser = await phone.engine.launch({ headless: true });
    t.after(() => browser.close());
    const context = await browser.newContext({ ...phone.device, serviceWorkers: 'block' });
    await context.addInitScript(emulateKeyboard, phone.keyboard);
    const page = await context.newPage();
    await page.goto(origin + ROUTE);
    await page.waitForSelector('.answer .value');
    const before = (await page.textContent('.answer .value')).trim();

    // The OAT field, scrolled to the top of the screen so the answer card has
    // gone off it, as it does once a reader works down a phone-sized form.
    const oat = page.locator('form.inputs label', { hasText: 'Outside air temperature' }).locator('input');
    await oat.evaluate((e) => e.scrollIntoView({ block: 'start' }));
    await oat.tap();
    assert.equal(await page.evaluate(() => innerHeight - visualViewport.height), phone.keyboard, 'the keyboard is open');
    await page.waitForTimeout(150);
    const card = await page.locator('.answer .value').boundingBox();
    assert.ok(!card || card.y + card.height < 0, 'the answer card itself has scrolled away');

    // Type a new temperature with key presses, as the keyboard would.
    await page.keyboard.press('ControlOrMeta+A');
    await page.keyboard.type('35');
    const bar = page.locator('.answer-bar');
    await bar.waitFor({ state: 'visible' });
    await page.waitForFunction((was) => {
      const v = document.querySelector('.answer-bar-value')?.textContent.trim();
      return v && v !== was && v === document.querySelector('.answer .value')?.textContent.trim();
    }, before, { timeout: 10_000 });

    const seen = await page.evaluate(() => {
      const b = document.querySelector('.answer-bar').getBoundingClientRect();
      return { top: b.top, bottom: b.bottom, keyboardTop: visualViewport.height + visualViewport.offsetTop, focused: document.activeElement?.id };
    });
    assert.ok(seen.top >= 0, `the bar is on screen (top ${seen.top})`);
    assert.ok(seen.bottom <= seen.keyboardTop, `the bar ends at ${seen.bottom}, above the keyboard at ${seen.keyboardTop}`);
    assert.ok(seen.bottom >= seen.keyboardTop - 40, `the bar sits just above the keyboard, not lost mid-page (${seen.bottom} vs ${seen.keyboardTop})`);
    assert.match(seen.focused ?? '', /^field-/, 'the field still has focus, so the keyboard stays up');
    const after = (await bar.locator('.answer-bar-value').textContent()).trim();
    assert.notEqual(after, before, 'the bar shows the updated answer');

    // Closing the keyboard drops the bar back to the bottom of the screen.
    await page.evaluate(() => document.activeElement.blur());
    await page.waitForTimeout(150);
    const closed = await bar.boundingBox();
    const height = await page.evaluate(() => innerHeight);
    assert.ok(closed && closed.y + closed.height > height - 40, `with the keyboard closed the bar is at the bottom (${closed?.y})`);
  });
}
