#!/usr/bin/env node
// Packs IGN's gr3df97a, the grid of geocentric translations from NTF to
// RGF93, into three vertical-grid packages the core reads (gp_geo::vgrid):
// the X, Y and Z translations in metres, one file each.
// Usage: node tools/data/gr3df97a-assets.mjs <source-directory>
//
// The source is PROJ-data's fr_ign_gr3df97a.tif, IGN's gr3df97a.txt converted
// to a GeoTIFF under the Licence Ouverte, pinned below. PROJ-data's copy is the
// one fetched because it is the very file PROJ applies, and PROJ is this
// tool's differential oracle. The packages keep the float32 values the file
// holds.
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
  name: 'fr_ign_gr3df97a.tif',
  url: 'https://cdn.proj.org/fr_ign_gr3df97a.tif',
  bytes: 99782,
  sha256: '63a13d7a38f9e0fc1edcbff8fc2248cc4e1a80a8df5fe3b43a0c11a6393c5544',
  outputs: [
    { band: 'x_translation', path: 'assets/data/gr3df97a/1997/tx.grid', bytes: 69294, sha256: '9a509173c7122ede67ef8378653b4016a1628145fd068ca06ba2d5c8a4d3ebaa' },
    { band: 'y_translation', path: 'assets/data/gr3df97a/1997/ty.grid', bytes: 69294, sha256: '09bded7f223db42052080961c4e2754a87fc38ff6aafb82dd5b20f29e768f887' },
    { band: 'z_translation', path: 'assets/data/gr3df97a/1997/tz.grid', bytes: 69294, sha256: '548202ba35f1d9c2b80f559b05dbb6c60cb66821054c88555f7d62ff47696eec' },
  ],
};

function check(bytes, expected, label) {
  if (bytes.length !== expected.bytes) throw new Error(`${label}: ${bytes.length} bytes, expected ${expected.bytes}`);
  const digest = sha256(bytes);
  if (digest !== expected.sha256) throw new Error(`${label}: sha256 ${digest}, expected ${expected.sha256}`);
}

export function build(sourceDirectory) {
  const path = join(sourceDirectory, source.name);
  check(readFileSync(path), source, source.name);
  const g = readGeoTiff(path, source.outputs.map((o) => o.band));
  return source.outputs.map((o, k) => {
    const output = packVgrid({ ...g, at: (row, col) => [g.at(row, col)[k]] });
    check(output, o, `gr3df97a ${o.band} package`);
    const out = join(root, o.path);
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, output);
    return output;
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: gr3df97a-assets.mjs <source-directory>');
  for (const [k, out] of build(process.argv[2]).entries()) {
    console.log(`gr3df97a ${source.outputs[k].band}: ${out.length} bytes, sha256 ${sha256(out)}`);
  }
}
