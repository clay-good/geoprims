// The verification report and changelog pages (trust/proof-display,
// platform/verification "Verification report published").
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const web = new URL('..', import.meta.url).pathname;
const dist = join(web, 'dist');
const root = join(web, '../..');
const catalog = JSON.parse(readFileSync(join(root, 'dist/catalog/v1.json'), 'utf8'));
const changelog = JSON.parse(readFileSync(join(root, 'data/changelog.json'), 'utf8'));
const page = (p) => readFileSync(join(dist, p, 'index.html'), 'utf8');
const v = catalog.coreVersion;

test('the release verification report lists every tool with counts, sources, error, and tolerance', () => {
  const report = JSON.parse(readFileSync(join(dist, 'verification', `${v}.json`), 'utf8'));
  assert.equal(report.version, v);
  assert.equal(report.counts.failures, 0);
  assert.equal(report.tools.length, catalog.tools.length);
  const html = page(`verification/${v}`);
  for (const t of catalog.tools) {
    const row = report.tools.find((r) => r.id === t.id);
    assert.equal(row.vectors, t.vectorCount, t.id);
    if (row.vectors) assert.ok(row.sources.length > 0, `${t.id} sources`);
    if (row.checks.numeric) assert.ok(row.worst.used <= 1, `${t.id} is outside its tolerance`);
    assert.ok(html.includes(`<tr id="${t.id}">`), `${t.id} row`);
  }
  assert.match(page('verification'), new RegExp(`href="/verification/${v.replaceAll('.', '\\.')}/"`));
});

test('the changelog shows every entry, labels result changes, and tool pages link their entries', () => {
  const html = page('changelog');
  // The page escapes ampersands, angle brackets, and both kinds of quote, so compare escaped text.
  const esc = (s) =>
    s
      .replaceAll('&', '&amp;')
      .replaceAll('<', '&lt;')
      .replaceAll('>', '&gt;')
      .replaceAll('"', '&quot;')
      .replaceAll("'", '&#39;');
  for (const e of changelog.entries) assert.ok(html.includes(esc(e.summary.slice(0, 60))), e.summary.slice(0, 40));
  const results = changelog.entries.filter((e) => e.kind === 'result-change').length;
  assert.equal((html.match(/<span class="badge"[^>]*>Result change<\/span>/g) ?? []).length, results);
  const sun = page('time/sun/position');
  assert.match(sun, /NREL Solar Position Algorithm/);
  assert.ok(sun.includes(`/verification/${v}/#time.sun.position`));
  const da = page('aviation/altimetry/density-altitude');
  assert.ok(da.includes('href="/changelog/"') && da.includes(`href="/verification/${v}/#aviation.altimetry.density-altitude"`));
});

test('the "Use with agents" page shows every client snippet and the toolsets', async () => {
  const { CLIENTS, snippet } = await import('../../../mcp/clients.mjs');
  const { TOOLSETS } = await import('../../../mcp/toolsets.mjs');
  const html = page('agents');
  const esc = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
  for (const c of CLIENTS) {
    const text = snippet(c);
    assert.ok(html.includes(text) || html.includes(esc(text)), c.name);
    assert.ok(!html.includes('npx'), 'no npx path: the server ships in the repository only');
  }
  assert.match(html, /&quot;servers&quot;|"servers"/);
  for (const name of Object.keys(TOOLSETS)) assert.ok(html.includes(`<code>${name}</code>`), name);
  assert.ok(page('').includes('href="/agents/"'));
});

test('the privacy page says what is kept, what is sent, and what never is', () => {
  const html = page('/privacy/');
  for (const promise of ['No accounts', 'No advertising', 'No analytics', 'No cookies', 'No third-party requests']) {
    assert.ok(html.includes(promise), `the privacy page does not promise: ${promise}`);
  }
  // The one exception, named, and the one thing that is ever sent.
  assert.match(html, /Turnstile/, 'names the bot check');
  assert.match(html, /only while the report dialog is open/);
  assert.match(html, /does not store your IP address/);
  assert.match(html, /gp-/, 'names the local-storage keys');
  assert.match(html, /GeoTIFF files you choose are read locally/);
  assert.match(html, /not put in local storage,\s*caches, links, or problem reports/);
  // The note cap comes from the shared limits file, not a number typed twice.
  const limits = JSON.parse(readFileSync(join(root, 'data/report-limits.json'), 'utf8'));
  assert.ok(html.includes(`up to ${limits.noteChars} characters`), 'the note cap is the shared one');
});

