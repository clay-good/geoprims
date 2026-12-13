#!/usr/bin/env node
// Packs South Africa's SAGEOID2010 hybrid geoid into the vertical-grid
// package the core reads (gp_geo::vgrid).
// Usage: node tools/data/sageoid2010-assets.mjs <source-directory>
//
// The source is PROJ-data's za_cdngi_sageoid2010.tif, CD:NGI's
// SAGEOID2010.dat converted to a GeoTIFF under CC BY 4.0, pinned below.
// CD:NGI distributes the original from an FTP server at TrigNet, which
// browsers no longer open, so PROJ-data's copy is the one fetched; its digest
// is PROJ-data's. The package keeps the float32 values the file holds.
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
  name: 'za_cdngi_sageoid2010.tif',
  url: 'https://cdn.proj.org/za_cdngi_sageoid2010.tif',
  bytes: 302096,
  sha256: '3e13e63b3c4b8f09792898bfaf6f8510f9a590d3af366f8eec169d2acbc59a1e',
  output: { path: 'assets/data/sageoid2010/2010/sageoid2010.grid', bytes: 512127, sha256: 'cf2b0f10f8c84c562fb4d70ea8f96628a5de371fb8349b62cc03d137151478af' },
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
  check(output, source.output, 'SAGEOID2010 grid package');
  const out = join(root, source.output.path);
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, output);
  return output;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.argv.length !== 3) throw new Error('usage: sageoid2010-assets.mjs <source-directory>');
  const out = build(process.argv[2]);
  console.log(`SAGEOID2010 grid: ${out.length} bytes, sha256 ${sha256(out)}`);
}
