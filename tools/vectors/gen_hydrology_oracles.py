#!/usr/bin/env python3
"""raster.hydrology fill, flow direction and flow accumulation against
WhiteboxTools and RichDEM (add-raster-hydrology tasks 3 to 6).

Writes seeded terrains as Float64 GeoTIFFs (smooth hills, noise, planted
pits, nested depressions, and on some a no-data hole), floods each with
WhiteboxTools' FillDepressions and RichDEM's Priority-Flood, and records
both results.

The comparison is at an epsilon of zero, a flat fill. There the answer is
unique: every cell ends at the lowest level water could leave it by, so two
correct implementations agree exactly, cell for cell, whatever their order of
work. The epsilon slopes are not comparable this way: RichDEM steps by the
next representable double and WhiteboxTools by its own flat increment, while
geoprims steps by a fixed epsilon in meters.

Flow direction: 1,000 small windows, their elevations rounded to a tenth of
a meter so that ties happen, through WhiteboxTools' D8Pointer. A tie (two
neighbours falling equally steeply) is the one place the two may differ,
since each keeps the first steepest neighbour in its own order.

Flow accumulation: 150 windows without ties, through WhiteboxTools'
D8FlowAccumulation counting cells. Ties are left out because they change the
network, not the summing, and the direction check already covers them.

    WBT=/path/to/whitebox_tools RD=/path/to/richdem-build/apps \\
        python3 tools/vectors/gen_hydrology_oracles.py

Streams: a 150 by 150 crop of Copernicus DEM GLO-30, read through GDAL's
/vsicurl/ from the open-data tile, conditioned by the Python Priority-Flood in
gen_hydrology.py, through WhiteboxTools' ExtractStreams, StrahlerStreamOrder
and StreamLinkIdentifier at four thresholds, given the D8 pointer the core's
rule chooses.

Writes core/crates/gp-raster/tests/data/hydrology_oracles.json,
hydrology_d8_whitebox.json and hydrology_streams_glo30.json beside it.
Requires GDAL's Python bindings, WhiteboxTools 2.4.0 and RichDEM 2.3.1
(verify/Dockerfile pins and builds both)."""
import array
import json
import math
import os
import random
import subprocess
import tempfile
from pathlib import Path

from osgeo import gdal

gdal.UseExceptions()

FIX = Path("core/crates/gp-raster/tests/data/hydrology_oracles.json")
WBT = os.environ.get("WBT", "whitebox_tools")
RD = os.environ.get("RD", "")
NO_DATA = -9999.0
D8 = Path("core/crates/gp-raster/tests/data/hydrology_d8_whitebox.json")
# The D8 neighbours in ESRI's order, which geoprims scans: east first.
ESRI_ORDER = [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)]


def rd(name):
    return str(Path(RD) / name) if RD else name


def terrain(rng, h, w, hole):
    bumps = [
        (rng.uniform(0, h), rng.uniform(0, w), rng.uniform(-25, 35), rng.uniform(2, 8))
        for _ in range(rng.randint(3, 7))
    ]
    z = []
    for i in range(h):
        row = []
        for j in range(w):
            v = 200 + 0.15 * i - 0.1 * j
            v += sum(a * math.exp(-((i - r) ** 2 + (j - c) ** 2) / (2 * s * s)) for r, c, a, s in bumps)
            row.append(round(v + rng.uniform(-0.6, 0.6), 2))
        z.append(row)
    # Planted pits, some inside one another's bowls.
    for _ in range(rng.randint(2, 6)):
        r, c = rng.randint(1, h - 2), rng.randint(1, w - 2)
        z[r][c] = round(z[r][c] - rng.uniform(1, 6), 2)
    if hole:
        r0, c0 = rng.randint(2, h - 6), rng.randint(2, w - 6)
        for r in range(r0, r0 + 3):
            for c in range(c0, c0 + 4):
                z[r][c] = None
    return z


