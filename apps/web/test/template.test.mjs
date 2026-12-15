// The page template (openspec web/page-template) on the built site
// (run `npm run build` in apps/web first).
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { matches } from '../src/lib/filter.js';

const web = new URL('..', import.meta.url).pathname;
const dist = join(web, 'dist');
const catalog = JSON.parse(readFileSync(join(web, '../../dist/catalog/v1.json'), 'utf8'));
const page = (route) => readFileSync(join(dist, route, 'index.html'), 'utf8');
const route = (id) => '/' + id.split('.').join('/') + '/';

function htmlFiles(dir, out = []) {
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) htmlFiles(p, out);
    else if (f.endsWith('.html')) out.push(p);
  }
  return out;
}

test('every page has one page header with exactly one h1', () => {
  for (const f of htmlFiles(dist)) {
    const html = readFileSync(f, 'utf8');
    assert.equal(html.match(/<h1[\s>]/g)?.length, 1, f.slice(dist.length));
    // The home hero is its own header; every other page uses PageHeader.
    if (f !== join(dist, 'index.html')) assert.match(html, /<header class="page-head"/, f.slice(dist.length));
  }
});

test('lists of more than eight tools have a filter; topic pages have jump chips', () => {
  // Jump chips appear on a topic page with 2 to 12 groups; past that the filter does the job.
  const domains = [...new Set(catalog.tools.map((t) => t.domain))];
  let withChips = 0;
  for (const d of domains) {
    const groups = new Set(catalog.tools.filter((t) => t.domain === d).map((t) => t.group)).size;
    const chips = /aria-label="Jump to a group"/.test(page(`/${d}/`));
    assert.equal(chips, groups > 1 && groups <= 12, `/${d}/ has ${groups} groups`);
    withChips += chips;
  }
  assert.ok(withChips >= 3, `${withChips} topic pages with jump chips`);
  const units = page('/units/');
  assert.match(units, /class="filter"/);
  assert.match(units, /class="filter-empty card" hidden/);
  assert.match(units, /data-palette=""/);
  const items = [...units.matchAll(/<li data-text="([^"]+)"/g)].map((m) => m[1]);
  assert.ok(items.length > 8);
  assert.ok(items.some((t) => matches(t, 'knots mph')), 'aliases and keywords are searchable');
});

test('the filter matches every word, in any order and case', () => {
  assert.ok(matches('crosswind and headwind components', 'Wind CROSS'));
  assert.ok(matches('anything', '  '));
  assert.ok(!matches('crosswind', 'crosswind tailwind'));
});

test('tools with an inverse link to it from the header, and related reasons read as words', () => {
  const t = catalog.tools.find((x) => x.id === 'aviation.airspeed.cas-to-tas');
  const html = page(route(t.id));
  assert.match(html, /class="other-way"><a href="\/aviation\/airspeed\/tas-to-cas\/">Go the other way: /);
  assert.doesNotMatch(html, /<p>(inverse|next|alternative|parent)<\/p>/);
});

test('unknown URLs get a not-found page with search and popular tools', () => {
  const html = readFileSync(join(dist, '404.html'), 'utf8');
  assert.match(html, /We couldn’t find that page/);
  // The search is a form, so a visitor without JavaScript can still search.
  assert.match(html, /<form class="hero-search" role="search" action="\/tools\/" method="get">/);
  assert.match(html, /<input id="notfound-q" type="search" name="q"/);
  assert.match(html, /<meta name="robots" content="noindex">/);
});

test('home offers example questions that fill the search', () => {
  // Each chip is a real question with its numbers in it, so a first visitor
  // sees the search open a calculator already filled in.
  const html = page('/');
  const asks = [...html.matchAll(/class="chip-button" data-ask="([^"]+)"/g)].map((m) => m[1]);
  assert.ok(asks.length >= 4, `only ${asks.length} example questions`);
  assert.ok(asks.filter((q) => /\d/.test(q)).length >= 4, 'the examples do not show questions with values');
});

test('the site header holds the mark and title, search, the night toggle, the sound control once audio is on, and nothing else', () => {
  // web/page-template "One page anatomy": the brand on the left; search and
  // the display toggle on the right, so search is one tap away from any tool.
  for (const f of htmlFiles(dist)) {
    const name = f.slice(dist.length);
    const header = /<header class="site">([\s\S]*?)<\/header>/.exec(readFileSync(f, 'utf8'))?.[1];
    assert.ok(header, `${name} has a site header`);
    assert.match(header, /<span class="name">geoprims<\/span>/, name);
    assert.match(header, /<span class="what">[^<]+<\/span>/, name);
    assert.match(header, /<button type="button" class="theme-toggle" data-theme-toggle>/, name);
    assert.match(header, /<button type="button" class="header-search" data-palette/, name);
    // One link (the brand, home) and two controls (search and the toggle),
    // plus the sound control, which stays hidden until a reader turns audio
    // on (web/audio-feedback, "Mute and volume").
    assert.equal(header.match(/<a\b/g)?.length, 1, `${name} header links`);
    assert.equal(header.match(/<button\b/g)?.length, 3, `${name} header buttons`);
    assert.match(header, /<button type="button" class="audio-toggle" data-audio-toggle hidden/, `${name}: the sound control is hidden by default`);
    assert.doesNotMatch(header, /<input|<select|<nav/, `${name} header controls`);
  }
});

