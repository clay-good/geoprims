// Inlines the interface's message catalog into Svelte components at build time
// (web/visual-theme, "Externalized strings and logical properties").
//
// A component names its words by key, `{T.tool.copy}`, and the catalog in
// src/lib/i18n/en.js holds them. Read at run time, every key would cost the
// shell a text-node write and the catalog a trip into every page's bundle,
// and the tool page sits at the edge of its 90 KB JavaScript budget. So the
// words are written back where the keys stand before Svelte compiles: as
// markup text, as an attribute value, or as a string literal inside code. The
// compiled output is what it was when the words were typed into the markup.
//
// A message with values is an arrow function returning a template literal and
// nothing else, so it can be written out as markup interpolation (`Show all
// {n} results`) or a template literal. Anything else, or a key the catalog
// lacks, fails the build rather than shipping the key or the whole catalog.
import { fileURLToPath } from 'node:url';

const CATALOG = fileURLToPath(new URL('../src/lib/i18n/en.js', import.meta.url));
const IMPORT = /^\s*import\s+T\s+from\s+['"][./]*(?:\.\.\/)*lib\/i18n\/en\.js['"];?\s*$/m;
const KEY = /(?<![\w$.])T\.([A-Za-z_$][\w$]*)\.([A-Za-z_$][\w$]*)/g;
const MARK = (i) => `\u0001${i}\u0001`;

/** The message at T.ns.key, or a build error naming the file. */
function lookup(catalog, ns, key, file) {
  const value = catalog[ns]?.[key];
  if (typeof value === 'string') return value;
  if (typeof value === 'function') {
    if (!/^\(?[\w$\s,]*\)?\s*=>\s*`[^`]*`$/.test(value.toString().trim())) {
      throw new Error(`${file}: T.${ns}.${key} must be an arrow function that returns one template literal`);
    }
    return value;
  }
  throw new Error(`${file}: T.${ns}.${key} is not in the message catalog`);
}

/** Splits a message into its static parts and argument slots. */
function parts(value, args) {
  if (typeof value === 'string') {
    if (args.length) throw new Error(`a plain message was given arguments`);
    return [value];
  }
  if (value.length !== args.length) throw new Error(`a message takes ${value.length} values and was given ${args.length}`);
  // Each slot is a marker, then the text splits on the markers: even pieces
  // are words, odd pieces are slot numbers.
  return value(...args.map((_, i) => MARK(i))).split('\u0001').map((piece, i) => (i % 2 ? args[Number(piece)] : piece));
}

/** The index just past the bracket that closes the one at `open`, skipping strings. */
function close(src, open) {
  const pairs = { '(': ')', '{': '}', '[': ']' };
  const stack = [];
  for (let i = open; i < src.length; i++) {
    const c = src[i];
    if (c === '"' || c === "'" || c === '`') {
      for (i++; i < src.length && src[i] !== c; i++) if (src[i] === '\\') i++;
      continue;
    }
    if (pairs[c]) stack.push(pairs[c]);
    else if (c === stack.at(-1)) {
      stack.pop();
      if (!stack.length) return i + 1;
    }
  }
  throw new Error('unbalanced brackets');
}

/** Top-level comma-separated arguments of a call whose "(" is at `open`. */
function argsOf(src, open) {
  const end = close(src, open);
  const inner = src.slice(open + 1, end - 1);
  const args = [];
  let depth = 0, start = 0;
  for (let i = 0; i < inner.length; i++) {
    const c = inner[i];
    if (c === '"' || c === "'" || c === '`') {
      for (i++; i < inner.length && inner[i] !== c; i++) if (inner[i] === '\\') i++;
    } else if ('([{'.includes(c)) depth++;
    else if (')]}'.includes(c)) depth--;
    else if (c === ',' && depth === 0) {
      args.push(inner.slice(start, i).trim());
      start = i + 1;
    }
  }
  if (inner.trim()) args.push(inner.slice(start).trim());
  return { args, end };
}

