#!/usr/bin/env python3.11
"""Golden vectors for raster.terrain.profile, computed without the core.

Sample positions: on a geographic grid each edge is stepped by GeographicLib
2.1 for Python (InverseLine.Position), a separate implementation from the
geographiclib-rs crate the core uses; on a meter grid, straight lines between
rows and columns. Elevations: GDAL 3.13.3's gdallocationinfo -r bilinear (or
nearest) reads every sample from the grid written as a Float64 GeoTIFF whose
pixel centers are the grid points. Climb, drop, grade, and bulge are then
added up here.

Usage: python3.11 tools/vectors/gen_profile.py [out_dir] [scratch_dir]
"""
import json
import math
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from geographiclib.geodesic import Geodesic

SRC = "GeographicLib 2.1 for Python steps the path and GDAL 3.13.3 gdallocationinfo reads each sample from the same grid as a Float64 GeoTIFF (tools/vectors/gen_profile.py)"
VER = "2026-12-14"
ND = -9999.0
R = 6_371_000.0


def rows(z):
    return [{"row": ", ".join(repr(float(v)) for v in r)} for r in z]


def tiff(z, tmp, geo):
    """The grid as a Float64 GeoTIFF whose pixel centers are the grid points."""
    asc, out = Path(tmp) / "p.asc", Path(tmp) / "p.tif"
    if geo:
        lat0, lon0, step = geo
        x0, y0, cell = lon0 - step / 2, lat0 + step / 2 - len(z) * step, step
    else:
        x0, y0, cell = -0.5, -(len(z) - 0.5), 1.0
    body = "\n".join(" ".join(repr(float(v)) for v in r) for r in z)
    asc.write_text(f"ncols {len(z[0])}\nnrows {len(z)}\nxllcorner {x0!r}\nyllcorner {y0!r}\ncellsize {cell!r}\nNODATA_value {ND!r}\n{body}\n")
    subprocess.run(["gdal_translate", "-q", "-oo", "DATATYPE=Float64", "-ot", "Float64", str(asc), str(out)], check=True)
    return out


def read(tif, pts, method):
    """Values at georeferenced (x, y) points, NaN at no data."""
    text = "\n".join(f"{x!r} {y!r}" for x, y in pts) + "\n"
    got = subprocess.run(["gdallocationinfo", "-valonly", "-geoloc", "-r", method, str(tif)],
                         input=text, capture_output=True, text=True, check=True).stdout.split("\n")
    vals = [float(v) if v.strip() else math.nan for v in got[: len(pts)]]
    return [math.nan if v == ND else v for v in vals]


def samples(path, geo, cell, spacing):
    """(distance m, x, y) along the path; x, y in the GeoTIFF's coordinates."""
    out, total = [], 0.0
    if geo:
        lat0, lon0, step = geo
        g = Geodesic.WGS84
        ll = [(p["lat"], p["lon"]) if "lat" in p else (lat0 - (p["row"] - 1) * step, lon0 + (p["column"] - 1) * step) for p in path]
        out.append((0.0, unwrap(ll[0][1], lon0), ll[0][0]))
        for a, b in zip(ll, ll[1:]):
            line = g.InverseLine(a[0], a[1], b[0], b[1])
            n = max(1, math.ceil(line.s13 / spacing * (1 - 1e-12)))
            for j in range(1, n + 1):
                if j == n:
                    la, lo = b
                else:
                    p = line.Position(line.s13 * j / n)
                    la, lo = p["lat2"], p["lon2"]
                out.append((total + line.s13 * j / n, unwrap(lo, lon0), la))
            total += line.s13
    else:
        rc = [(p["row"] - 1, p["column"] - 1) for p in path]
        out.append((0.0, rc[0][1], -rc[0][0]))
        for a, b in zip(rc, rc[1:]):
            d = math.hypot((b[0] - a[0]) * cell, (b[1] - a[1]) * cell)
            n = max(1, math.ceil(d / spacing * (1 - 1e-12)))
            for j in range(1, n + 1):
                t = j / n
                out.append((total + d * t, a[1] + (b[1] - a[1]) * t, -(a[0] + (b[0] - a[0]) * t)))
            total += d
    return out, total


