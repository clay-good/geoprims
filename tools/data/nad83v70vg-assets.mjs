#!/usr/bin/env node
// Packs NRCan's Canadian velocity grid v7 (NAD83v70VG), the north, east and
// up velocities of NAD83(CSRS) in millimetres per year, into three
// vertical-grid packages the core reads (gp_geo::vgrid), one per component.
// Usage: node tools/data/nad83v70vg-assets.mjs <source-directory>
//
// The source is PROJ-data's ca_nrc_NAD83v70VG.tif, NRCan's NAD83v70VG.gvb
// converted to a GeoTIFF under the Open Government Licence - Canada, pinned
// below. PROJ-data's copy is the one fetched because it is the very file PROJ
// applies, and PROJ is this tool's differential oracle. The packages keep the
// float32 values the file holds; the three accuracy bands are left out.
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
  name: 'ca_nrc_NAD83v70VG.tif',
  url: 'https://cdn.proj.org/ca_nrc_NAD83v70VG.tif',
  bytes: 1110006,
  sha256: 'bfa4f958bd8ff287736fd2595bb524d874de88e6fa0670846abdb8394ab7587b',
  outputs: [
    { band: 'east_velocity', path: 'assets/data/nad83v70vg/7.0/ve.grid', bytes: 289604, sha256: '57b8b6b34e84d20c3456451d8bbb4e1d1f729d5f649ecb9253f5c08246ba8699' },
    { band: 'north_velocity', path: 'assets/data/nad83v70vg/7.0/vn.grid', bytes: 289604, sha256: '8d1e6517298e5020dd6767091998d59546072c4193a874627f1f37ee0ca66f4c' },
    { band: 'up_velocity', path: 'assets/data/nad83v70vg/7.0/vu.grid', bytes: 289604, sha256: '0ca6ba78eb1d5ba3f24f57d1307e6d3a75e9d77b44a88ce52e2b426c9d3a59c3' },
  ],
};

function check(bytes, expected, label) {
  if (bytes.length !== expected.bytes) throw new Error(`${label}: ${bytes.length} bytes, expected ${expected.bytes}`);
  const digest = sha256(bytes);
  if (digest !== expected.sha256) throw new Error(`${label}: sha256 ${digest}, expected ${expected.sha256}`);
}

/** The three packages, unchecked. */
export function pack(sourceDirectory) {
  const path = join(sourceDirectory, source.name);
  check(readFileSync(path), source, source.name);
  const g = readGeoTiff(path, source.outputs.map((o) => o.band));
  return source.outputs.map((o, k) => packVgrid({ ...g, at: (row, col) => [g.at(row, col)[k]] }));
}

export function build(sourceDirectory) {
  return pack(sourceDirectory).map((output, k) => {
    const o = source.outputs[k];
    check(output, o, `NAD83v70VG ${o.band} package`);
    const out = join(root, o.path);
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, output);
    return output;
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: nad83v70vg-assets.mjs <source-directory>');
  for (const [k, out] of build(process.argv[2]).entries()) {
    console.log(`NAD83v70VG ${source.outputs[k].band}: ${out.length} bytes, sha256 ${sha256(out)}`);
  }
}