/** A key and its call at `at` in `src`: the message, its arguments, and where it ends. */
function reference(src, at, catalog, file) {
  const sticky = new RegExp(KEY.source, 'y');
  sticky.lastIndex = at;
  const m = sticky.exec(src);
  if (!m) return null;
  const value = lookup(catalog, m[1], m[2], file);
  let end = at + m[0].length;
  let args = [];
  if (src[end] === '(') ({ args, end } = argsOf(src, end));
  // A value can itself be a message: T.raster.at(T.raster.noData, where).
  return { pieces: parts(value, args.map((a) => inCode(a, catalog, file))), end };
}

const js = (pieces) => (pieces.length === 1
  ? JSON.stringify(pieces[0])
  : '`' + pieces.map((p, i) => (i % 2 ? '${(' + p + ')}' : p.replace(/[\\`]|\$\{/g, (c) => '\\' + c))).join('') + '`');
const text = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('{', '&#123;').replaceAll('}', '&#125;');
const attr = (s) => text(s).replaceAll('"', '&quot;');
const markup = (pieces, escape) => pieces.map((p, i) => (i % 2 ? `{${p}}` : escape(p))).join('');

/** Every key in code replaced by a string or template literal. */
function inCode(src, catalog, file) {
  let out = '';
  let last = 0;
  for (const m of src.matchAll(KEY)) {
    if (m.index < last) continue;
    const ref = reference(src, m.index, catalog, file);
    out += src.slice(last, m.index) + js(ref.pieces);
    last = ref.end;
  }
  return out + src.slice(last);
}

/**
 * Markup: a `{T.ns.key}` that is a whole text expression becomes text, one
 * that is a whole attribute value becomes a quoted attribute (or, with
 * values, a template literal), and a key inside a larger expression becomes a
 * literal there.
 */
function inMarkup(src, catalog, file) {
  let out = '';
  let last = 0;
  for (let i = src.indexOf('{T.'); i !== -1; i = src.indexOf('{T.', i + 1)) {
    if (i < last) continue;
    const ref = reference(src, i + 1, catalog, file);
    if (!ref || src[ref.end] !== '}') continue; // part of a larger expression
    const isAttr = /=\s*$/.test(src.slice(Math.max(last, i - 2), i));
    // A message with values in an attribute stays a template literal, as
    // it would have been typed, so a missing value still reads "undefined"
    // rather than changing how the attribute is compiled.
    const written = !isAttr ? markup(ref.pieces, text) : ref.pieces.length > 1 ? `{${js(ref.pieces)}}` : `"${markup(ref.pieces, attr)}"`;
    out += src.slice(last, i) + written;
    last = ref.end + 1;
  }
  return inCode(out + src.slice(last), catalog, file);
}

export function inlineMessages() {
  return {
    name: 'inline-messages',
    async markup({ content, filename }) {
      if (!IMPORT.test(content)) {
        // A key with no import would be a ReferenceError at run time.
        if (new RegExp(KEY.source).test(content)) throw new Error(`${filename}: uses T without importing the message catalog`);
        return;
      }
      // Fresh each build so an edited catalog is picked up in dev.
      const catalog = (await import(`${CATALOG}?t=${Date.now()}`)).default;
      const body = content.replace(IMPORT, '');
      let out = '';
      let last = 0;
      for (const m of body.matchAll(/<(script|style)\b[^>]*>[\s\S]*?<\/\1>/g)) {
        out += inMarkup(body.slice(last, m.index), catalog, filename);
        out += m[1] === 'script' ? inCode(m[0], catalog, filename) : m[0];
        last = m.index + m[0].length;
      }
      out += inMarkup(body.slice(last), catalog, filename);
      if (new RegExp(KEY.source).test(out)) throw new Error(`${filename}: a message key was left in the compiled source`);
      return { code: out };
    },
  };
}
