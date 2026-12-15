// Tool chaining (web/app-shell, "Tool chaining"). An answer is often the next
// tool's input. This checks what "send to" offers, the single link that
// carries the value, and the breadcrumb the next page shows.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cameFrom, chainHref, chainState, chainTargets, MAX_TARGETS, routeOf } from '../src/lib/chain.mjs';
import { fuelHandoff, windHandoff } from '../src/lib/handoff/aviation.mjs';
import { clearanceHandoff, handoff as navigationHandoff, tideHandoff } from '../src/lib/handoff/navigation.mjs';
import { hydrologyHandoff } from '../src/lib/handoff/raster.mjs';
import { nodeHost } from '../../../packages/runtime/src/node.mjs';

const web = new URL('..', import.meta.url).pathname;
const root = join(web, '../..');
const catalog = JSON.parse(readFileSync(join(root, 'dist/catalog/v1.json'), 'utf8'));
const byId = (id) => catalog.tools.find((t) => t.id === id);
const host = nodeHost(join(root, 'dist/wasm'));
const linkModule = await host.module('link');
const link = async (state) => JSON.parse(await linkModule.callString('gp_link_encode', JSON.stringify({ state })));
const unlink = async (fragment) => JSON.parse(await linkModule.callString('gp_link_decode', fragment));