def write_tif(path, z, cell):
    h, w = len(z), len(z[0])
    ds = gdal.GetDriverByName("GTiff").Create(str(path), w, h, 1, gdal.GDT_Float64)
    ds.SetGeoTransform((500000.0, cell, 0.0, 4000000.0 + h * cell, 0.0, -cell))
    ds.SetProjection(_utm15())
    band = ds.GetRasterBand(1)
    band.SetNoDataValue(NO_DATA)
    flat = array.array("d", [NO_DATA if v is None else v for r in z for v in r])
    band.WriteRaster(0, 0, w, h, flat.tobytes(), buf_type=gdal.GDT_Float64)
    ds.FlushCache()
    ds = None


def _utm15():
    from osgeo import osr

    s = osr.SpatialReference()
    s.ImportFromEPSG(32615)
    return s.ExportToWkt()


def read_tif(path):
    ds = gdal.Open(str(path))
    band = ds.GetRasterBand(1)
    nd = band.GetNoDataValue()
    a = band.ReadAsArray().tolist()
    return [[None if (nd is not None and v == nd) or v != v else float(v) for v in r] for r in a]


def run(cmd):
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"{cmd[0]} failed:\n{p.stdout}\n{p.stderr}")
    return p.stdout


def versions():
    wbt = run([WBT, "--version"]).strip().splitlines()[0]
    p = subprocess.run([rd("rd_depressions_flood.exe")], capture_output=True, text=True)
    line = next((l for l in (p.stdout + p.stderr).splitlines() if "RichDEM v" in l), "RichDEM")
    rdv = line[line.index("RichDEM") :].strip()
    return wbt, rdv


def rows_text(z):
    return [", ".join(f"{NO_DATA:g}" if v is None else repr(v) for v in r) for r in z]


def changed(before, after):
    """The cells an oracle moved, as [row-major index, new value]; every other
    cell it left as entered. Keeps the fixture to what was filled."""
    out = []
    for i, (b, a) in enumerate(zip((v for r in before for v in r), (v for r in after for v in r))):
        if b != a:
            out.append([i, NO_DATA if a is None else a])
    return out


def padded(z):
    """z inside a one-cell ring of ground 100 m below its lowest cell.

    WhiteboxTools ends a depression's search only at a cell with a lower
    neighbour that holds data, and reads the cells beyond the window as no
    data, so a pit whose spill point is on the window's edge is filled past
    it to the next lower cell inside (unringed, WhiteboxTools leaves 2,266
    cells different in 14 of this suite's 17 hole-free cases, measured
    2026-12-13).
    geoprims, Barnes et al. 2014 and RichDEM all let water leave over the
    edge. The ring gives WhiteboxTools that outlet and nothing else: every
    edge cell gains a lower data neighbour, no interior cell does, and the
    ring is cropped off before comparing."""
    low = min(v for r in z for v in r if v is not None) - 100.0
    w = len(z[0])
    return [[low] * (w + 2)] + [[low] + r + [low] for r in z] + [[low] * (w + 2)]


def window(rng, digits):
    """A small window: a tilted plane with bumps and noise; some with a flat
    patch and some with a no-data cell or two."""
    h, w = rng.randint(3, 20 if digits > 1 else 12), rng.randint(3, 20 if digits > 1 else 12)
    gx, gy = rng.uniform(-2, 2), rng.uniform(-2, 2)
    bumps = [
        (rng.uniform(0, h), rng.uniform(0, w), rng.uniform(-4, 4), rng.uniform(1, 3))
        for _ in range(rng.randint(0, 3))
    ]
    z = []
    for i in range(h):
        row = []
        for j in range(w):
            v = 100 + gy * i + gx * j
            v += sum(a * math.exp(-((i - r) ** 2 + (j - c) ** 2) / (2 * s * s)) for r, c, a, s in bumps)
            row.append(round(v + rng.uniform(-0.5, 0.5), digits))
        z.append(row)
    if digits == 1 and rng.random() < 0.15:
        r0, c0 = rng.randrange(h), rng.randrange(w)
        for r in range(r0, min(h, r0 + 2)):
            for c in range(c0, min(w, c0 + 2)):
                z[r][c] = 100.0
    if rng.random() < 0.15:
        for _ in range(rng.randint(1, 2)):
            z[rng.randrange(h)][rng.randrange(w)] = None
    return z


