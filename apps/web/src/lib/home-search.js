// The home field shows the same core search and value detection as the palette.
import { detect, search } from './compute.js';

const route = (id) => '/' + id.split('.').join('/') + '/';

export function wireHomeSearch(openPalette) {
  const form = document.querySelector('form.hero-search');
  const input = form?.querySelector('input[name=q]');
  const list = document.querySelector('#home-results');
  const status = document.querySelector('#home-search-status');
  if (!form || !input || !list || !status) return;

  let results = [];
  let active = -1;

  function render() {
    list.replaceChildren(...results.map((result, i) => {
      const item = document.createElement('li');
      item.id = `home-result-${i}`;
      item.setAttribute('role', 'option');
      item.setAttribute('aria-selected', String(i === active));
      item.dataset.index = String(i);
      const title = document.createElement('span');
      title.className = 'palette-title';
      title.textContent = result.title;
      item.append(title);
      if (result.stability === 'experimental') {
        const badge = document.createElement('span');
        badge.className = 'badge';
        badge.textContent = 'Experimental';
        item.append(' ', badge);
      }
      const summary = document.createElement('span');
      summary.className = 'palette-summary';
      summary.textContent = result.summary;
      item.append(summary);
      return item;
    }));
    const visible = Boolean(input.value.trim() && results.length && document.activeElement === input);
    list.hidden = !visible;
    input.setAttribute('aria-expanded', String(visible));
    if (visible && active >= 0) input.setAttribute('aria-activedescendant', `home-result-${active}`);
    else input.removeAttribute('aria-activedescendant');
    status.textContent = input.value.trim()
      ? `${results.length} ${results.length === 1 ? 'suggestion' : 'suggestions'}`
      : '';
  }

  async function update() {
    const query = input.value.trim();
    if (!query) {
      results = [];
      active = -1;
      render();
      return;
    }
    results = [];
    active = -1;
    render();
    const [out, det] = await Promise.all([
      search({ query, limit: 8, includeExperimental: true }),
      /[\d+/]/.test(query) ? detect(query) : null,
    ]);
    if (query !== input.value.trim() || !out) return;
    const found = det?.ok ? det.result.found : [];
    const detected = found.flatMap((value) => value.actions.map((action) => ({
      title: action.title,
      summary: `Opens with ${value.value}`,
      href: action.href,
    })));
    const tools = out.ok ? out.result.results : [];
    results = [...(tools[0]?.open ?? []), ...detected, ...(detected.length ? [] : tools)].slice(0, 8);
    active = results.length ? 0 : -1;
    render();
  }

  function go(index) {
    const result = results[index];
    if (!result) return false;
    location.href = result.href ?? route(result.id);
    return true;
  }

  input.addEventListener('input', update);
  input.addEventListener('focus', render);
  input.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      active = -1;
      list.hidden = true;
      input.setAttribute('aria-expanded', 'false');
      input.removeAttribute('aria-activedescendant');
      event.preventDefault();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      if (!results.length) return;
      active = (active + (event.key === 'ArrowDown' ? 1 : -1) + results.length) % results.length;
      render();
      list.querySelector(`[data-index="${active}"]`)?.scrollIntoView({ block: 'nearest' });
      event.preventDefault();
    }
  });
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    if (!go(active)) openPalette(input.value.trim());
  });
  list.addEventListener('mousedown', (event) => event.preventDefault());
  list.addEventListener('click', (event) => {
    const item = event.target.closest('[role=option]');
    if (item) go(Number(item.dataset.index));
  });
  document.addEventListener('pointerdown', (event) => {
    if (!form.parentElement.contains(event.target)) {
      list.hidden = true;
      input.setAttribute('aria-expanded', 'false');
      input.removeAttribute('aria-activedescendant');
    }
  });
}
