import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { source } from './gr3df97a-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('the committed gr3df97a grids have the pinned digests and IGN\'s extent', () => {
  assert.match(source.url, /^https:\/\/cdn\.proj\.org\/fr_ign_gr3df97a\.tif$/);
  assert.deepEqual(source.outputs.map((o) => o.band), ['x_translation', 'y_translation', 'z_translation']);
  for (const o of source.outputs) {
    const bytes = readFileSync(join(root, o.path));
    assert.equal(bytes.length, o.bytes);
    assert.equal(sha256(bytes), o.sha256);
    const header = bytes.subarray(0, bytes.indexOf(10)).toString();
    // Nodes every 0.1°, 156 by 111: 5.5°W to 10°E and 41°N to 52°N, the
    // extent IGN gives for mainland France with Corsica.
    assert.equal(header, 'VGRID -5.5 41 0.1 0.1 156 111');
    assert.equal(bytes.length, header.length + 1 + 156 * 111 * 4);
  }
});
