import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { source } from './raf20-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('the committed RAF20 grid has the pinned digest and IGN\'s extent', () => {
  assert.match(source.url, /^https:\/\/cdn\.proj\.org\/fr_ign_RAF20\.tif$/);
  const bytes = readFileSync(join(root, source.output.path));
  assert.equal(bytes.length, source.output.bytes);
  assert.equal(sha256(bytes), source.output.sha256);
  const header = bytes.subarray(0, bytes.indexOf(10)).toString();
  // Nodes every 2' of longitude and 1.5' of latitude, 421 by 381: the extent
  // the model's ISG entry gives, 5.5°W to 8.5°E and 42°N to 51.5°N. The
  // longitude spacing is the file's own, 0.0333333333333, which is 1/30 to
  // thirteen digits; across the 420 cells that is 1.4e-11 degrees.
  assert.equal(header, 'VGRID -5.5 42 0.0333333333333 0.025 421 381');
  assert.equal(bytes.length, header.length + 1 + 421 * 381 * 4);
  const [, west, south, dlon, dlat] = header.split(' ').map(Number);
  assert.ok(Math.abs(dlon - 1 / 30) < 1e-13 && dlat === 0.025);
  assert.ok(Math.abs(west + 420 * dlon - 8.5) < 1e-9, 'east edge 8.5°E');
  assert.ok(Math.abs(south + 380 * dlat - 51.5) < 1e-9, 'north edge 51.5°N');
});
