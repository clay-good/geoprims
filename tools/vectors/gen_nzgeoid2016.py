#!/usr/bin/env python3
"""Golden vectors for geodesy.height.nzgeoid2016 (add-international-grids,
geodesy/national-grids: the design's `geodesy.height` group).

The oracle is PROJ 9.9.0's vgridshift applying nz_linz_nzgeoid2016.tif, the
same LINZ grid the asset is packed from (pinned in
tools/data/nzgeoid2016-assets.mjs): H = h - N forward, h = H + N in reverse.
LINZ's page prints no worked point, so there are no issuer points.

    gen_nzgeoid2016.py GRID_TIF OUT.jsonl
"""
import json
import subprocess
import sys

TIF = sys.argv[1]


def cct(lat, lon, h, inverse=False):
    args = ["cct", "-d", "6"] + (["-I"] if inverse else []) + ["+proj=vgridshift", f"+grids={TIF}"]
    out = subprocess.run(args, input=f"{lon} {lat} {h} 0\n", check=True, capture_output=True,
                         text=True).stdout.split()
    return float(out[2])


PLACES = [
    ("Auckland, the Sky Tower", -36.848460, 174.762189, 60.0),
    ("Wellington, the Beehive", -41.278400, 174.776700, 40.0),
    ("Christchurch Cathedral", -43.531000, 172.637000, 30.0),
    ("Dunedin, the Octagon", -45.874100, 170.503600, 30.0),
    ("Invercargill", -46.413200, 168.353800, 20.0),
    ("Queenstown", -45.031200, 168.662600, 340.0),
    ("Nelson", -41.270600, 173.284000, 30.0),
    ("Napier", -39.492800, 176.912000, 30.0),
    ("Gisborne", -38.662300, 178.017600, 30.0),
    ("Tauranga", -37.687800, 176.165100, 30.0),
    ("Hamilton", -37.787000, 175.279300, 60.0),
    ("New Plymouth", -39.057200, 174.075200, 50.0),
    ("Whangarei", -35.725200, 174.323700, 30.0),
    ("Cape Reinga", -34.428800, 172.677800, 180.0),
    ("Greymouth", -42.450400, 171.210800, 30.0),
    ("Milford Sound", -44.671600, 167.925100, 20.0),
    ("Stewart Island, Oban", -46.898900, 168.128200, 30.0),
    ("East Cape", -37.689300, 178.548000, 150.0),
    ("Aoraki / Mount Cook summit", -43.595000, 170.141800, 3740.0),
    ("Kaikoura", -42.400800, 173.681400, 30.0),
]


def row(inp, value, source):
    return {
        "input": inp,
        "expect": {"ok": True, "result.converted.value": value},
        "source": source,
        "sourceVersion": "PROJ 9.9.0; LINZ NZGeoid2016 (nz_linz_nzgeoid2016.tif)",
        "tolerance": {"result.converted.value": {"abs": 1e-5}},
    }


def main(out):
    rows = [row({"lat": -41.29, "lon": 174.78, "height": 120}, cct(-41.29, 174.78, 120),
                "PROJ 9.9.0 vgridshift applying nz_linz_nzgeoid2016.tif at 41°17.4'S 174°46.8'E: ellipsoidal to NZVD2016")]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": h}, cct(la, lo, h),
                        f"PROJ 9.9.0 vgridshift applying nz_linz_nzgeoid2016.tif: {name}, ellipsoidal to NZVD2016"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": h, "from": "orthometric"}, cct(la, lo, h, inverse=True),
                        f"PROJ 9.9.0 vgridshift in reverse applying nz_linz_nzgeoid2016.tif: {name}, NZVD2016 to ellipsoidal"))
    # A grid node, where no interpolation happens: 41°S 173°E, the point
    # PROJ-data's README converts as its own example.
    rows.append(row({"lat": -41.0, "lon": 173.0, "height": 100}, cct(-41.0, 173.0, 100),
                    "PROJ 9.9.0 vgridshift applying nz_linz_nzgeoid2016.tif at the node 41°S 173°E"))
    # The east edge, 180°, written as -180°: PROJ answers it as 180°.
    rows.append(row({"lat": -40.0, "lon": -180.0, "height": 0}, cct(-40.0, -180.0, 0),
                    "PROJ 9.9.0 vgridshift applying nz_linz_nzgeoid2016.tif at 40°S 180°, written as -180°"))
    rows.append({
        "input": {"lat": -43.95, "lon": -176.56, "height": 50},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "PROJ-data's NZGeoid2016 stops at 180°; Waitangi in the Chatham Islands, at 176°34'W, is outside it",
        "sourceVersion": "LINZ NZGeoid2016 as PROJ-data distributes it",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