def has_tie(z, cell):
    """Whether any cell has two neighbours of equal steepest descent, by the
    same arithmetic as the core."""
    h, w = len(z), len(z[0])
    for i in range(h):
        for j in range(w):
            if z[i][j] is None:
                continue
            slopes = []
            for dr, dc in ESRI_ORDER:
                r, c = i + dr, j + dc
                if 0 <= r < h and 0 <= c < w and z[r][c] is not None:
                    d = cell * math.sqrt(2) if dr and dc else cell
                    slopes.append((z[i][j] - z[r][c]) / d)
            best = max(slopes, default=0.0)
            if best > 0 and slopes.count(best) > 1:
                return True
    return False


def ints(path):
    ds = gdal.Open(str(path))
    band = ds.GetRasterBand(1)
    nd = band.GetNoDataValue()
    return [None if (nd is not None and v == nd) else int(v) for r in band.ReadAsArray().tolist() for v in r]


def d8_main(wbt_v):
    rng = random.Random(20261214)
    directions, accumulation = [], []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for k in range(1000):
            z = window(rng, 1)
            cell = rng.choice([1.0, 2.5, 10.0, 30.0])
            dem = tmp / f"w{k}.tif"
            write_tif(dem, z, cell)
            pf = tmp / f"p{k}.tif"
            run([WBT, "-r=D8Pointer", f"--dem={dem}", f"--output={pf}", "--max_procs=1"])
            directions.append({"cell_size": cell, "rows": rows_text(z), "whitebox": ints(pf)})
        while len(accumulation) < 150:
            k = len(accumulation)
            z = window(rng, 4)
            cell = rng.choice([1.0, 2.5, 10.0, 30.0])
            if has_tie(z, cell):
                continue
            dem = tmp / f"a{k}.tif"
            write_tif(dem, z, cell)
            af = tmp / f"acc{k}.tif"
            run([WBT, "-r=D8FlowAccumulation", f"--input={dem}", f"--output={af}", "--out_type=cells", "--max_procs=1"])
            accumulation.append({"cell_size": cell, "rows": rows_text(z), "whitebox": ints(af)})
    D8.write_text(
        json.dumps(
            {
                "about": "WhiteboxTools D8Pointer (its own codes, 1 north-east to 128 north, 0 for no "
                "lower neighbour) on 1,000 windows rounded to 0.1 m so ties occur, and "
                "D8FlowAccumulation (--out_type=cells) on 150 tie-free windows, from Float64 "
                f"GeoTIFFs; no-data is {NO_DATA:g} in, null out. tools/vectors/gen_hydrology_oracles.py",
                "whitebox": wbt_v,
                "no_data": NO_DATA,
                "d8": directions,
                "accumulation": accumulation,
            },
            separators=(",", ":"),
        )
        + "\n"
    )
    print(f"{len(directions)} direction and {len(accumulation)} accumulation windows -> {D8}")


STREAMS = Path("core/crates/gp-raster/tests/data/hydrology_streams_glo30.json")
GLO30_TILE = "Copernicus_DSM_COG_10_N39_00_W106_00_DEM"
GLO30_URL = f"https://copernicus-dem-30m.s3.amazonaws.com/{GLO30_TILE}/{GLO30_TILE}.tif"
# A 4.5 km square in UTM zone 13N around 39.55 N, 105.85 W (the Front Range
# west of Georgetown, Colorado): 150 by 150 cells of 30 m.
CROP = (424710, 4375890, 424710 + 4500, 4375890 + 4500)
GLO30_ATTRIBUTION = (
    "produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH "
    "2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved"
)
GLO30_LIABILITY = (
    "The organisations in charge of the Copernicus programme by law or by delegation do not incur any "
    "liability for any use of the Copernicus WorldDEM-30."
)
STREAM_EPS = 1e-4
THRESHOLDS = [25, 60, 150, 400]


