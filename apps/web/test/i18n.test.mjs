// Logical properties and the message catalog (web/visual-theme,
// "Externalized strings and logical properties"). The site is US English
// today, and stays translatable by not baking the writing direction into the
// layout and by keeping every word a component shows in the catalog,
// src/lib/i18n/en.js, which scripts/inline-messages.mjs writes back into the
// Svelte components at build time.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compile, preprocess } from 'svelte/compiler';
import * as messages from '../src/lib/messages.js';
import catalog from '../src/lib/i18n/en.js';
import { inlineMessages } from '../scripts/inline-messages.mjs';

const web = new URL('..', import.meta.url).pathname;
const src = join(web, 'src');
const dist = join(web, 'dist');

/** A physical direction in a property a logical one covers. */
export const PHYSICAL = [
  /\b(?:margin|padding|border|inset|scroll-margin|scroll-padding)-(?:left|right)\b/,
  /\btext-align:\s*(?:left|right)\b/,
  /\bborder-(?:top|bottom)-(?:left|right)-radius\b/,
  /(?<![-\w])(?:left|right):\s*(?!auto\b)/,
];

function files(dir, ext, out = []) {
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) files(p, ext, out);
    else if (ext.some((e) => f.endsWith(e))) out.push(p);
  }
  return out;
}

/** Every physical-direction declaration in a stylesheet, with its line. */
export function physical(css) {
  const out = [];
  css.split('\n').forEach((line, i) => {
    // A comment explaining why is allowed to name one.
    if (line.trim().startsWith('/*') || line.trim().startsWith('*')) return;
    for (const rule of PHYSICAL) {
      const m = rule.exec(line);
      if (m) out.push({ line: i + 1, text: m[0].trim() });
    }
  });
  return out;
}

test('no stylesheet bakes in a writing direction', () => {
  const problems = [];
  for (const file of files(src, ['.css', '.svelte', '.astro'])) {
    for (const p of physical(readFileSync(file, 'utf8'))) {
      problems.push(`${file.slice(src.length)}:${p.line} uses ${p.text}`);
    }
  }
  assert.deepEqual(problems, []);
});

test('the lint catches a physical property, and leaves the logical one alone', () => {
  assert.deepEqual(physical('.x { margin-left: 1rem; }').map((p) => p.text), ['margin-left']);
  assert.deepEqual(physical('.x { text-align: left; }').map((p) => p.text), ['text-align: left']);
  assert.deepEqual(physical('.x { left: 0; }').map((p) => p.text), ['left:']);
  assert.deepEqual(physical('.x { margin-inline-start: 1rem; text-align: start; inset-inline-start: 0; }'), []);
  // A word that merely contains one is not a match.
  assert.deepEqual(physical('.x { border-inline-start-width: 1px; }'), []);
});

test('the built stylesheets carry no physical direction either', () => {
  const problems = [];
  for (const file of files(join(dist, '_astro'), ['.css'])) {
    for (const p of physical(readFileSync(file, 'utf8'))) problems.push(`${file.slice(dist.length)}: ${p.text}`);
  }
  assert.deepEqual(problems, []);
});

test('a message shown in more than one place lives in the catalog', () => {
  const shared = Object.entries(messages).filter(([, v]) => typeof v === 'string');
  assert.ok(shared.length > 0, 'the catalog is empty');
  const sources = files(src, ['.js', '.svelte', '.astro']).filter((f) => !f.endsWith('messages.js'));
  for (const [name, text] of shared) {
    const inline = sources.filter((f) => readFileSync(f, 'utf8').includes(text.slice(0, 40)));
    assert.deepEqual(inline, [], `${name} is written out again in ${inline.map((f) => f.slice(src.length)).join(', ')}`);
  }
});

// ------------------------------------------------------------ the string lint

