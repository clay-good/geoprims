#!/usr/bin/env python3
"""Golden vectors for geodesy.height.cgg2013a (add-international-grids,
geodesy/national-grids: the design's `geodesy.height` group).

The oracle is PROJ 9.9.0's vgridshift applying ca_nrc_CGG2013an83.tif, the
same NRCan grid the tiles are packed from (pinned in
tools/data/height-tiles-assets.mjs): H = h - N forward, h = H + N in reverse.
NRCan's GPS-H publishes sample input files but no results, so there are no
issuer points.

    gen_cgg2013a.py GRID_TIF OUT.jsonl
"""
import json
import subprocess
import sys

TIF = sys.argv[1]
SRC = "PROJ 9.9.0; NRCan CGG2013a (ca_nrc_CGG2013an83.tif)"


def cct(lat, lon, h, inverse=False):
    args = ["cct", "-d", "6"] + (["-I"] if inverse else []) + ["+proj=vgridshift", f"+grids={TIF}"]
    out = subprocess.run(args, input=f"{lon} {lat} {h} 0\n", check=True, capture_output=True,
                         text=True).stdout.split()
    return float(out[2])


PLACES = [
    ("Toronto, the CN Tower", 43.642600, -79.387100, 100.0),
    ("Montreal, Mount Royal", 45.504800, -73.587400, 200.0),
    ("Quebec City, the Citadel", 46.807900, -71.207500, 100.0),
    ("Halifax, the Citadel", 44.647700, -63.580300, 60.0),
    ("St. John's, Signal Hill", 47.570000, -52.681900, 150.0),
    ("Charlottetown", 46.238200, -63.131100, 20.0),
    ("Winnipeg, The Forks", 49.887300, -97.130800, 230.0),
    ("Regina", 50.445200, -104.618900, 570.0),
    ("Calgary", 51.044700, -114.071900, 1040.0),
    ("Edmonton", 53.546100, -113.493800, 650.0),
    ("Vancouver", 49.282700, -123.120700, 20.0),
    ("Victoria", 48.428400, -123.365600, 20.0),
    ("Whitehorse", 60.721200, -135.056800, 650.0),
    ("Yellowknife", 62.454000, -114.371800, 190.0),
    ("Iqaluit", 63.746700, -68.517000, 30.0),
    ("Churchill", 58.768400, -94.165000, 20.0),
    ("Alert", 82.501800, -62.348100, 50.0),
    ("Mount Logan summit", 60.567400, -140.405500, 5959.0),
    ("Sable Island", 43.934000, -59.914000, 10.0),
    ("Resolute", 74.697200, -94.829700, 60.0),
]


def row(inp, value, source):
    return {
        "input": inp,
        "expect": {"ok": True, "result.converted.value": value},
        "source": source,
        "sourceVersion": SRC,
        "tolerance": {"result.converted.value": {"abs": 1e-5}},
    }


def main(out):
    rows = [row({"lat": 45.4236, "lon": -75.7009, "height": 100}, cct(45.4236, -75.7009, 100),
                "PROJ 9.9.0 vgridshift applying ca_nrc_CGG2013an83.tif at Parliament Hill, Ottawa: ellipsoidal to CGVD2013")]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": h}, cct(la, lo, h),
                        f"PROJ 9.9.0 vgridshift applying ca_nrc_CGG2013an83.tif: {name}, ellipsoidal to CGVD2013"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": h, "from": "orthometric"}, cct(la, lo, h, inverse=True),
                        f"PROJ 9.9.0 vgridshift in reverse applying ca_nrc_CGG2013an83.tif: {name}, CGVD2013 to ellipsoidal"))
    # The corner where four tiles meet, 60°N 100°W, and a point on the edge
    # between two of them, 40°N 70°W: each tile answers it as the whole grid.
    for la, lo in [(60.0, -100.0), (40.0, -70.0)]:
        rows.append(row({"lat": la, "lon": lo, "height": 0}, cct(la, lo, 0),
                        f"PROJ 9.9.0 vgridshift applying ca_nrc_CGG2013an83.tif on a tile edge at {la}°N {-lo}°W"))
    # A grid node, 50.0166667°N 90.0166667°W: the nodes sit half a cell in
    # from whole degrees.
    rows.append(row({"lat": 50.0 + 1 / 60, "lon": -90.0 - 1 / 60, "height": 0},
                    cct(50.0 + 1 / 60, -90.0 - 1 / 60, 0),
                    "PROJ 9.9.0 vgridshift applying ca_nrc_CGG2013an83.tif at the node 50°1'N 90°1'W"))
    rows.append({
        "input": {"lat": 19.4326, "lon": -99.1332, "height": 2240},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "Mexico City, at 19.43°N, is south of the CGG2013a tiles served, which start at 20°N; the grid itself reaches 10°N",
        "sourceVersion": "NRCan CGG2013a as PROJ-data distributes it, tiled by tools/data/height-tiles-assets.mjs",
        "tolerance": {},
    })
    rows.append({
        "input": {"lat": 51.5, "lon": -0.12, "height": 50},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "London is outside CGG2013a, which ends at 10°W",
        "sourceVersion": "NRCan CGG2013a as PROJ-data distributes it",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