def glo30_crop(tmp):
    """The crop, read from the official open-data tile through GDAL's
    /vsicurl/ (only the blocks it covers are fetched), warped bilinearly to
    30 m UTM cells and rounded to the centimeter."""
    out = tmp / "crop.tif"
    run(
        [
            "gdalwarp", "-q", "-overwrite", "-s_srs", "EPSG:4326", "-t_srs", "EPSG:32613",
            "-tr", "30", "30", "-te", *map(str, CROP), "-r", "bilinear", "-ot", "Float64",
            f"/vsicurl/{GLO30_URL}", str(out),
        ]
    )
    return [[round(v, 2) for v in r] for r in read_tif(out)]


def condition(z):
    """Priority-Flood with an epsilon slope, from the Python second
    implementation in gen_hydrology.py, so both tools start from one drained
    grid and the comparison is of the stream rules alone."""
    import ast
    import heapq

    # Only these two functions: importing the module would print its vectors.
    src = Path(__file__).with_name("gen_hydrology.py").read_text()
    keep = [n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name in ("neighbours", "priority_flood")]
    scope = {"heapq": heapq, "EPS": STREAM_EPS}
    exec(compile(ast.Module(body=keep, type_ignores=[]), "gen_hydrology.py", "exec"), scope)
    h, w = len(z), len(z[0])
    flat = scope["priority_flood"]([v for r in z for v in r], w, h, eps=STREAM_EPS)
    return [flat[r * w : (r + 1) * w] for r in range(h)]


WBT_CODE = {(0, 1): 2, (1, 1): 4, (1, 0): 8, (1, -1): 16, (0, -1): 32, (-1, -1): 64, (-1, 0): 128, (-1, 1): 1}


def pointer(z, cell):
    """D8 by the core's rule (steepest descent, ties to the first in ESRI's
    order), in WhiteboxTools' codes, with the number of cells that had a tie.
    Handing WhiteboxTools this pointer keeps the comparison to the stream
    rules: which way water goes at a tie is the flow-direction test's
    business, where the two are shown to differ only there."""
    h, w = len(z), len(z[0])
    out, ties = [], 0
    for i in range(h):
        for j in range(w):
            best, slopes = None, []
            for dr, dc in ESRI_ORDER:
                r, c = i + dr, j + dc
                if 0 <= r < h and 0 <= c < w:
                    d = cell * math.sqrt(2) if dr and dc else cell
                    s = (z[i][j] - z[r][c]) / d
                    slopes.append(s)
                    if s > 0 and (best is None or s > best[1]):
                        best = ((dr, dc), s)
            out.append(WBT_CODE[best[0]] if best else 0)
            ties += best is not None and slopes.count(best[1]) > 1
    return [out[r * w : (r + 1) * w] for r in range(h)], ties


def write_ints(path, grid):
    h, w = len(grid), len(grid[0])
    ds = gdal.GetDriverByName("GTiff").Create(str(path), w, h, 1, gdal.GDT_Int16)
    ds.SetGeoTransform((0.0, 30.0, 0.0, h * 30.0, 0.0, -30.0))
    ds.SetProjection(_utm15())
    ds.GetRasterBand(1).WriteRaster(0, 0, w, h, array.array("h", [v for r in grid for v in r]).tobytes(), buf_type=gdal.GDT_Int16)
    ds = None


