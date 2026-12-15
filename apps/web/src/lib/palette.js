// The command palette (web/command-palette): a WAI-ARIA combobox over the core
// search, loaded on first use. `/` or Ctrl/Cmd+K opens it, arrows or
// Ctrl+N/Ctrl+P move, Enter opens, Ctrl/Cmd+Enter opens in a new tab, and Esc
// closes it and returns focus to where it was. A pasted value (an H3 or S2
// cell, geohash, tile, Plus Code, Maidenhead or MGRS reference,
// coordinates, METAR, or altimeter group) is detected first, with the tools
// worth opening pre-filled with it. Starting the query with ">" lists actions
// instead of tools. A question with numbers
// ("density altitude 5000 ft 30C 29.80") offers the top tool filled in.
import { ask } from './ask.js';
import { personalize } from './boost.js';
import { audioOn, setAudioOn, sound } from './sound.js';
import { openSheet, setSingleKeys, singleKeysOn } from './keys.js';
import { COORD_FORMATS, fieldMode, isPinned, NUMBER_FORMATS, pins, PROFILES, recents, setCoordFormat, setFieldMode, setNumberFormat, setProfile, togglePin } from './prefs.js';

const LIMIT = 8;

const MODES = [
  ['paper', 'Paper (light)'],
  ['ink', 'Ink (dark)'],
];

/** Switches display mode through the header toggle, which saves the choice. */
function setDisplay(mode) {
  const toggle = document.querySelector('[data-theme-toggle]');
  if (!toggle || document.documentElement.dataset.theme === mode) return;
  toggle.click();
}

const page = (title, href, words) => ({ title, summary: href, words, run: () => (location.href = href) });

/** The palette's actions, rebuilt each time so their labels reflect current settings. */
function actions() {
  const on = singleKeysOn();
  const field = fieldMode();
  return [
    ...MODES.map(([mode, label]) => ({ title: `Display: ${label}`, summary: 'Change the display mode', words: `theme mode display color colour dark light ${mode}`, run: () => setDisplay(mode) })),
    audioOn()
      ? { title: 'Turn sounds off', summary: 'Interface sounds, off for every page', words: 'audio sound sounds mute off', run: () => setAudioOn(false) }
      : { title: 'Turn sounds on', summary: 'Quiet clicks and tones for results, warnings, and copies', words: 'audio sound sounds on', run: () => setAudioOn(true) },
    { title: 'Show keyboard shortcuts', summary: 'Or press ?', words: 'help keys keyboard shortcuts', run: openSheet },
    { title: on ? 'Turn single-key shortcuts off' : 'Turn single-key shortcuts on', summary: '/, ?, and g h; Ctrl+K always works', words: 'keys keyboard shortcuts single', run: () => setSingleKeys(!on) },
    ...PROFILES.map(([id, label]) => ({ title: `Units: ${label}`, summary: 'Unit profile for every tool', words: `units unit profile ${id}`, run: () => setProfile(id) })),
    { title: field ? 'Turn Field mode off' : 'Turn Field mode on', summary: 'Larger targets and results, with step buttons on each field', words: 'field mode gloves large big touch step buttons', run: () => setFieldMode(!field) },
    ...NUMBER_FORMATS.map(([id, label]) => ({ title: `Numbers: ${label}`, summary: id === 'decimal-comma' ? 'Decimal comma, for every tool' : 'Decimal point, for every tool', words: `number numbers format decimal ${id}`, run: () => setNumberFormat(id) })),
    ...COORD_FORMATS.map(([id, label]) => ({ title: `Coordinates: ${label}`, summary: 'How maps write coordinates', words: `coordinates coordinate format position ${id}`, run: () => setCoordFormat(id) })),
    page('Go to methodology', '/methodology/', 'how checked verification'),
    page('Go to changelog', '/changelog/', 'changes history results'),
    page('Go to sources', '/sources/', 'references standards citations'),
    page('Manage offline data', '/offline/', 'pack packs download storage maps'),
    page('Go to known issues', '/known-issues/', 'bugs problems'),
    page('Go to disclaimer', '/disclaimer/', 'safety legal'),
  ];
}
const route = (id) => '/' + id.split('.').join('/') + '/';
let dialog, input, list, status;
let results = [];
let active = -1;
let restore = null;

function build() {
  dialog = document.createElement('dialog');
  dialog.className = 'palette';
  dialog.setAttribute('aria-label', 'Search tools');
  dialog.innerHTML = `
    <input type="search" role="combobox" aria-expanded="false" aria-controls="palette-list" aria-autocomplete="list"
      aria-label="Search tools" placeholder="Search tools, paste a value, or type > for actions" autocomplete="off" spellcheck="false" enterkeyhint="go" />
    <ul id="palette-list" role="listbox" aria-label="Tools"></ul>
    <p class="palette-keys" aria-hidden="true"><kbd>↑</kbd><kbd>↓</kbd> move · <kbd>Enter</kbd> open · <kbd>Ctrl</kbd>+<kbd>Enter</kbd> new tab · <kbd>Esc</kbd> close</p>
    <p class="sr-only" role="status" aria-live="polite"></p>`;
  document.body.append(dialog);
  input = dialog.querySelector('input');
  list = dialog.querySelector('ul');
  status = dialog.querySelector('[role=status]');
  input.addEventListener('input', update);
  input.addEventListener('keydown', onKey);
  list.addEventListener('mousedown', (e) => e.preventDefault()); // keep focus in the field
  list.addEventListener('click', (e) => {
    const li = e.target.closest('[role=option]');
    if (li) go(Number(li.dataset.i), e.ctrlKey || e.metaKey);
  });
  dialog.addEventListener('close', () => {
    restore?.focus?.();
    restore = null;
  });
  dialog.addEventListener('click', (e) => {
    if (e.target === dialog) dialog.close(); // a click on the backdrop
  });
}

