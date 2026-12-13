#!/usr/bin/env python3
"""raster.hydrology.fill against WhiteboxTools and RichDEM
(add-raster-hydrology task 3).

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

    WBT=/path/to/whitebox_tools RD=/path/to/richdem-build/apps \\
        python3 tools/vectors/gen_hydrology_oracles.py

Writes core/crates/gp-raster/tests/data/hydrology_oracles.json.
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


if __name__ == "__main__":
    main()
