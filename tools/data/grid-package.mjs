#!/usr/bin/env node
// Reads the Geodetic TIFF Grids the issuers and PROJ-data publish and packs
// them into the two grid packages the core reads: `HGRID`/`HGRIDS`
// (gp_geo::hgrid), latitude and longitude offsets in arcseconds, and `VGRID`
// (gp_geo::vgrid), one value in metres. Nothing is resampled or rounded: the
// nodes keep the float32 values the issuer published.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** A GeoTIFF's header and node values, by GDAL. `path` may be a
 * `GTIFF_DIR:<page>:<file>` page of a multi-grid file. `bands` names the
 * bands to read, in order, and they must be the file's own names. */
export function readGeoTiff(path, bands, { unscale = false, nodata } = {}) {
  const info = JSON.parse(execFileSync('gdalinfo', ['-json', path], { encoding: 'utf8' }));
  const [x0, dx, , y0, , dy] = info.geoTransform;
  const [cols, rows] = info.size;
  const names = info.bands.map((b) => b.description);
  for (const [i, want] of bands.entries()) {
    if (names[i] !== want) throw new Error(`${path}: band ${i + 1} is ${names[i]}, expected ${want}`);
  }
  if (info.metadata?.['']?.AREA_OR_POINT !== 'Point') throw new Error(`${path}: not a pixel-is-point grid`);
  const lon = info.bands[bands.indexOf('longitude_offset')];
  if (lon && lon.metadata?.['']?.positive_value !== 'east') throw new Error(`${path}: longitude offsets are not east positive`);
  // GDAL always reports the geotransform at the outer corner of the corner
  // pixel, shifting a pixel-is-point file's origin by half a cell to do so,
  // so the nodes are always half a cell in from it.
  const half = 0.5;
  const dir = mkdtempSync(join(tmpdir(), 'grid-'));
  const args = ['-q', '-of', 'ENVI'];
  for (let b = 1; b <= bands.length; b++) args.push('-b', String(b));
  // A file that stores integers with a scale (NRCan's CGG2013a holds
  // millimetres as Int32) is read as GDAL applies the scale, into float32,
  // which is what PROJ reads it as too.
  if (unscale) args.push('-ot', 'Float32', '-unscale');
  execFileSync('gdal_translate', [...args, path, join(dir, 'g.bin')]);
  const raw = readFileSync(join(dir, 'g.bin'));
  if (raw.length !== cols * rows * bands.length * 4) throw new Error(`${path}: unexpected raw size`);
  const band = (b, r, c) => raw.readFloatLE(((b * rows) + r) * cols * 4 + c * 4);
  return {
    west: x0 + half * dx,
    north: y0 + half * dy,
    dlon: dx,
    dlat: -dy,
    cols,
    rows,
    // Row 0 of the TIFF is the north row. A node holding the file's no-data
    // value is NaN in the package, which gp_geo::vgrid leaves out.
    at: (northRow, col) => bands.map((_, b) => {
      const v = band(b, northRow, col);
      return v === nodata ? NaN : v;
    }),
  };
}

/** A grid's header line, in degrees at the nodes, south-west corner first.
 *
 * The spacing goes in at full precision, the shortest string that reads back
 * as the same float, because a spacing that is not a round decimal -- 30
 * arcseconds, 10 arcminutes -- multiplies by the node count: rounded to nine
 * decimals, CHENyx06's spacing moves the offsets it interpolates by up to
 * 1.1 um, and this leaves 4 pm -- the spacing is GDAL's printed geotransform,
 * which rounds to about fifteen significant digits. The two corners are rounded to twelve
 * decimals instead, because the south corner is computed from the others and
 * would otherwise carry that arithmetic's float noise into the header; at
 * these sizes twelve decimals is under a nanometre. */
function header(kind, g) {
  const south = g.north - (g.rows - 1) * g.dlat;
  const corner = (v) => v.toFixed(12).replace(/0+$/, '').replace(/\.$/, '');
  return Buffer.from(
    `${kind} ${corner(g.west)} ${corner(south)} ${g.dlon} ${g.dlat} ${g.cols} ${g.rows}\n`,
  );
}

