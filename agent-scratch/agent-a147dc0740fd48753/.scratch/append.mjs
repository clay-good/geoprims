// Append-only: adds regression vectors for the geodesy/indexing/navigation fixes.
// Each expectation is written by hand; the run only confirms the new code meets it.
import { readFileSync, appendFileSync } from "fs";
import { nodeHost } from "../packages/runtime/src/node.mjs";
const h = nodeHost("./dist/wasm");
const SRC = "Regression for a reported defect (2026-09-23 fix-geodesy-indexing)";
const VER = "core 0.1.0";
const add = [
  ["geodesy.spcs.spcs83-forward", { lat: 40.446111, lon: -79.982222, zone: "3702" },
    { ok: true, "display.epsg": "32129", "meta.warnings.0.code": "LEGACY_UNIT" },
    "The EPSG code is an identifier and shows without digit grouping (was 32,129)."],
  ["geodesy.spcs.spcs83-forward", { lat: 36.5, lon: -82.9699, zone: "1601", unit: "ftUS" },
    { ok: true, "meta.warnings.0.code": "LEGACY_UNIT", "meta.warnings.1.code": "OUTSIDE_ZONE_EXTENT" },
    "LEGACY_UNIT appears once per result, not once per US-survey-foot output (was twice, so warnings.1 was a second LEGACY_UNIT)."],
  ["geodesy.magnetic.declination", { lat: 40, lon: -105, date: "2026-09-17" },
    { ok: true, "display.decimal_year": "2026.71" },
    "The decimal year shows without digit grouping (was 2,026.71)."],
  ["navigation.geodesic.inverse", { lat1: 40, lon1: -105, lat2: 40.0000077364, lon2: -105 },
    { ok: true, "display.distance": "0.000859 km", summary: "The shortest distance is 0.000859 km, leaving on a course of 0° and arriving on 0°." },
    "A 0.859 m distance keeps three significant digits (was 0.001 km)."],
  ["navigation.rhumb.inverse", { lat1: 40, lon1: -105, lat2: 40.0000077364, lon2: -105 },
    { ok: true, "display.distance": "0.000859 km", "display.extra_distance": "0 km" },
    "A short rhumb distance keeps three significant digits; the rhumb-minus-geodesic difference stays at millimeter decimals."],
  ["geodesy.geoid.geoid-height", { lat: 40, lon: -105 },
    { ok: true, summary: "The geoid is 17.21 m below the ellipsoid here." },
    "A negative geoid height reads as below the ellipsoid (was -17.21 m above)."],
  ["geodesy.height.convert", { lat: 40, lon: -105, height: "100 m" },
    { ok: true, summary: "The converted height is 117.21 m. The geoid is 17.21 m below the ellipsoid here." },
    "A negative geoid height reads as below the ellipsoid (was -17.21 m above)."],
  ["geodesy.height.convert", { lat: -33.8688, lon: 151.2093, height: "120 m", terrain: "250 m" },
    { ok: true, "meta.warnings.*.code": "BELOW_TERRAIN", summary: "The converted height is 97.539 m. The geoid is 22.461 m above the ellipsoid here. That is 152.461 m below the ground." },
    "A negative height above ground reads as below the ground (was -152.461 m above the ground)."],
  ["indexing.tile.from-point", { lat: 40.446111, lon: -79.982222, zoom: 12, tile_size: 512 },
    { ok: true, "result.tile": "12/1137/1544", "result.ground_resolution.value": 14.542459195532798 },
    "tile_size given as the JSON number 512 is accepted like the string \"512\" (was rejected as not a string).",
    { "result.ground_resolution.value": { abs: 1e-9 } }],
  ["geodesy.datum.nadcon5", { lat: 39.224, lon: -98.542 },
    { ok: true, "meta.references.0.edition": "NOAA TR NOS NGS 63 (revised August 31, 2020); grids release 20160901", "meta.references.1.edition": "NOAA TM NOS NGS 84 (January 25, 2022)" },
    "Cites the NADCON 5.0 report (NOAA TR NOS NGS 63) and the biquadratic interpolation memo (NOAA TM NOS NGS 84) separately (was TM 84 alone, mislabeled as the NADCON5 report)."],
];
const get = (v, p) => p.split(".").reduce((c, s) => (c == null ? c : c[s]), v);
let bad = 0;
for (const [tool, input, expect, note, tolerance] of add) {
  const file = `core/vectors/${tool}.jsonl`;
  const ids = readFileSync(file, "utf8").split("\n").filter(Boolean).map((l) => +JSON.parse(l).id.slice(1));
  const id = "v" + String(Math.max(...ids) + 1).padStart(3, "0");
  const r = JSON.parse(await h.invoke(tool, JSON.stringify(input)));
  for (const [p, want] of Object.entries(expect)) {
    if (p.includes(".*.")) {
      const [list, rest] = p.split(".*.");
      if (!(get(r, list) || []).some((x) => get(x, rest) === want)) { bad++; console.error(tool, p, "missing", want); }
      continue;
    }
    const got = get(r, p);
    const ok = typeof want === "number" ? Math.abs(got - want) <= tolerance[p].abs : got === want;
    if (!ok) { bad++; console.error(tool, id, p, "want", want, "got", got); }
  }
  const line = { id, input, expect, source: `${SRC}: ${note}`, sourceVersion: VER };
  if (tolerance) line.tolerance = tolerance;
  if (process.argv[2] === "--write") appendFileSync(file, JSON.stringify(line) + "\n");
  console.log(tool, id);
}
if (bad) process.exit(1);
