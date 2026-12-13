#!/usr/bin/env node
// Packs IGN's RAF20 conversion surface for mainland France into the
// vertical-grid package the core reads (gp_geo::vgrid).
// Usage: node tools/data/raf20-assets.mjs <source-directory>
//
// The source is PROJ-data's fr_ign_RAF20.tif, IGN's RAF20.tac converted to a
// GeoTIFF under the Licence Ouverte, pinned below. PROJ-data's copy is the one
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
  name: 'fr_ign_RAF20.tif',
  url: 'https://cdn.proj.org/fr_ign_RAF20.tif',
  bytes: 342920,
  sha256: 'dc0cc2a38f0ea1029fe72cca3b5b7ed6dfe7e1db2a8d8482b7326ce3d6f25605',
  output: { path: 'assets/data/raf20/2020/raf20.grid', bytes: 641648, sha256: '21f650c04fe031f795e476201e944e910daa5dba6c3c0bc725672f60326c65d1' },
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
  check(output, source.output, 'RAF20 grid package');
  const out = join(root, source.output.path);
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, output);
  return output;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: raf20-assets.mjs <source-directory>');
  const out = build(process.argv[2]);
  console.log(`RAF20 grid: ${out.length} bytes, sha256 ${sha256(out)}`);
}
