#!/usr/bin/env node
// Packs the two national height grids too large to ship whole -- NRCan's
// CGG2013a for Canada and Geoscience Australia's AUSGeoid2020 -- into
// whole-degree tiles of the vertical-grid package the core reads
// (gp_geo::vgrid), and writes each tile's digest into assets/registry.json.
// Usage: node tools/data/height-tiles-assets.mjs <source-directory> [cgg2013a|ausgeoid2020]
//
// Whole, as float32, the grids are 46 MB and 62 MB, over Cloudflare's 25 MiB
// cap on one served file (add-international-grids, design IG1: the large
// grids are tiled). Each tile is about 1.4 MB: CGG2013a's 2' nodes in 20°
// tiles, AUSGeoid2020's 1' nodes in 10° tiles, so a lookup fetches one tile
// and reveals nothing finer than that square. CGG2013a covers 10°N to 90°N and
// 170°W to 10°W; only the tiles that meet EPSG's area of use for it (Canada,
// onshore and offshore, 38.21°N to 86.46°N and 141.01°W to 40.73°W) are kept.
// AUSGeoid2020 has values only on and near land, since AHD is an onshore
// datum; its offshore nodes are no-data, kept as NaN, and a tile with no value
// at all is dropped.
//
// The sources are PROJ-data's GeoTIFF conversions of the issuers' files,
// pinned below: they are the very grids PROJ applies, and PROJ is these
// tools' differential oracle. Nothing is resampled; every node keeps the
// float32 value PROJ reads. The tiling is in grid-package.mjs.
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { packVgridTiles, readGeoTiff } from './grid-package.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

export const sources = {
  cgg2013a: {
    name: 'ca_nrc_CGG2013an83.tif',
    url: 'https://cdn.proj.org/ca_nrc_CGG2013an83.tif',
    bytes: 11031336,
    sha256: 'a129e9e9b023bb5c7133b3a91e41f1d528892fc28e99dcecb251cd71292968cb',
    version: '2013a',
    degrees: 20,
    // NRCan stores millimetres as Int32 with a 0.001 scale.
    read: { unscale: true },
    // EPSG 9247's area of use.
    keep: (s, w, d) => s + d > 38.21 && s < 86.46 && w + d > -141.01 && w < -40.73,
  },
  ausgeoid2020: {
    name: 'au_ga_AUSGeoid2020_20180201.tif',
    url: 'https://cdn.proj.org/au_ga_AUSGeoid2020_20180201.tif',
    bytes: 5839686,
    sha256: '1eb8bc33f6bf27e6f16d277ad4f38d92ffaec33a7e6e355b6f840a7ab79998af',
    version: '20180201',
    degrees: 10,
    read: { nodata: -32768 },
    keep: () => true,
  },
};

export const directory = (id) => join(root, 'assets/data', id, sources[id].version);

export function build(sourceDirectory, id) {
  const src = sources[id];
  const path = join(sourceDirectory, src.name);
  const bytes = readFileSync(path);
  if (bytes.length !== src.bytes || sha256(bytes) !== src.sha256) {
    throw new Error(`${src.name}: ${bytes.length} bytes, sha256 ${sha256(bytes)}; expected ${src.bytes}, ${src.sha256}`);
  }
  const grid = readGeoTiff(path, ['geoid_undulation'], src.read);
  const tiles = packVgridTiles(grid, src.degrees, (s, w) => src.keep(s, w, src.degrees));
  const out = directory(id);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  for (const t of tiles) writeFileSync(join(out, t.name), t.bytes);
  // The registry pins every tile; its other fields are written by hand.
  const registryPath = join(root, 'assets/registry.json');
  const registry = JSON.parse(readFileSync(registryPath, 'utf8'));
  const entry = registry.assets.find((a) => a.id === id && a.version === src.version);
  if (!entry) throw new Error(`assets/registry.json has no ${id}@${src.version} entry`);
  entry.files = Object.fromEntries(tiles.map((t) => [t.name, { sha256: sha256(t.bytes), bytes: t.bytes.length }]));
  writeFileSync(registryPath, `${JSON.stringify(registry, null, 2)}\n`);
  return tiles;
}

/** The tile names committed for an asset, sorted. */
export const committed = (id) => readdirSync(directory(id)).filter((f) => f.endsWith('.grid')).sort();

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [sourceDirectory, only] = process.argv.slice(2);
  if (!sourceDirectory) throw new Error('usage: height-tiles-assets.mjs <source-directory> [cgg2013a|ausgeoid2020]');
  for (const id of only ? [only] : Object.keys(sources)) {
    const tiles = build(sourceDirectory, id);
    const total = tiles.reduce((n, t) => n + t.bytes.length, 0);
    const largest = Math.max(...tiles.map((t) => t.bytes.length));
    console.log(`${id}: ${tiles.length} tiles, ${total} bytes, largest ${largest}`);
    console.log(`  ${tiles.map((t) => t.name.replace('.grid', '')).join(' ')}`);
  }
}
