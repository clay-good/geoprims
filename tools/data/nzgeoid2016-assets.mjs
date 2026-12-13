#!/usr/bin/env node
// Packs LINZ's NZGeoid2016 quasigeoid into the vertical-grid package the
// core reads (gp_geo::vgrid).
// Usage: node tools/data/nzgeoid2016-assets.mjs <source-directory>
//
// The source is PROJ-data's nz_linz_nzgeoid2016.tif, LINZ's nzgeoid2016.gtx
// converted to a GeoTIFF under CC BY 4.0, pinned below. It stops at 180°,
// although LINZ states the model's coverage to 170°W, so the Chatham Islands
// are not in it. PROJ-data's copy is the one
// fetched because it is the very file PROJ applies, and PROJ is this tool's
// differential oracle; its digest is PROJ-data's. The package keeps the
// float32 values the file holds.
//
// The package format and the GeoTIFF reading are in grid-package.mjs.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { packVgrid, readGeoTiff } from './grid-package.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

export const source = {
  name: 'nz_linz_nzgeoid2016.tif',
  url: 'https://cdn.proj.org/nz_linz_nzgeoid2016.tif',
  bytes: 5232082,
  sha256: 'b986261d778e30b52b7d9ae24280c704c280c13bb02e51f3dca65fa862d1f027',
  output: { path: 'assets/data/nzgeoid2016/2016/nzgeoid2016.grid', bytes: 10093266, sha256: 'c87cee971d86427fb3b9c010b141d5bb357e920dfcece8c493dfa355966ed213' },
};

function check(bytes, expected, label) {
  if (bytes.length !== expected.bytes) throw new Error(`${label}: ${bytes.length} bytes, expected ${expected.bytes}`);
  const digest = sha256(bytes);
  if (digest !== expected.sha256) throw new Error(`${label}: sha256 ${digest}, expected ${expected.sha256}`);
}

export function build(sourceDirectory) {
  const path = join(sourceDirectory, source.name);
  check(readFileSync(path), source, source.name);
  const output = packVgrid(readGeoTiff(path, ['geoid_undulation']));
  check(output, source.output, 'NZGeoid2016 grid package');
  const out = join(root, source.output.path);
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, output);
  return output;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: nzgeoid2016-assets.mjs <source-directory>');
  const out = build(process.argv[2]);
  console.log(`NZGeoid2016 grid: ${out.length} bytes, sha256 ${sha256(out)}`);
}