test('the licenses page lists every registered dataset with its attribution', () => {
  // Astro escapes the apostrophes in dataset titles; compare the text a reader sees.
  const html = page('/licenses/').replaceAll('&#39;', "'").replaceAll('&amp;', '&').replaceAll('&quot;', '"');
  const registry = JSON.parse(readFileSync(join(root, 'assets/registry.json'), 'utf8'));
  for (const a of registry.assets) {
    assert.ok(html.includes(a.title), `${a.id} is not listed`);
    assert.ok(html.includes(a.license), `${a.id} has no license`);
    assert.ok(html.includes(a.attribution), `${a.id} has no attribution`);
    if (a.licenseUrl) assert.match(html, new RegExp(`<a href="${a.licenseUrl.replace(/[.?]/g, '\\$&')}"[^>]*>${a.license.replace(/[()/]/g, '\\$&')}</a>`), `${a.id} does not link its license text`);
  }
  assert.match(html, /Open Font License/, 'the fonts are attributed');
  assert.match(html, /Made with Natural Earth/, 'the base map carries its required attribution');
  for (const left of ['what3words', 'Enhanced Magnetic Model', 'Natural Earth', 'TKY2JGD', 'Survey Act']) assert.ok(html.includes(left), left);
});

test('the licenses page is generated from the complete CycloneDX SBOM', () => {
  const html = page('/licenses/').replaceAll('&amp;', '&');
  const sbom = JSON.parse(readFileSync(join(root, 'data/sbom.cdx.json'), 'utf8'));
  assert.match(html, new RegExp(`>${sbom.components.length} locked third-party packages are listed\\.`));
  for (const dependency of sbom.components) {
    const ecosystem = dependency.properties.find((property) => property.name === 'geoprims:ecosystem').value;
    const row = `<tr><td>${dependency.name}</td><td>${ecosystem}</td><td>${dependency.version}</td><td>${dependency.licenses[0].expression}</td></tr>`;
    assert.ok(html.includes(row), `${dependency['bom-ref']} is not listed with its version and license`);
  }
});

test('every page links privacy and licenses in its footer', () => {
  for (const route of ['/', '/tools/', '/aviation/', '/aviation/altimetry/density-altitude/', '/security/']) {
    const html = page(route);
    assert.match(html, /<a href="\/privacy\/">Privacy<\/a>/, `${route} does not link privacy`);
    assert.match(html, /<a href="\/licenses\/">Licenses<\/a>/, `${route} does not link licenses`);
  }
});

test('the accuracy policy explains the limits and every built page links all three policies', () => {
  const policy = page('/accuracy/');
  for (const phrase of ['Experimental', 'Stable', 'tolerance', 'observed error', 'assumptions', 'not a guarantee', 'known issues']) {
    assert.ok(policy.toLowerCase().includes(phrase.toLowerCase()), `accuracy policy omits ${phrase}`);
  }
  for (const file of readdirSync(dist, { recursive: true }).filter((name) => name.endsWith('.html'))) {
    const html = readFileSync(join(dist, file), 'utf8');
    for (const route of ['/disclaimer/', '/privacy/', '/accuracy/', '/security/']) {
      assert.ok(html.includes(`href="${route}"`), `${file} has no footer link to ${route}`);
    }
  }
});

test('the verification report publishes the digest of every module it ran', () => {
  const html = page(`/verification/${v}`);
  const { modules } = JSON.parse(readFileSync(join(root, 'dist/wasm/modules.json'), 'utf8'));
  for (const m of modules) {
    assert.ok(html.includes(m.sha256), `${m.module}.wasm's digest is not published`);
    assert.ok(html.includes(`${m.module}.wasm`), `${m.module}.wasm is not listed`);
  }
  assert.match(html, /npm run verify:reproducible/, 'it says how to check the digests');
});
