#!/usr/bin/env python3
"""Golden vectors for geodesy.height.sageoid2010 (add-international-grids,
geodesy/national-grids: "Hartebeesthoek94 Lo zones with SAGEOID2010", the
height half).

The oracle is PROJ 9.9.0's vgridshift applying za_cdngi_sageoid2010.tif, the
same CD:NGI grid the asset is packed from (pinned in
tools/data/sageoid2010-assets.mjs): H = h - N forward, h = H + N in reverse.
Chandler and Merry print no worked example, so there are no issuer points.

    gen_sageoid2010.py GRID_TIF OUT.jsonl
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
    ("Pretoria, the Union Buildings", -25.740300, 28.212200, 1400.0),
    ("Johannesburg", -26.204100, 28.047300, 1780.0),
    ("Cape Town, the castle", -33.925800, 18.427800, 40.0),
    ("Durban", -29.858700, 31.021800, 30.0),
    ("Port Elizabeth (Gqeberha)", -33.960800, 25.602200, 50.0),
    ("Bloemfontein", -29.085200, 26.159600, 1420.0),
    ("Polokwane", -23.904500, 29.468900, 1340.0),
    ("Mbombela (Nelspruit)", -25.465300, 30.985300, 700.0),
    ("Kimberley", -28.728200, 24.749900, 1230.0),
    ("Upington", -28.457800, 21.242500, 840.0),
    ("Springbok", -29.664300, 17.886500, 1000.0),
    ("Cape Agulhas", -34.829900, 20.009500, 30.0),
    ("Musina", -22.352000, 30.040000, 560.0),
    ("Port Shepstone", -30.741400, 30.454900, 40.0),
    ("East London", -33.015300, 27.911600, 60.0),
    ("Mahikeng", -25.865200, 25.643700, 1300.0),
    ("Sutherland, the observatory", -32.379800, 20.810700, 1820.0),
    ("Richards Bay", -28.783000, 32.037700, 30.0),
    ("George", -33.963000, 22.461700, 230.0),
    ("Beaufort West", -32.356700, 22.582900, 860.0),
]


def row(inp, value, source):
    return {
        "input": inp,
        "expect": {"ok": True, "result.converted.value": value},
        "source": source,
        "sourceVersion": "PROJ 9.9.0; CD:NGI SAGEOID2010 (za_cdngi_sageoid2010.tif)",
        "tolerance": {"result.converted.value": {"abs": 1e-5}},
    }


def main(out):
    rows = [row({"lat": -25.75, "lon": 28.19, "height": 1400}, cct(-25.75, 28.19, 1400),
                "PROJ 9.9.0 vgridshift applying za_cdngi_sageoid2010.tif at 25°45'S 28°11'E: ellipsoidal to Land Levelling Datum")]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": h}, cct(la, lo, h),
                        f"PROJ 9.9.0 vgridshift applying za_cdngi_sageoid2010.tif: {name}, ellipsoidal to Land Levelling Datum"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": h, "from": "orthometric"}, cct(la, lo, h, inverse=True),
                        f"PROJ 9.9.0 vgridshift in reverse applying za_cdngi_sageoid2010.tif: {name}, Land Levelling Datum to ellipsoidal"))
    # A grid node, where no interpolation happens: 30°S 25°E.
    rows.append(row({"lat": -30.0, "lon": 25.0, "height": 0}, cct(-30.0, 25.0, 0),
                    "PROJ 9.9.0 vgridshift applying za_cdngi_sageoid2010.tif at the node 30°S 25°E"))
    rows.append({
        "input": {"lat": -17.83, "lon": 31.05, "height": 1500},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "SAGEOID2010 covers 35°S to 22°S; Harare, at 17°50'S, is outside it",
        "sourceVersion": "CD:NGI SAGEOID2010",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
