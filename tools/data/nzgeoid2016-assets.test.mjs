import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { source } from './nzgeoid2016-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('the committed NZGeoid2016 grid has the pinned digest and the extent PROJ-data gives', () => {
  assert.match(source.url, /^https:\/\/cdn\.proj\.org\/nz_linz_nzgeoid2016\.tif$/);
  const bytes = readFileSync(join(root, source.output.path));
  assert.equal(bytes.length, source.output.bytes);
  assert.equal(sha256(bytes), source.output.sha256);
  const header = bytes.subarray(0, bytes.indexOf(10)).toString();
  // Nodes every arc-minute, 1201 by 2101: 160°E to 180° and 60°S to 25°S.
  // LINZ states the model to 170°W; PROJ-data's file stops at 180°.
  assert.equal(header, 'VGRID 160 -60 0.0166666666666667 0.0166666666666667 1201 2101');
  assert.equal(bytes.length, header.length + 1 + 1201 * 2101 * 4);
  const [, west, south, dlon, dlat] = header.split(' ').map(Number);
  assert.ok(Math.abs(dlon - 1 / 60) < 1e-15 && Math.abs(dlat - 1 / 60) < 1e-15);
  assert.ok(Math.abs(west + 1200 * dlon - 180) < 1e-9, 'east edge 180°');
  assert.ok(Math.abs(south + 2100 * dlat + 25) < 1e-9, 'north edge 25°S');
});
