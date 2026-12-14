import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { source } from './nad83v70vg-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('the committed NAD83v70VG grids have the pinned digests and NRCan\'s extent', () => {
  assert.match(source.url, /^https:\/\/cdn\.proj\.org\/ca_nrc_NAD83v70VG\.tif$/);
  assert.deepEqual(source.outputs.map((o) => o.band), ['east_velocity', 'north_velocity', 'up_velocity']);
  for (const o of source.outputs) {
    const bytes = readFileSync(join(root, o.path));
    assert.equal(bytes.length, o.bytes);
    assert.equal(sha256(bytes), o.sha256);
    const header = bytes.subarray(0, bytes.indexOf(10)).toString();
    // Nodes every 0.25°, 409 by 177: 142°W to 40°W and 41°N to 85°N.
    assert.equal(header, 'VGRID -142 41 0.25 0.25 409 177');
    assert.equal(bytes.length, header.length + 1 + 409 * 177 * 4);
  }
});