/** Attributes a reader sees or hears. */
const VISIBLE_ATTRS = new Set(['aria-label', 'aria-description', 'aria-roledescription', 'aria-valuetext', 'aria-placeholder', 'title', 'placeholder', 'alt', 'label']);
/** Words in code that are names for the machine, not for the reader. */
const CODE_WORDS = new Set(['Enter', 'Escape', 'Tab', 'Backspace', 'Delete', 'Home', 'End', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Content-Type']);
const blank = (s) => s.replace(/[^\n]/g, ' ');
const lineOf = (src, i) => src.slice(0, i).split('\n').length;

function skipString(src, i) {
  const q = src[i];
  for (i++; i < src.length && src[i] !== q; i++) if (src[i] === '\\') i++;
  return i + 1;
}
function closeBrace(src, i) {
  let depth = 0;
  for (; i < src.length; i++) {
    const c = src[i];
    if (c === '"' || c === "'" || c === '`') i = skipString(src, i) - 1;
    else if (c === '{') depth++;
    else if (c === '}' && --depth === 0) return i + 1;
  }
  return src.length;
}

/** String literals in code, a template literal's interpolations blanked, with offsets. */
function codeStrings(code) {
  const out = [];
  for (let i = 0; i < code.length; i++) {
    const c = code[i];
    if (c === '/' && code[i + 1] === '/') {
      i = code.indexOf('\n', i);
      if (i < 0) break;
    } else if (c === '/' && code[i + 1] === '*') i = code.indexOf('*/', i) + 1;
    else if (c === '"' || c === "'" || c === '`') {
      const end = skipString(code, i);
      const text = code.slice(i + 1, end - 1);
      out.push({ at: i, text: c === '`' ? text.replace(/\$\{[^}]*\}/g, ' ') : text });
      i = end - 1;
    }
  }
  return out;
}

/**
 * Whether a string in code reads as words someone would see. Identifiers,
 * paths, codes, CSS selectors, class lists, custom properties, and key names
 * are code; a capitalized word, a phrase, or a sentence is words.
 */
export function prose(text) {
  const t = text.trim();
  if (!/[A-Za-z]{2}/.test(t) || CODE_WORDS.has(t) || /^--[\w-]+:/.test(t)) return false;
  if (!/\s/.test(t)) {
    const word = t.replace(/^[(\[“"']+/, '');
    return /^[A-Z][a-z]+(?:[^A-Za-z/.#]|$)/.test(word) || (/[a-z][.!?…:]$/.test(word) && !/[/.#]\w/.test(word));
  }
  if (/[.#[][a-z]/.test(t) && !/[.!?…]$/.test(t) && !/^[A-Z]/.test(t)) return false; // a selector
  if (/^[a-z][a-z0-9-]*(?:\s+[a-z][a-z0-9-]*)*$/.test(t) && /-/.test(t)) return false; // class names
  return /[A-Za-z]{2,}\s+[A-Za-z]/.test(t) || /^[A-Z][a-z]/.test(t);
}

/**
 * User-visible literal text in a Svelte or Astro component: text between
 * tags, a visible attribute's quoted value, and words in a string literal in
 * code or a markup expression. A line marked `// i18n-ignore: <why>` is skipped,
 * for words that never reach the reader. Console messages are for developers.
 */
export function literals(src, file = '') {
  const problems = [];
  const code = [];
  let s = src.replace(/<!--[\s\S]*?-->/g, blank).replace(/<style\b[\s\S]*?<\/style>/g, blank);
  s = s.replace(/^---\n[\s\S]*?\n---/, (m) => {
    code.push({ at: 0, body: m, jsx: false });
    return blank(m);
  });
  s = s.replace(/(<script\b(?:[^>/]|\/(?!>))*>)([\s\S]*?)<\/script>/g, (m, open, body, at) => {
    code.push({ at: at + open.length, body, jsx: false });
    return blank(m);
  });
  let markup = '';
  for (let i = 0; i < s.length; i++) {
    if (s[i] !== '{') {
      markup += s[i];
      continue;
    }
    const end = closeBrace(s, i);
    code.push({ at: i, body: s.slice(i, end), jsx: file.endsWith('.astro') });
    markup += blank(s.slice(i, end));
    i = end - 1;
  }
  const lines = src.split('\n');
  const report = (at, text) => {
    const line = lineOf(src, at);
    if (!/\/\/ i18n-ignore: \S/.test(lines[line - 1])) problems.push({ line, text: text.trim().slice(0, 80) });
  };
  for (const { at, body, jsx } of code) {
    for (const lit of codeStrings(body)) {
      const before = body.slice(Math.max(0, lit.at - 200), lit.at);
      // A class list in markup inside an expression is code: class="card notice".
      if (prose(lit.text) && !/console\.\w+\([^)]*$/.test(before) && !/\bclass=\{?$/.test(before)) report(at + lit.at, lit.text);
    }
    // Markup inside an Astro expression: {list.map((x) => <li>words</li>)}.
    // A comparison (n > 1 && list.length < 9) is code, not text between tags.
    if (jsx) for (const m of body.matchAll(/>([^<>{}]*[A-Za-z]{2}[^<>{}]*)</g)) if (!/&&|\|\||=>|[!=]==?/.test(m[1])) report(at + m.index, m[1]);
  }
  for (const m of markup.matchAll(/<[a-zA-Z][^>]*>/g)) {
    for (const a of m[0].matchAll(/([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) {
      const value = a[2] ?? a[3];
      if (VISIBLE_ATTRS.has(a[1]) && /[A-Za-z]/.test(value)) report(m.index, `${a[1]}="${value}"`);
    }
  }
  const text = markup.replace(/<[^>]*>/g, blank).replace(/&[a-z]+;|&#\d+;/gi, (e) => blank(e));
  for (const m of text.matchAll(/\S[^\n]*[A-Za-z]{2}[^\n]*/g)) report(m.index, m[0]);
  return problems;
}

/**
 * Pages whose body is a document rather than interface: the home page's
 * copy and the trust pages (privacy, security, methodology, and the rest).
 * Each would be translated whole, as a document, so its words stay in the
 * page. Every other page template is scanned like a component.
 */
export const DOCUMENT_PAGES = new Set([
  'index.astro',
  'accuracy/index.astro',
  'agents/index.astro',
  'disclaimer/index.astro',
  'licenses/index.astro',
  'methodology/index.astro',
  'privacy/index.astro',
  'quality/index.astro',
  'security/index.astro',
  'sources/index.astro',
]);

/** The components, the layout, and every page template that is interface. */
function interfaceFiles() {
  const pages = join(src, 'pages');
  return [
    ...files(join(src, 'components'), ['.svelte', '.astro']),
    ...files(join(src, 'layouts'), ['.astro']),
    ...files(pages, ['.astro']).filter((f) => !DOCUMENT_PAGES.has(f.slice(pages.length + 1))),
  ];
}

test('no component or interface page shows a word that is not in the message catalog', () => {
  // web/visual-theme, "String externalization": the i18n lint scans the
  // components, the layout every page is built on, and the page templates
  // that are interface rather than a document.
  const scanned = interfaceFiles();
  assert.ok(scanned.length >= 26, `${scanned.length} files scanned`);
  for (const page of DOCUMENT_PAGES) assert.ok(statSync(join(src, 'pages', page)).isFile(), `${page} is listed but missing`);
  const problems = scanned.flatMap((file) => literals(readFileSync(file, 'utf8'), file).map((p) => `${file.slice(src.length)}:${p.line} "${p.text}"`));
  assert.deepEqual(problems, []);
});

test('the string lint catches words wherever a component can show them', () => {
  const found = (code, file = 'x.svelte') => literals(code, file).map((p) => p.text);
  assert.deepEqual(found('<p>Copy the plan</p>'), ['Copy the plan']);
  assert.deepEqual(found('<button aria-label="Zoom in">+</button>'), ['aria-label="Zoom in"']);
  assert.deepEqual(found('<input placeholder="Like 3702" />'), ['placeholder="Like 3702"']);
  assert.deepEqual(found("<p>{done ? 'Copied' : 'Copy'}</p>"), ['Copied', 'Copy']);
  assert.deepEqual(found('<p>{`Show all ${n} results`}</p>'), ['Show all   results']);
  assert.deepEqual(found("<script>status = 'Give the profile a name first.';</script>"), ['Give the profile a name first.']);
  assert.deepEqual(found("<script>const what = 'the planned route';</script>"), ['the planned route']);
  assert.deepEqual(found("<option>{n}{example ? ' (Example)' : ''}</option>"), ['(Example)']);
  assert.deepEqual(found('<ul>{xs.map((x) => <li>Each tool</li>)}</ul>', 'x.astro'), ['Each tool']);
  assert.deepEqual(found("---\nconst title = 'Offline data';\n---\n<h1>{title}</h1>", 'x.astro'), ['Offline data']);
  assert.deepEqual(found('{ok && <p class="card notice">Not yet checked</p>}', 'x.astro'), ['Not yet checked']);
});

test('the string lint leaves code alone', () => {
  const found = (code) => literals(code, 'x.svelte');
  assert.deepEqual(found("<script>import { x } from '../lib/x.js'; if (e.key === 'Enter') go('field-a');</script>"), []);
  assert.deepEqual(found("<script>document.querySelector('form.inputs input'); el.className = 'quiet more-options';</script>"), []);
  assert.deepEqual(found("<script>headers: { 'Content-Type': 'application/json' }; console.warn('GPU renderer failed; using Canvas2D.');</script>"), []);
  assert.deepEqual(found("<script>reject(new Error('bot check failed')); // i18n-ignore: not shown</script>"), []);
  assert.deepEqual(found('<div class="card answer" style={`--bar: ${n}`} id="x">{T.tool.copy} → ±</div>'), []);
  // A class list inside an Astro expression, and a comparison between tags.
  assert.deepEqual(literals('{xs.map((n) => <p class="card notice more">{n}</p>)}', 'x.astro'), []);
  assert.deepEqual(literals('{groups.length > 1 && groups.length <= 12 && <nav />}', 'x.astro'), []);
});

// ------------------------------------------------------------ the catalog

test('every message in the catalog is used, and every one used exists', () => {
  const sources = interfaceFiles().map((f) => readFileSync(f, 'utf8')).join('\n');
  const used = new Set([...sources.matchAll(/(?<![\w$.])T\.(\w+)\.(\w+)/g)].map((m) => `${m[1]}.${m[2]}`));
  const defined = Object.entries(catalog).flatMap(([ns, entries]) => Object.keys(entries).map((k) => `${ns}.${k}`));
  assert.ok(defined.length > 300, `${defined.length} messages`);
  assert.deepEqual(defined.filter((k) => !used.has(k)), [], 'messages no component uses');
  assert.deepEqual([...used].filter((k) => !defined.includes(k)), [], 'keys the catalog lacks');
});

test('a message with values only places them, so it can be written into markup', () => {
  const shape = /^\(?[\w$\s,]*\)?\s*=>\s*`[^`]*`$/;
  for (const [ns, entries] of Object.entries(catalog)) {
    for (const [key, value] of Object.entries(entries)) {
      if (typeof value === 'function') assert.match(value.toString(), shape, `T.${ns}.${key}`);
      else assert.equal(typeof value, 'string', `T.${ns}.${key}`);
    }
  }
});

// ------------------------------------------------------------ inlining

const inline = async (code) => (await preprocess(code, [inlineMessages()], { filename: 'Fixture.svelte' })).code;
const IMPORT = "<script>\n  import T from '../lib/i18n/en.js';\n</script>\n";

test('the build writes a message back as markup text, an attribute, or a literal', async () => {
  const out = await inline(`${IMPORT}<button title={T.tool.plusMinus} aria-label={T.tool.changeSign(name)}>{T.tool.copy}</button><p>{T.tool.showAll(n)}</p><p>{done ? T.tool.copiedShort : T.tool.copy}</p>`);
  assert.equal(
    out,
    '<script>\n\n</script>\n<button title="Plus or minus" aria-label={`Change the sign of ${(name)}`}>Copy</button><p>Show all {n} results</p><p>{done ? "Copied ✓" : "Copy"}</p>',
  );
});

test('a message inside another message\'s values is written in too, and markup characters are escaped', async () => {
  const out = await inline(`${IMPORT}<script>\n  const x = T.raster.at(v === null ? T.raster.noData : v, where);\n</script>\n<p>{T.tool.coordinatePlaceholder}</p><i title={T.tool.coordinatePlaceholder}></i>`);
  assert.match(out, /const x = `\$\{\(v === null \? "No-data" : v\)\} at \$\{\(where\)\}`;/);
  assert.ok(out.includes(`<p>40°26'46"N 79°58'56"W, 9q8yyk8yuv, 849VCWC8+R9</p>`));
  assert.ok(out.includes(`<i title="40°26'46&quot;N 79°58'56&quot;W, 9q8yyk8yuv, 849VCWC8+R9"></i>`));
});

test('an unknown key, or a key without the import, fails the build', async () => {
  await assert.rejects(inline(`${IMPORT}<p>{T.tool.noSuchMessage}</p>`), /T\.tool\.noSuchMessage is not in the message catalog/);
  await assert.rejects(inline('<p>{T.tool.copy}</p>'), /uses T without importing/);
});

test('every component compiles from the catalog to the code its words would have made', async () => {
  // No key and no catalog ships: the compiled client code names no message.
  for (const file of files(join(src, 'components'), ['.svelte'])) {
    const code = await inline(readFileSync(file, 'utf8'));
    const js = compile(code, { generate: 'client', filename: file }).js.code;
    assert.doesNotMatch(js, /i18n\/en\.js|(?<![\w$.])T\.\w+\.\w+/, file.slice(src.length));
  }
});