/** Node values south row first and west to east, `values` floats per node. */
function body(g, values) {
  const out = Buffer.alloc(g.cols * g.rows * values * 4);
  let i = 0;
  for (let row = g.rows - 1; row >= 0; row--) {
    for (let col = 0; col < g.cols; col++) {
      const v = g.at(row, col);
      for (let k = 0; k < values; k++) {
        out.writeFloatLE(v[k], i);
        i += 4;
      }
    }
  }
  return out;
}

/** One horizontal-offset grid: latitude and longitude offsets in arcseconds. */
export function packHgrid(g) {
  return Buffer.concat([header('HGRID', g), body(g, 2)]);
}

/** Several horizontal-offset grids in one package, coarsest first. */
export function packHgrids(grids) {
  return Buffer.concat([
    Buffer.from(`HGRIDS ${grids.length}\n`),
    ...grids.map((g) => packHgrid(g)),
  ]);
}

/** One vertical grid: a single value in metres at each node. */
export function packVgrid(g) {
  return Buffer.concat([header('VGRID', g), body(g, 1)]);
}

const degreeName = (value, positive, negative, width) =>
  `${value < 0 ? negative : positive}${String(Math.abs(value)).padStart(width, '0')}`;

/** A tile's file name from its south-west corner, like `s30e150.grid`. */
export const tileName = (south, west) => `${degreeName(south, 'n', 's', 2)}${degreeName(west, 'e', 'w', 3)}.grid`;

/** One vertical grid cut into whole-degree tiles, `degrees` on a side and
 * aligned to multiples of it, so a point's tile follows from its position
 * alone. Each tile holds every node of the grid that encloses its square and
 * one more all round, so neighbours overlap and a point reads the same four nodes
 * whichever tile it is read from: the tiles answer exactly as the whole grid
 * does. `keep(south, west)` drops tiles outside the area served, and a tile
 * whose nodes are all no-data is dropped, since it has nothing to answer. */
export function packVgridTiles(g, degrees, keep = () => true) {
  const near = (x) => (Math.abs(x - Math.round(x)) < 1e-6 ? Math.round(x) : x);
  const south = g.north - (g.rows - 1) * g.dlat;
  const east = g.west + (g.cols - 1) * g.dlon;
  const tiles = [];
  for (let s = Math.floor(south / degrees) * degrees; s < g.north; s += degrees) {
    for (let w = Math.floor(g.west / degrees) * degrees; w < east; w += degrees) {
      if (!keep(s, w)) continue;
      // Node indexes, from the south and from the west, of the nodes that
      // enclose the square and one more on each side, clipped to the grid.
      // The extra node keeps a point on a whole-degree edge inside the tile
      // even where the file's spacing is not exact: AUSGeoid2020's is
      // 0.0166666666666657°, which puts its node for 30°S at -29.999999999999.
      let r0 = Math.max(0, Math.floor(near((s - south) / g.dlat)) - 1);
      let r1 = Math.min(g.rows - 1, Math.ceil(near((s + degrees - south) / g.dlat)) + 1);
      let c0 = Math.max(0, Math.floor(near((w - g.west) / g.dlon)) - 1);
      let c1 = Math.min(g.cols - 1, Math.ceil(near((w + degrees - g.west) / g.dlon)) + 1);
      if (r1 <= r0) r0 = r1 - 1;
      if (c1 <= c0) c0 = c1 - 1;
      const tile = {
        west: g.west + c0 * g.dlon,
        north: south + r1 * g.dlat,
        dlon: g.dlon,
        dlat: g.dlat,
        cols: c1 - c0 + 1,
        rows: r1 - r0 + 1,
        at: (northRow, col) => g.at(g.rows - 1 - r1 + northRow, c0 + col),
      };
      const bytes = packVgrid(tile);
      const start = bytes.byteOffset + bytes.indexOf(10) + 1;
      const values = new Float32Array(bytes.buffer.slice(start, bytes.byteOffset + bytes.length));
      if (values.every(Number.isNaN)) continue;
      tiles.push({ name: tileName(s, w), south: s, west: w, bytes });
    }
  }
  return tiles;
}
