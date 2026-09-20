// Tool display choices are declared in one place and accepted by the core.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const prefs = await import('../src/lib/prefs.js');

test('every profile id is one the core accepts', async () => {
  const { nodeHost } = await import('../../../packages/runtime/src/node.mjs');
  const host = nodeHost(new URL('../../../dist/wasm', import.meta.url).pathname);
  for (const [id] of prefs.PROFILES.filter(([p]) => p)) {
    const r = JSON.parse(await host.invoke('navigation.geodesic.inverse', JSON.stringify({ lat1: 40, lon1: -74, lat2: 51, lon2: 0, options: { profile: id } })));
    assert.ok(r.ok, `${id}: ${r.error?.message}`);
  }
  const r = JSON.parse(await host.invoke('navigation.geodesic.inverse', JSON.stringify({ lat1: 40, lon1: -74, lat2: 51, lon2: 0, options: { profile: 'aviation' } })));
  assert.equal(r.result.distance.unit, 'NM', 'aviation shows distance in NM');
});