def streams_main(wbt_v):
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        z = condition(glo30_crop(tmp))
        codes, ties = pointer(z, 30.0)
        pntr, acc = tmp / "pntr.tif", tmp / "acc.tif"
        write_ints(pntr, codes)
        run([WBT, "-r=D8FlowAccumulation", f"--input={pntr}", f"--output={acc}", "--out_type=cells", "--pntr", "--max_procs=1"])
        networks = []
        for t in THRESHOLDS:
            st, order, links = tmp / f"st{t}.tif", tmp / f"ord{t}.tif", tmp / f"lnk{t}.tif"
            # ExtractStreams keeps accumulation greater than its threshold;
            # geoprims keeps at least its own. Counts are whole cells, so
            # half a cell less is the same network.
            run([WBT, "-r=ExtractStreams", f"--flow_accum={acc}", f"--output={st}", f"--threshold={t - 0.5}", "--zero_background", "--max_procs=1"])
            run([WBT, "-r=StrahlerStreamOrder", f"--d8_pntr={pntr}", f"--streams={st}", f"--output={order}", "--zero_background", "--max_procs=1"])
            run([WBT, "-r=StreamLinkIdentifier", f"--d8_pntr={pntr}", f"--streams={st}", f"--output={links}", "--zero_background", "--max_procs=1"])
            networks.append({"threshold_cells": t, "order": ints(order), "link": ints(links)})
    STREAMS.write_text(
        json.dumps(
            {
                "about": f"WhiteboxTools ExtractStreams, StrahlerStreamOrder and StreamLinkIdentifier at four "
                f"thresholds on a 150 by 150 crop of Copernicus DEM GLO-30 ({GLO30_TILE} from the open-data bucket, "
                f"EGM2008 heights; a surface model), warped to 30 m cells in UTM 13N over {CROP}, rounded "
                f"to 0.01 m, and conditioned by Priority-Flood with epsilon {STREAM_EPS} m. WhiteboxTools is "
                "given the D8 pointer the core's rule chooses, ties included, so only the stream rules are "
                "compared. Order and link id are 0 off the network. tools/vectors/gen_hydrology_oracles.py",
                "attribution": GLO30_ATTRIBUTION,
                "liability": GLO30_LIABILITY,
                "whitebox": wbt_v,
                "cell_size": 30.0,
                "ties": ties,
                "rows": rows_text(z),
                "networks": networks,
            },
            separators=(",", ":"),
        )
        + "\n"
    )
    print(f"{len(networks)} networks -> {STREAMS}")


def main():
    rng = random.Random(20261213)
    wbt_v, rd_v = versions()
    cases = []
    sizes = [(12, 12), (20, 31), (40, 40), (64, 50), (80, 90)]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for k in range(25):
            h, w = sizes[k % len(sizes)]
            cell = [1.0, 5.0, 10.0, 30.0][k % 4]
            hole = k % 3 == 2
            z = terrain(rng, h, w, hole=hole)
            dem = tmp / f"dem{k}.tif"
            write_tif(dem, z, cell)
            ring = tmp / f"ring{k}.tif"
            write_tif(ring, padded(z), cell)
            wf = tmp / f"wbt{k}.tif"
            # One thread: with more, FillDepressions can panic unwrapping its
            # shared grid before the pit-finding threads have let go of it.
            run([WBT, "-r=FillDepressions", f"--dem={ring}", f"--output={wf}", "--fix_flats=false", "--max_procs=1"])
            whitebox = [r[1:-1] for r in read_tif(wf)[1:-1]]
            # RichDEM's flat fill (Zhou 2016) seeds only the window's edge, so
            # it fills an interior no-data hole as though -9999 were a deep
            # basin, against its own stated postcondition. geoprims keeps
            # no-data fixed and treats its boundary as an outlet, so RichDEM
            # is compared on hole-free cases only.
            richdem = None
            if not hole:
                rf = tmp / f"rd{k}.tif"
                run([rd("rd_depressions_flood.exe"), str(dem), str(rf), "0"])
                richdem = changed(z, read_tif(rf))
            cases.append(
                {
                    "cell_size": cell,
                    "hole": hole,
                    "rows": rows_text(z),
                    "whitebox": changed(z, whitebox),
                    "richdem": richdem,
                }
            )
    FIX.write_text(
        json.dumps(
            {
                "about": "Flat fills (epsilon 0) of seeded terrains by WhiteboxTools FillDepressions "
                "(--fix_flats=false, the window ringed with low ground so its edge drains) and "
                "RichDEM's Priority-Flood (Zhou 2016, hole-free cases), from Float64 GeoTIFFs. "
                "Each oracle lists the cells it moved as [row-major index, value]; no-data is "
                f"{NO_DATA:g}. tools/vectors/gen_hydrology_oracles.py",
                "whitebox": wbt_v,
                "richdem": rd_v,
                "no_data": NO_DATA,
                "cases": cases,
            },
            separators=(",", ":"),
        )
        + "\n"
    )
    print(f"{len(cases)} cases -> {FIX} ({wbt_v}; {rd_v})")
    d8_main(wbt_v)
    streams_main(wbt_v)


if __name__ == "__main__":
    main()
