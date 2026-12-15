// The sitemap lastmod ledger (add-seo-and-discoverability): a page's date moves
// when its words move, and not when the build merely renames a bundle.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contentHash, nextLedger, substantive } from '../scripts/lastmod.mjs';

const web = new URL('..', import.meta.url).pathname;
const dist = join(web, 'dist');
const page = (route) => readFileSync(join(dist, route, 'index.html'), 'utf8');

test('a rebuilt island bundle does not change a page hash', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  assert.match(html, /\/_astro\/ToolApp\.[A-Za-z0-9_-]{8}\.js/, 'the page really does carry a hashed island URL');
  const rebuilt = html.replace(/(\/_astro\/[\w.-]*?)\.[A-Za-z0-9_-]{8}\.(js|css)\b/g, '$1.aB3-dE7g.$2');
  assert.equal(contentHash(rebuilt), contentHash(html));
});

test('a rebuilt island id does not change a page hash', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  assert.match(html, /<astro-island uid="[A-Za-z0-9]+"/, 'the page really does carry an island id');
  const rebuilt = html.replace(/<astro-island uid="[A-Za-z0-9]+"/g, '<astro-island uid="anotherId"');
  assert.equal(contentHash(rebuilt), contentHash(html));
});

test('hydration markers do not change a page hash', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  const rebuilt = html.replace('<div class="value"', '<!--[-1--><!--]--><div class="value"');
  assert.notEqual(rebuilt, html);
  assert.equal(contentHash(rebuilt), contentHash(html));
});

test('a rebuilt core does not change a page hash', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  assert.match(html, /buildHash&quot;:\[0,&quot;[0-9a-f]{8,}/, 'the island really does carry the build hash');
  const rebuilt = html.replace(/(buildHash&quot;:\[0,&quot;)[0-9a-f]{8,}/g, '$1beefbeefbeefbeef');
  assert.equal(contentHash(rebuilt), contentHash(html));
});

test('changed words do change the hash', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  assert.notEqual(contentHash(html.replaceAll('Density altitude', 'Density height')), contentHash(html));
});

test('only the main region counts, so chrome and the footer are ignored', () => {
  const html = page('/aviation/altimetry/density-altitude/');
  assert.ok(!substantive(html).includes('<footer'));
  assert.equal(contentHash(html.replace('</main>', '</main><p>added after main</p>')), contentHash(html));
});

test('every page in the ledger is an indexable page of this build', () => {
  const ledger = JSON.parse(readFileSync(join(web, '../../data/seo/lastmod.json'), 'utf8'));
  for (const [path, entry] of Object.entries(ledger)) {
    assert.match(entry.lastmod, /^\d{4}-\d{2}-\d{2}$/, path);
    assert.equal(entry.hash, contentHash(page(path)), `${path} is stale: rebuild and commit data/seo/lastmod.json`);
  }
});

test('a deploy that changes only the site footer moves no tool page\'s lastmod', () => {
  // search-pages, "Unchanged page keeps lastmod": every tool page of this
  // build, with its footer rewritten, run through the ledger update the build
  // uses, on a later day.
  const ledger = JSON.parse(readFileSync(join(web, '../../data/seo/lastmod.json'), 'utf8'));
  const catalog = JSON.parse(readFileSync(join(web, '../../dist/catalog/v1.json'), 'utf8'));
  const routes = catalog.tools.map((t) => `/${t.id.split('.').join('/')}/`).filter((r) => r in ledger);
  assert.ok(routes.length >= catalog.tools.length * 0.9, `${routes.length} of ${catalog.tools.length} tool pages are in the ledger`);
  const footerOnly = routes.map((path) => {
    const html = page(path);
    const changed = html.replace(/(<footer class="site"[^>]*>)[\s\S]*?(<\/footer>)/, '$1<p>A new footer line, <a href="/new/">and a new link</a>.</p>$2');
    assert.notEqual(changed, html, `${path}: the footer was really rewritten`);
    return { path, html: changed };
  });
  const next = nextLedger(footerOnly, ledger, '2099-01-01');
  const moved = routes.filter((path) => next[path].lastmod !== ledger[path].lastmod);
  assert.deepEqual(moved, []);

  // And the rule is not vacuous: the same update dates a page whose answer changed.
  const [first] = footerOnly;
  const edited = nextLedger([{ path: first.path, html: first.html.replace('</main>', '<p>New words.</p></main>') }], ledger, '2099-01-01');
  assert.equal(edited[first.path].lastmod, '2099-01-01');
});
