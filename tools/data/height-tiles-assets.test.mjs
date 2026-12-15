import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { committed, directory, sources } from './height-tiles-assets.mjs';

const root = new URL('../..', import.meta.url).pathname;
const registry = JSON.parse(readFileSync(join(root, 'assets/registry.json'), 'utf8'));
const header = (id, name) => {
  const bytes = readFileSync(join(directory(id), name));
  return { bytes, text: bytes.subarray(0, bytes.indexOf(10)).toString() };
};

test('every committed tile is pinned in the registry and far under the 25 MiB cap', () => {
  for (const id of Object.keys(sources)) {
    assert.match(sources[id].url, /^https:\/\/cdn\.proj\.org\/[a-z]{2}_[a-z]+_[A-Za-z0-9_]+\.tif$/);
    const entry = registry.assets.find((a) => a.id === id && a.version === sources[id].version);
    assert.ok(entry, `${id} is registered`);
    assert.deepEqual(Object.keys(entry.files).sort(), committed(id), `${id}: registry and committed tiles`);
    for (const name of committed(id)) {
      const { bytes, text } = header(id, name);
      assert.equal(bytes.length, entry.files[name].bytes);
      assert.ok(bytes.length < 2_000_000, `${id}/${name} is ${bytes.length} bytes`);
      const [, , , , , cols, rows] = text.split(' ').map(Number);
      assert.equal(bytes.length, text.length + 1 + cols * rows * 4, `${id}/${name} body`);
    }
  }
});

test('CGG2013a tiles are 20° squares of 2-minute nodes, half a cell in from whole degrees, with one node more all round', () => {
  assert.equal(committed('cgg2013a').length, 24);
  // 40°N to 60°N and 80°W to 60°W: the nodes enclosing it are 39°59'N and
  // 80°1'W, and one more each way.
  assert.equal(header('cgg2013a', 'n40w080.grid').text, 'VGRID -80.05 39.95 0.0333333333333333 0.0333333333333333 604 604');
  // The top row stops at the grid's last node, 89°59'N.
  assert.equal(header('cgg2013a', 'n80w160.grid').text, 'VGRID -160.05 79.95 0.0333333333333333 0.0333333333333333 604 302');
  const [, west, south, step, , cols, rows] = header('cgg2013a', 'n80w160.grid').text.split(' ').map(Number);
  assert.ok(Math.abs(south + (rows - 1) * step - (90 - 1 / 60)) < 1e-9, 'north node 89°59′N');
  assert.ok(west < -160 && west + (cols - 1) * step > -140);
});

test('AUSGeoid2020 tiles are 10° squares of 1-minute nodes; offshore is NaN and empty squares have no tile', () => {
  assert.equal(committed('ausgeoid2020').length, 19);
  // The west tile starts at the grid's own west edge, 93°E.
  assert.equal(header('ausgeoid2020', 's20e090.grid').text, 'VGRID 93 -20.016666666666 0.0166666666666657 0.0166666666666657 422 603');
  // The Tasman Sea (30°S to 20°S, 160°E to 170°E) has no value, so no tile.
  assert.ok(!committed('ausgeoid2020').includes('s30e160.grid'));
  const { bytes, text } = header('ausgeoid2020', 's40e150.grid');
  const values = new Float32Array(bytes.buffer.slice(bytes.byteOffset + text.length + 1, bytes.byteOffset + bytes.length));
  const nan = values.filter(Number.isNaN).length;
  assert.ok(nan > 0 && nan < values.length, 'a coastal tile holds both land values and offshore NaN');
  assert.ok(values.every((v) => Number.isNaN(v) || (v > -41.42 && v < 75.15)), 'no stray no-data value');
});