def unwrap(lon, lon0):
    """A longitude in the GeoTIFF's own range, east of lon0 across 180 if need be."""
    d = (lon - lon0) % 360
    return lon0 + (d - 360 if d > 359 else d)


def degree_lengths(lat):
    a, f = 6378137.0, 1 / 298.257223563
    e2 = f * (2 - f)
    s = math.sin(math.radians(lat))
    w = math.sqrt(1 - e2 * s * s)
    return math.radians(a * (1 - e2) / w**3), math.radians(a / w) * math.cos(math.radians(lat))


def surface(rng, nr, nc, base, relief):
    a, b, c = rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(0, 1)
    return [[round(base + relief * (a * i + b * j + c * math.sin(i + 2 * j)) / max(nr, nc) + rng.uniform(-0.3, 0.3), 2)
             for j in range(nc)] for i in range(nr)]


def main():
    out_dir = Path(sys.argv[1] if len(sys.argv) > 1 else "core/vectors")
    tmp = sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp()
    rng = random.Random(1214)
    cases = [
        # The two catalog examples.
        ([[1812, 1818, 1825, 1829, 1826, 1820], [1815, 1824, 1836, 1842, 1835, 1824], [1817, 1829, 1848, 1857, 1844, 1828],
          [1814, 1826, 1841, 1849, 1838, 1825], [1810, 1817, 1827, 1831, 1826, 1818]],
         {"cell_degrees": 0.000277778, "north_west_lat": 40, "north_west_lon": -105.0003},
         [{"lat": 39.99995, "lon": -105.0001}, {"lat": 39.99905, "lon": -104.9990}], {}),
        ([[212.4, 213.1, 214.0, 214.8, 215.2], [211.9, 212.6, 213.7, 214.5, 215.0], [211.2, 212.0, 213.1, 214.1, 214.6], [210.8, 211.5, 212.4, 213.6, 214.2]],
         {"cell_size": "10 m"}, [{"row": 4, "column": 1}, {"row": 2, "column": 3}, {"row": 1, "column": 5}], {"earth_bulge": "yes"}),
    ]
    while len(cases) < 24:
        nr, nc = rng.randint(3, 25), rng.randint(3, 25)
        z = surface(rng, nr, nc, rng.uniform(-20, 3500), rng.choice([2, 20, 150, 600]))
        extra = {}
        if rng.random() < 0.2:
            z[rng.randrange(nr)][rng.randrange(nc)] = ND
            extra["no_data"] = ND
        geo = rng.random() < 0.5
        if geo:
            step = rng.choice([1 / 3600, 1 / 1200, 0.001])
            lat0 = rng.uniform(-70, 70)
            lon0 = rng.choice([rng.uniform(-179, 179), 180 - step * nc / 2])
            grid = {"cell_degrees": step, "north_west_lat": lat0, "north_west_lon": lon0}
            path = [{"lat": lat0 - rng.uniform(0, nr - 1) * step, "lon": lon0 + rng.uniform(0, nc - 1) * step} for _ in range(rng.randint(2, 4))]
            for p in path:
                p["lon"] = (p["lon"] + 180) % 360 - 180
        else:
            grid = {"cell_size": f"{rng.choice([1, 2, 5, 10, 30]):g} m"}
            path = [{"row": round(rng.uniform(1, nr), 3), "column": round(rng.uniform(1, nc), 3)} for _ in range(rng.randint(2, 4))]
        if rng.random() < 0.3:
            extra["interpolation"] = "nearest"
        if rng.random() < 0.3:
            extra["earth_bulge"] = "yes"
            if rng.random() < 0.5:
                extra["k"] = 0.25
        cases.append((z, grid, path, extra))

    vectors = []
    for z, grid, path, extra in cases:
        geo = (float(grid["north_west_lat"]), float(grid["north_west_lon"]), float(grid["cell_degrees"])) if "cell_degrees" in grid else None
        cell = None if geo else float(grid["cell_size"].split()[0])
        if geo:
            lat0, _, step = geo
            south = lat0 - (len(z) - 1) * step
            far = lat0 if abs(lat0) > abs(south) else south
            pl, pn = degree_lengths(far)
            res = min(step * pl, step * pn)
        else:
            res = cell
        spacing = res
        if "spacing" in extra:
            spacing = float(extra["spacing"].split()[0])
        pts, total = samples(path, geo, cell, spacing)
        method = extra.get("interpolation", "bilinear")
        el = read(tiff(z, tmp, geo), [(x, y) for _, x, y in pts], method)
        valid = [(s, e) for (s, _, _), e in zip(pts, el) if not math.isnan(e)]
        if not valid:
            continue
        up = down = grade = 0.0
        for (s0, _, _), (s1, _, _), e0, e1 in zip(pts, pts[1:], el, el[1:]):
            if math.isnan(e0) or math.isnan(e1):
                continue
            up += max(0.0, e1 - e0)
            down += max(0.0, e0 - e1)
            grade = max(grade, abs(e1 - e0) / (s1 - s0) * 100)
        lo, hi = min(e for _, e in valid), max(e for _, e in valid)
        inp = {"elevations": rows(z), **grid, "path": path, **extra}
        exp = {"ok": True, "result.length.value": total / 1000, "result.samples": float(len(pts)),
               "result.lowest.value": lo, "result.highest.value": hi, "result.ascent.value": up,
               "result.descent.value": down, "result.max_grade": grade, "result.no_data_samples": float(len(pts) - len(valid))}
        mid = len(pts) // 2
        if not math.isnan(el[mid]):
            exp[f"result.profile.{mid}.elevation.value"] = el[mid]
            exp[f"result.profile.{mid}.distance.value"] = pts[mid][0] / 1000
        if extra.get("earth_bulge") == "yes":
            re = R / (1 - extra.get("k", 0.13))
            exp["result.max_bulge.value"] = total * total / (8 * re)
        tol = {k: {"abs": 1e-6} for k, v in exp.items() if isinstance(v, float)}
        # Lengths are in km; hold them to the millimeter.
        for k in tol:
            if k.endswith("length.value") or k.endswith("distance.value"):
                tol[k] = {"abs": 1e-9}
        vectors.append({"id": f"v{len(vectors) + 1:03d}", "input": inp, "expect": exp, "source": SRC, "sourceVersion": VER, "tolerance": tol})
    # Refusals, from the spec's sampling rule and the grid's edge.
    two = [{"row": "1, 2, 3"}, {"row": "4, 5, 6"}, {"row": "7, 8, 9"}]
    for inp, code, field in [
        ({"elevations": two, "cell_size": "30 m", "spacing": "31 m", "path": [{"row": 1, "column": 1}, {"row": 3, "column": 3}]}, "INVALID_INPUT", "/spacing"),
        ({"elevations": two, "cell_size": "30 m", "path": [{"row": 1, "column": 1}, {"row": 3, "column": 4}]}, "OUT_OF_DOMAIN", "/path/1/column"),
    ]:
        vectors.append({"id": f"v{len(vectors) + 1:03d}", "input": inp, "expect": {"ok": False, "error.code": code, "error.field": field},
                        "source": "add-spatial-indexing-and-raster, Elevation profile", "sourceVersion": "2026", "tolerance": {}})
    (out_dir / "raster.terrain.profile.jsonl").write_text("".join(json.dumps(v, separators=(",", ":")) + "\n" for v in vectors))
    print("profile", len(vectors))


if __name__ == "__main__":
    main()