test('a geodesic course can be sent to the wind triangle', async () => {
  // The scenario: the initial course from a geodesic inverse goes into the
  // wind-triangle tool's course input, and the page opens with it populated
  // and a breadcrumb back.
  const from = byId('navigation.geodesic.inverse');
  const targets = chainTargets(catalog.tools, from, 'azimuth1');
  const wind = targets.find((t) => t.id === 'aviation.wind.heading-groundspeed');
  assert.ok(wind, `the wind triangle is not offered: ${targets.map((t) => t.id).join(', ')}`);
  assert.equal(wind.field, 'course');

  const state = chainState(wind, '64.5 deg', from.id);
  const enc = await link(state);
  assert.ok(enc.ok, JSON.stringify(enc).slice(0, 200));
  const href = chainHref(wind, enc.result.fragment);
  assert.match(href, /^\/aviation\/wind\/heading-groundspeed\/#v1:/);

  // The link opens the wind tool with the course in it, and says where it came from.
  const back = await unlink(enc.result.fragment);
  assert.ok(back.ok);
  assert.equal(back.result.state.i.course, '64.5 deg');
  assert.deepEqual(cameFrom(back.result.state, catalog.tools), {
    id: 'navigation.geodesic.inverse',
    title: from.title,
    href: '/navigation/geodesic/inverse/',
  });
});

test('only tools that take the same kind of value are offered', () => {
  const from = byId('aviation.altimetry.density-altitude');
  for (const target of chainTargets(catalog.tools, from, 'density_altitude')) {
    const schema = byId(target.id).inputs.properties[target.field];
    assert.equal(schema['x-quantity'], from.outputs.properties.density_altitude['x-quantity'], target.id);
  }
});

test('a field that means the same thing comes first', () => {
  const from = byId('navigation.geodesic.inverse');
  const first = chainTargets(catalog.tools, from, 'azimuth1')[0];
  assert.match(`${first.fieldTitle}`.toLowerCase(), /course|azimuth/);
});

test('a coordinate is not offered: a point is two fields and a different gesture', () => {
  const from = byId('geodesy.utm.inverse');
  for (const name of Object.keys(from.outputs.properties)) {
    for (const target of chainTargets(catalog.tools, from, name)) {
      assert.ok(!/(^|_)(lat|lon|latitude|longitude)\d*$/.test(target.field), `${name} → ${target.id}.${target.field}`);
    }
  }
});

test('the list stays readable, and a tool never sends to itself', () => {
  let offered = 0;
  for (const t of catalog.tools) {
    for (const name of Object.keys(t.outputs.properties)) {
      const targets = chainTargets(catalog.tools, t, name);
      assert.ok(targets.length <= MAX_TARGETS, `${t.id}.${name}: ${targets.length} targets`);
      assert.ok(!targets.some((x) => x.id === t.id), `${t.id} sends to itself`);
      offered += targets.length;
    }
  }
  assert.ok(offered > 500, `only ${offered} destinations across the catalog`);
});

test('a link with no breadcrumb shows none, and an unknown one is ignored', () => {
  assert.equal(cameFrom({ i: {} }, catalog.tools), null);
  assert.equal(cameFrom({ c: 'not.a.tool' }, catalog.tools), null);
});

test('the page offers the control and knows what to do with it', () => {
  const html = readFileSync(join(web, 'dist/navigation/geodesic/inverse/index.html'), 'utf8');
  assert.match(html, /class="send-open"/, 'no send control on the page');
  assert.match(html, /aria-label="Send [^"]+ to another tool"/);
  const app = readFileSync(join(web, 'src/components/ToolApp.svelte'), 'utf8');
  // The catalog is fetched only when a reader asks, not on every page load.
  assert.match(app, /tools \?\?= \(await \(await fetch\('\/catalog\/v1\.json'\)\)\.json\(\)\)\.tools/);
  assert.match(app, /class="came-from"/);
});

test('routeOf turns a tool id into its path', () => {
  assert.equal(routeOf('aviation.wind.heading-groundspeed'), '/aviation/wind/heading-groundspeed/');
});

test('a METAR wind goes to the runway tool marked true, and the runway tool asks for the variation', async () => {
  // aviation/weather-decoding "Hand-off to runway components".
  const invoke = async (id, input) => JSON.parse(await host.invoke(id, JSON.stringify(input)));
  const metar = await invoke('aviation.weather.metar-decode', { report: 'KDEN 181753Z 30015G25KT 10SM FEW080 30/08 A2980' });
  const h = windHandoff('aviation.weather.metar-decode', metar);
  assert.equal(h.id, 'aviation.wind.runway-components');
  assert.deepEqual(h.state.i, { wind_direction: '300 deg', wind_speed: '15 kt', gust: '25 kt', wind_reference: 'true' });
  // The link carries it intact.
  const enc = await link(h.state);
  assert.ok(enc.ok);
  assert.deepEqual((await unlink(enc.result.fragment)).result.state.i, h.state.i);
  // With a magnetic runway number the runway tool asks for the variation, then answers.
  const asks = await invoke(h.id, { ...h.state.i, runway: '26' });
  assert.equal(asks.ok, false);
  assert.match(asks.error.message, /variation/);
  const answers = await invoke(h.id, { ...h.state.i, runway: '26', variation: '8' });
  assert.ok(answers.ok, JSON.stringify(answers.error));
  // A variable wind has no direction to hand off; other tools hand off nothing.
  const vrb = await invoke('aviation.weather.metar-decode', { report: 'KDEN 181753Z VRB03KT 10SM FEW080 30/08 A2980' });
  assert.equal(windHandoff('aviation.weather.metar-decode', vrb), null);
  assert.equal(windHandoff('aviation.wind.runway-components', metar), null);
  // One winds-aloft level goes to the wind triangle, also marked true.
  const fb = await invoke('aviation.weather.fb-winds-decode', { report: '731960', level: '34000 ft' });
  const w = windHandoff('aviation.weather.fb-winds-decode', fb);
  assert.equal(w.id, 'aviation.wind.heading-groundspeed');
  assert.deepEqual(w.state.i, { wind_direction: '230 deg', wind_speed: '119 kt', wind_reference: 'true' });
  const triangle = await invoke(w.id, { ...w.state.i, course: '090 deg', tas: '450 kt' });
  assert.ok(triangle.ok, JSON.stringify(triangle.error));
});

test('a fuel density at a temperature goes to fuel weight, and its sentence names the temperature', async () => {
  // aviation/fuel-density "Feeds the fuel weight tool".
  const invoke = async (id, input) => JSON.parse(await host.invoke(id, JSON.stringify(input)));
  const input = { fuel: 'jet-a', density_15: '840 kg/m3', temperature: '-10 degC', volume: '50 gal' };
  const corrected = await invoke('aviation.loading.fuel-density-temperature', input);
  assert.ok(corrected.ok, JSON.stringify(corrected.error));
  const h = fuelHandoff('aviation.loading.fuel-density-temperature', corrected, input);
  assert.equal(h.id, 'aviation.loading.fuel-weight');
  assert.equal(h.state.i.fuel_temperature, '-10 degC');
  assert.equal(h.state.i.volume, '50 gal');
  // The link carries it intact, and the fuel weight tool uses it.
  const enc = await link(h.state);
  assert.ok(enc.ok);
  assert.deepEqual((await unlink(enc.result.fragment)).result.state.i, h.state.i);
  const weighed = await invoke(h.id, h.state.i);
  assert.ok(weighed.ok, JSON.stringify(weighed.error));
  assert.equal(weighed.result.density_basis, 'entered');
  assert.match(weighed.summary, /−?-?10 °C/);
  const kg = 50 * 3.785411784e-3 * corrected.result.density.value;
  assert.ok(Math.abs(weighed.result.weight.value - kg / 0.45359237) < 1e-9);
  // The generic list offers the density to fuel weight too; other tools hand off nothing here.
  const from = byId('aviation.loading.fuel-density-temperature');
  assert.ok(chainTargets(catalog.tools, from, 'density').some((t) => t.id === 'aviation.loading.fuel-weight'));
  assert.equal(fuelHandoff('aviation.loading.fuel-weight', corrected, input), null);
  assert.equal(fuelHandoff('aviation.loading.fuel-density-temperature', corrected, {}), null);
});

test('a predicted tide goes to the datum tool with its datum and the station sheet', async () => {
  // navigation/tides "Tide results feed other tools".
  const invoke = async (id, input) => JSON.parse(await host.invoke(id, JSON.stringify(input)));
  const f = JSON.parse(readFileSync(join(root, 'core/crates/gp-navigation/tests/data/tides/8443970.json'), 'utf8'));
  const input = { constituents: JSON.stringify(f.harcon), datum_sheet: JSON.stringify(f.datums), start: '2026-10-21', days: 1 };
  const predicted = await invoke('navigation.tide.predict', input);
  assert.ok(predicted.ok, JSON.stringify(predicted.error));
  const h = tideHandoff('navigation.tide.predict', predicted, input);
  assert.equal(h.id, 'navigation.tide.datums');
  assert.equal(h.state.i.from, 'MLLW');
  // The link carries the sheet intact, within the link's size limit.
  const enc = await link(h.state);
  assert.ok(enc.ok, JSON.stringify(enc).slice(0, 200));
  assert.deepEqual((await unlink(enc.result.fragment)).result.state.i, h.state.i);
  // The datum tool converts it: Boston's NAVD88 is 5.50 ft above MLLW.
  const converted = await invoke(h.id, { ...h.state.i, to: 'NAVD88' });
  assert.ok(converted.ok, JSON.stringify(converted.error));
  const ft = (q) => (q.unit === 'ft' ? q.value : q.value / 0.3048);
  assert.ok(Math.abs(ft(converted.result.converted) - (predicted.result.high.value - 5.5)) < 1e-6);
  // No datum sheet, no hand-off; the page loads the hand-off code only with a result.
  assert.equal(tideHandoff('navigation.tide.predict', predicted, { ...input, datum_sheet: undefined }), null);
  const app = readFileSync(join(web, 'src/components/ToolApp.svelte'), 'utf8');
  assert.match(app, /import\('\.\.\/lib\/handoff\.mjs'\)/);
  assert.doesNotMatch(app, /from '\.\.\/lib\/handoff\.mjs'/);
});

test('a predicted tide goes to under-keel clearance with its datum', async () => {
  // navigation/tides "Send to clearance": the tool opens with the tide height and datum filled.
  const invoke = async (id, input) => JSON.parse(await host.invoke(id, JSON.stringify(input)));
  const f = JSON.parse(readFileSync(join(root, 'core/crates/gp-navigation/tests/data/tides/8443970.json'), 'utf8'));
  // The transit window: 72 minutes from 14:30 UTC; the lowest height in it is sent.
  const input = { constituents: JSON.stringify(f.harcon), datum_sheet: JSON.stringify(f.datums), start: '2026-10-21T14:30', days: 0.05 };
  const predicted = await invoke('navigation.tide.predict', input);
  assert.ok(predicted.ok, JSON.stringify(predicted.error));
  const low = predicted.result.low.value;
  assert.equal(low, Math.min(...predicted.result.series.map((p) => p.height.value)));
  const h = clearanceHandoff('navigation.tide.predict', predicted, input);
  assert.equal(h.id, 'navigation.vessel.under-keel-clearance');
  assert.deepEqual(h.state.i, { tide: `${low} ft`, datum: 'MLLW' });
  assert.match(h.note, new RegExp(`above MLLW at ${predicted.result.low_time}`));
  const enc = await link(h.state);
  assert.ok(enc.ok);
  assert.deepEqual((await unlink(enc.result.fragment)).result.state.i, h.state.i);
  // The clearance tool takes it as sent and names the datum in its stack.
  const ukc = await invoke(h.id, { ...h.state.i, charted_depth: '40 ft', draft: '33 ft', squat: '1 ft', margin: '3 ft' });
  assert.ok(ukc.ok, JSON.stringify(ukc.error));
  assert.match(ukc.result.stack, /\(m above MLLW, your own squat\)$/);
  assert.ok(Math.abs(ukc.result.clearance.value - (40 + low - 33 - 1 - 3) * 0.3048) < 1e-9);
  // A prediction offers both hand-offs; without a datum sheet, neither.
  assert.deepEqual(navigationHandoff('navigation.tide.predict', predicted, input).map((x) => x.id), ['navigation.tide.datums', 'navigation.vessel.under-keel-clearance']);
  assert.equal(navigationHandoff('navigation.tide.predict', predicted, { ...input, datum_sheet: undefined }), null);
});

test('a conditioned DEM goes on to the flow tools, pits and all out of the way', async () => {
  // raster/hydrology: every flow tool's limitations say to condition first.
  const invoke = async (id, i) => JSON.parse(await host.invoke(id, JSON.stringify(i)));
  const bowl = [
    '100, 100, 100, 100, 100, 100, 100',
    '100, 99, 99, 99, 99, 99, 100',
    '100, 99, 98, 98, 98, 99, 100',
    '100, 99, 98, 95, 98, 99, 100',
    '100, 99, 98, 98, 98, 99, 100',
    '100, 99, 99, 99, 99, 99, 100',
    '100, 100, 100, 100, 100, 100, 100',
  ];
  const input = { elevations: bowl.map((row) => ({ row })), cell_size: '10 m', method: 'fill' };
  const filled = await invoke('raster.hydrology.fill', input);
  assert.ok(filled.ok, JSON.stringify(filled.error));
  const h = hydrologyHandoff('raster.hydrology.fill', filled, input);
  assert.equal(h.id, 'raster.hydrology.flow-accumulation');
  // The grid handed on is the conditioned one, not the one entered.
  assert.notDeepEqual(h.state.i.elevations, input.elevations);
  assert.deepEqual(h.state.i.elevations, filled.result.conditioned.map((r) => ({ row: r.row })));

  // Routed over the conditioned grid, nothing is left with nowhere to go;
  // routed over the one the reader entered, the pit swallows the bowl.
  const routed = await invoke(h.id, h.state.i);
  assert.ok(routed.ok, JSON.stringify(routed.error));
  assert.equal(routed.result.pits, 0, JSON.stringify(routed.result).slice(0, 200));
  // The same grid unconditioned, without the fill tool's own method choice.
  const raw = await invoke('raster.hydrology.flow-accumulation', { elevations: input.elevations, cell_size: input.cell_size });
  assert.equal(raw.result.pits, 1, JSON.stringify(raw.result).slice(0, 200));

  // The link carries the whole grid, within the link's size limit.
  const enc = await link(h.state);
  assert.ok(enc.ok, JSON.stringify(enc).slice(0, 200));
  assert.deepEqual((await unlink(enc.result.fragment)).result.state.i, h.state.i);

  // No cell size, no hand-off; and no other tool offers this one.
  assert.equal(hydrologyHandoff('raster.hydrology.fill', filled, { ...input, cell_size: undefined }), null);
  assert.equal(hydrologyHandoff('raster.hydrology.streams', filled, input), null);
});
