import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { source } from './sageoid2010-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

test('the committed SAGEOID2010 grid has the pinned digest and CD:NGI\'s extent', () => {
  assert.match(source.url, /^https:\/\/cdn\.proj\.org\/za_cdngi_sageoid2010\.tif$/);
  const bytes = readFileSync(join(root, source.output.path));
  assert.equal(bytes.length, source.output.bytes);
  assert.equal(sha256(bytes), source.output.sha256);
  const header = bytes.subarray(0, bytes.indexOf(10)).toString();
  // Nodes every 2.5 arcminutes, 409 by 313: the region Chandler and Merry
  // (PositionIT, June 2010) give for the file, 16°E to 33°E and 35°S to 22°S.
  assert.equal(header, 'VGRID 16 -35 0.0416666666666667 0.0416666666666667 409 313');
  assert.equal(bytes.length, header.length + 1 + 409 * 313 * 4);
  const [, west, south, dlon, dlat] = header.split(' ').map(Number);
  assert.ok(Math.abs(dlon - 1 / 24) < 1e-15 && Math.abs(dlat - 1 / 24) < 1e-15);
  assert.ok(Math.abs(west + 408 * dlon - 33) < 1e-9, 'east edge 33°E');
  assert.ok(Math.abs(south + 312 * dlat + 22) < 1e-9, 'north edge 22°S');
});