function render() {
  list.replaceChildren(
    ...results.flatMap((r, i) => {
      const rows = [];
      if (r.head) {
        const head = document.createElement('li');
        head.setAttribute('role', 'presentation');
        head.className = 'palette-detected';
        const strong = document.createElement('strong');
        strong.textContent = r.head;
        head.append(strong, ` ${r.headDetail}`);
        rows.push(head);
      }
      const li = document.createElement('li');
      li.id = `palette-opt-${i}`;
      li.setAttribute('role', 'option');
      li.setAttribute('aria-selected', String(i === active));
      li.dataset.i = i;
      const title = document.createElement('span');
      title.className = 'palette-title';
      title.textContent = r.title;
      li.append(title);
      if (r.stability === 'experimental') {
        const badge = document.createElement('span');
        badge.className = 'badge';
        badge.textContent = 'Experimental';
        li.append(' ', badge);
      }
      const summary = document.createElement('span');
      summary.className = 'palette-summary';
      summary.textContent = r.summary;
      li.append(summary);
      rows.push(li);
      return rows;
    }),
  );
  input.setAttribute('aria-expanded', String(results.length > 0));
  if (active >= 0) {
    input.setAttribute('aria-activedescendant', `palette-opt-${active}`);
    document.getElementById(`palette-opt-${active}`)?.scrollIntoView({ block: 'nearest' });
  } else input.removeAttribute('aria-activedescendant');
}

async function update() {
  const query = input.value.trim();
  if (!query) {
    // Pinned tools first, then recent ones.
    const pinned = pins();
    const seen = new Set(pinned.map((p) => p.id));
    const recent = recents().filter((r) => !seen.has(r.id)).slice(0, LIMIT);
    results = [
      ...pinned.map((p, k) => ({ ...p, summary: 'Pinned', head: k === 0 ? 'Pinned tools.' : null, headDetail: '' })),
      ...recent.map((r, k) => ({ ...r, summary: 'Recent', head: k === 0 ? 'Recent tools.' : null, headDetail: '' })),
    ];
    active = results.length ? 0 : -1;
    status.textContent = results.length ? `${pinned.length} pinned and ${recent.length} recent tools` : '';
    return render();
  }
  if (query.startsWith('>')) {
    const words = query.slice(1).toLowerCase().split(/\s+/).filter(Boolean);
    results = actions().filter((a) => words.every((w) => `${a.title} ${a.words}`.toLowerCase().includes(w)));
    active = results.length ? 0 : -1;
    render();
    status.textContent = results.length ? `${results.length} ${results.length === 1 ? 'action' : 'actions'}` : 'No actions found';
    return;
  }
  // The same resolver the home search uses, so a question lands in one place.
  const answered = await ask(query, { limit: LIMIT });
  if (!answered || query !== input.value.trim()) return; // superseded by a newer keystroke
  results = personalize(answered.results, { pinned: pins().map((p) => p.id), recent: recents().slice(0, 10).map((r) => r.id) });
  active = results.length ? 0 : -1;
  render();
  const tools = results.filter((r) => r.kind === 'tool');
  const parts = [];
  if (answered.filled) parts.push(results[0].head);
  if (answered.found.length) parts.push(`Detected ${answered.found.map((f) => f.label).join(', ')}`);
  parts.push(tools.length ? `${tools.length} ${tools.length === 1 ? 'tool' : 'tools'} found` : 'No tools found');
  status.textContent = parts.join('. ');
}

function move(by) {
  if (!results.length) return;
  active = (active + by + results.length) % results.length;
  render();
}

function go(i, newTab) {
  const r = results[i];
  if (!r) return;
  if (r.run) {
    dialog.close();
    return r.run();
  }
  const href = r.href ?? route(r.id);
  if (newTab) window.open(href, '_blank', 'noopener');
  else {
    dialog.close();
    location.href = href;
    // Same page, new inputs: only the hash changed, so reload to read it.
    if (href.startsWith(`${location.pathname}#`)) location.reload();
  }
}

function pin(i) {
  const result = results[i];
  if (!result?.id || result.run) return;
  togglePin({ id: result.id, title: result.title, route: result.href ?? route(result.id) });
  const pinned = isPinned(result.id);
  result.summary = pinned ? 'Pinned' : 'Unpinned';
  status.textContent = `${result.title} ${pinned ? 'pinned' : 'unpinned'}`;
  render();
}

function onKey(e) {
  const ctrl = e.ctrlKey && !e.metaKey && !e.altKey;
  if (e.key === 'ArrowDown' || (ctrl && e.key === 'n')) move(1);
  else if (e.key === 'ArrowUp' || (ctrl && e.key === 'p')) move(-1);
  else if (e.key === 'Enter') go(active, e.ctrlKey || e.metaKey);
  else if (e.key === 'Tab') pin(active);
  else return;
  e.preventDefault();
}

/** Opens the palette, optionally with a query already typed (example chips, "search all tools"). */
export function openPalette(query = '') {
  if (!dialog) build();
  if (query) input.value = query;
  if (dialog.open) return query ? update() : input.focus();
  restore = document.activeElement;
  dialog.showModal();
  sound('palette');
  if (!query) input.select();
  input.focus();
  update();
}