test('the footer carries the site links', () => {
  for (const f of htmlFiles(dist)) {
    const name = f.slice(dist.length);
    const footer = /<footer class="site">([\s\S]*?)<\/footer>/.exec(readFileSync(f, 'utf8'))?.[1];
    assert.ok(footer, `${name} has a site footer`);
    const nav = /<nav aria-label="Site">([\s\S]*?)<\/nav>/.exec(footer)?.[1];
    assert.ok(nav, `${name} footer nav`);
    for (const href of ['/tools/', '/units/', '/learn/', '/agents/', 'https://github.com/clay-good/geoprims', '/privacy/', '/security/', '/accuracy/', '/disclaimer/', '/licenses/']) {
      assert.ok(nav.includes(`href="${href}"`), `${name} footer link ${href}`);
    }
  }
});

// Astro drops the space when a line of text ends and the next line opens a
// tag, which printed "device.Privacy" in every footer. Write {' '} at the end
// of such a line.
test('no word runs straight into a link or emphasis', () => {
  const glued = [];
  for (const f of htmlFiles(dist)) {
    // Inline <code> counts too: "clone<code>main</code>" shipped on /agents/.
    const html = readFileSync(f, 'utf8').replace(/<(script|style|svg|pre)\b[^>]*>[\s\S]*?<\/\1>/g, '');
    for (const m of html.matchAll(/([A-Za-z]{2}[.,;:]?|·)<(a|strong|em|abbr|kbd|code)\b[^>]*>([^<]{0,20})|<\/(a|strong|em|abbr|kbd|code)>([A-Za-z]{2}[^<]{0,10})/g)) {
      glued.push(`${f.slice(dist.length)}: ${m[0].replace(/<[^>]*>/g, '|')}`);
    }
  }
  assert.deepEqual(glued, []);
});


// A box that scrolls sideways has to take keyboard focus, or someone without
// a mouse cannot read the columns past its edge (WCAG 2.1.1; axe
// scrollable-region-focusable found the tool's row tables, the deed calls,
// and the agents and verification tables without it).
export function unreachableScrollers(html) {
  return [...html.matchAll(/<div\b[^>]*\bclass="table-scroll\b[^"]*"[^>]*>/g)]
    .map((m) => m[0])
    .filter((tag) => !/\btabindex="0"/.test(tag) || !/\brole="region"/.test(tag) || !/\baria-label(?:ledby)?="[^"]+"/.test(tag));
}

test('every box that scrolls sideways can be reached and named from the keyboard', () => {
  const problems = [];
  let seen = 0;
  for (const f of htmlFiles(dist)) {
    const html = readFileSync(f, 'utf8');
    seen += (html.match(/class="table-scroll\b/g) ?? []).length;
    for (const tag of unreachableScrollers(html)) problems.push(`${f.slice(dist.length)}: ${tag.slice(0, 80)}`);
  }
  assert.ok(seen > 20, `${seen} scrolling boxes`);
  assert.deepEqual(problems, []);
  assert.equal(unreachableScrollers('<div class="table-scroll rows">').length, 1);
  assert.equal(unreachableScrollers('<div class="table-scroll" tabindex="0" role="region" aria-label="Options">').length, 0);
});

// No internal link may land on a missing page or a missing anchor. A
// permalink's fragment (#v1:…) and #example are read by the tool, not the page.
test('every internal link and anchor lands on something the build made', () => {
  const redirects = readFileSync(join(dist, '_redirects'), 'utf8').split('\n').map((l) => l.split(/\s+/)[0]).filter(Boolean);
  const ids = new Map();
  const idsOf = (file) => {
    if (!ids.has(file)) ids.set(file, new Set([...readFileSync(file, 'utf8').matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
    return ids.get(file);
  };
  const target = (path) => {
    const p = join(dist, decodeURIComponent(path));
    try {
      if (statSync(p).isFile()) return p;
    } catch { /* not a file */ }
    try {
      if (statSync(join(p, 'index.html')).isFile()) return join(p, 'index.html');
    } catch { /* not a page */ }
    return redirects.includes(path) ? 'redirect' : null;
  };
  const tool = (fragment) => !fragment || fragment.startsWith('v1:') || fragment === 'example';
  const broken = [];
  let checked = 0;
  for (const f of htmlFiles(dist)) {
    for (const m of readFileSync(f, 'utf8').matchAll(/\s(?:href|src)="(\/[^"]*|#[^"]+)"/g)) {
      const [path, fragment] = m[1].split('#');
      checked++;
      const file = path === '' ? f : target(path.split('?')[0]);
      if (!file) broken.push(`${f.slice(dist.length)} -> ${m[1]}`);
      else if (file.endsWith('.html') && !tool(fragment) && !idsOf(file).has(fragment)) broken.push(`${f.slice(dist.length)} -> ${m[1]} (no such anchor)`);
    }
  }
  assert.ok(checked > 10_000, `${checked} links`);
  assert.deepEqual(broken, []);
});
