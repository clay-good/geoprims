// Golden vectors for the three A5 tools, from the pinned a5-js release (the
// TypeScript implementation; the core runs the Rust port). The first five
// points of each file are the ones published under a5-js 0.10.1; rerun
// tools/vectors/supersede.py on each file afterwards so the published lines
// stay and the changed ones are superseded.
//   npm install --prefix /tmp/a5-ref a5-js@1.0.0
//   node tools/vectors/gen_a5_vectors.mjs /tmp/a5-ref/node_modules/a5-js/dist/a5.js core/vectors
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [modulePath, outDir] = process.argv.slice(2);
if (!modulePath || !outDir) throw new Error('usage: gen_a5_vectors.mjs A5_MODULE OUT_DIR');
const a5 = await import(pathToFileURL(modulePath));
const { version } = JSON.parse(readFileSync(join(dirname(modulePath), '..', 'package.json'), 'utf8'));

let state = 0x0a5c0de1;
const random = () => ((state = (1664525 * state + 1013904223) >>> 0) / 2 ** 32);
const points = [
  [-0.1276, 51.5074, 10],
  [-79.982222, 40.446111, 0],
  [179.999, 0.1, 1],
  [-179.999, -0.1, 2],
  [0, 89.999, 5],
  [120, -89.999, 12],
  [151.2093, -33.8688, 20],
  [-74.006, 40.7128, 29],
  [2.3522, 48.8566, 30],
  [139.6917, 35.6895, 8],
  [-43.1729, -22.9068, 14],
  [37.6173, 55.7558, 3],
];
while (points.length < 26) points.push([-180 + 360 * random(), -89.9 + 179.8 * random(), Math.floor(random() * 30)]);

const hex = (c) => a5.u64ToHex(c).padStart(16, '0');
const deg = { abs: 1e-9 };
const out = { 'lon-lat-to-cell': [], 'cell-boundary': [], hierarchy: [] };
const src = (fns) => `a5-js ${fns}`;
for (const [lon, lat, requested] of points) {
  const cell = a5.lonLatToCell([lon, lat], requested);
  const res = a5.getResolution(cell);
  const [clon, clat] = a5.cellToLonLat(cell);
  const area = a5.cellArea(res) / 1e6;
  out['lon-lat-to-cell'].push({
    input: { lat, lon, resolution: requested },
    expect: { ok: true, 'result.cell': hex(cell), 'result.center_lat.value': clat, 'result.center_lon.value': clon, 'result.area.value': area },
    source: src('lonLatToCell/cellToLonLat/cellArea'),
    tolerance: { 'result.center_lat.value': deg, 'result.center_lon.value': deg, 'result.area.value': { rel: 1e-13 } },
  });
  const ring = a5.cellToBoundary(cell, { closedRing: true });
  out['cell-boundary'].push({
    input: { cell: hex(cell) },
    expect: {
      ok: true, 'result.cell': hex(cell), 'result.resolution': res, 'result.lat.value': clat, 'result.lon.value': clon, 'result.area.value': area,
      'result.boundary.0.lat': ring[0][1], 'result.boundary.0.lon': ring[0][0],
    },
    source: src('cellToBoundary/cellToLonLat/cellArea'),
    tolerance: { 'result.resolution': { abs: 0 }, 'result.lat.value': deg, 'result.lon.value': deg, 'result.area.value': { rel: 1e-13 }, 'result.boundary.0.lat': deg, 'result.boundary.0.lon': deg },
  });
  if (res < 30) {
    const children = [...a5.cellToChildren(cell)].map(hex);
    out.hierarchy.push({
      input: { cell: hex(cell) },
      expect: { ok: true, 'result.resolution': res, 'result.parent': hex(a5.cellToParent(cell)), 'result.children.0.cell': children[0], [`result.children.${children.length - 1}.cell`]: children[children.length - 1] },
      source: src('getResolution/cellToParent/cellToChildren'),
      tolerance: { 'result.resolution': { abs: 0 } },
    });
  }
}
for (const [name, vs] of Object.entries(out)) {
  const lines = vs.map((v, i) => JSON.stringify({ id: `v${String(i + 1).padStart(3, '0')}`, input: v.input, expect: v.expect, source: v.source, sourceVersion: version, tolerance: v.tolerance }));
  writeFileSync(join(outDir, `indexing.a5.${name}.jsonl`), `${lines.join('\n')}\n`);
  console.log(name, lines.length);
}
