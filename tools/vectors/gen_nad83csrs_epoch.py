#!/usr/bin/env python3
"""Golden vectors for geodesy.datum.nad83csrs-epoch (add-international-grids,
geodesy/national-grids: "NAD83(CSRS) epoch propagation by the NRCan v7
velocity grid").

The oracle is PROJ 9.9.0's deformation step applying ca_nrc_NAD83v70VG.tif,
the file the asset is packed from (pinned in
tools/data/nad83v70vg-assets.mjs), by the pipeline PROJ builds for EPSG
10525, NAD83(CSRS)v2 to v7: cart, deformation with dt the years between the
epochs, cart inverse. PROJ applies the displacement in Cartesian
coordinates where EPSG method 1114 adds rates of latitude and longitude; for
displacements of centimetres the two agree far below the 1e-9 degree and
0.1 mm tolerances.

    gen_nad83csrs_epoch.py GRID_TIF OUT.jsonl
"""
import json
import subprocess
import sys

TIF = sys.argv[1]


def cct(lat, lon, h, dt):
    args = ["cct", "-d", "12", "+proj=pipeline", "+step", "+proj=unitconvert", "+xy_in=deg", "+xy_out=rad",
            "+step", "+proj=cart", "+ellps=GRS80",
            "+step", "+proj=deformation", f"+dt={dt}", f"+grids={TIF}", "+ellps=GRS80",
            "+step", "+inv", "+proj=cart", "+ellps=GRS80",
            "+step", "+proj=unitconvert", "+xy_in=rad", "+xy_out=deg"]
    out = subprocess.run(args, input=f"{lon} {lat} {h} 0\n", check=True, capture_output=True,
                         text=True).stdout.split()
    return float(out[1]), float(out[0]), float(out[2])


PLACES = [
    ("Ottawa", 45.421500, -75.697200, 80.0),
    ("Toronto", 43.653200, -79.383200, 60.0),
    ("Montreal", 45.501700, -73.567300, 40.0),
    ("Quebec City", 46.813900, -71.208000, 70.0),
    ("Halifax", 44.648800, -63.575200, 30.0),
    ("St. John's", 47.561500, -52.712600, 70.0),
    ("Winnipeg", 49.895100, -97.138400, 210.0),
    ("Churchill, Hudson Bay", 58.768400, -94.165000, 20.0),
    ("Regina", 50.445200, -104.618900, 560.0),
    ("Calgary", 51.044700, -114.071900, 1030.0),
    ("Edmonton", 53.546100, -113.493800, 650.0),
    ("Vancouver", 49.282700, -123.120700, 20.0),
    ("Victoria", 48.428400, -123.365600, 0.0),
    ("Whitehorse", 60.721200, -135.056800, 640.0),
    ("Yellowknife", 62.454000, -114.371800, 190.0),
    ("Iqaluit", 63.746700, -68.517000, 10.0),
    ("Kuujjuarapik", 55.282000, -77.765000, 10.0),
    ("Thunder Bay", 48.380900, -89.247700, 180.0),
    ("Resolute", 74.697300, -94.829700, 40.0),
    ("Moncton", 46.087800, -64.778200, 30.0),
]

PROJ_VERSION = "PROJ 9.9.0; NRCan NAD83v70VG (ca_nrc_NAD83v70VG.tif)"


def row(inp, out, source):
    lat, lon, h = out
    return {
        "input": inp,
        "expect": {"ok": True, "result.lat.value": lat, "result.lon.value": lon, "result.height.value": h},
        "source": source,
        "sourceVersion": PROJ_VERSION,
        "tolerance": {"result.lat.value": {"abs": 1e-9}, "result.lon.value": {"abs": 1e-9},
                      "result.height.value": {"abs": 1e-4}},
    }


def dms(d, m, s):
    return d + m / 60 + s / 3600


def main(out):
    rows = [{
        "input": {"lat": dms(49, 53, 9.2927), "lon": -dms(99, 54, 41.0572), "height": "373.795 m",
                  "from_epoch": 2010.0, "to_epoch": 1997.0},
        "expect": {"ok": True, "result.lat.value": dms(49, 53, 9.2931), "result.lon.value": -dms(99, 54, 41.0588),
                   "result.height.value": 373.819},
        "source": "EPSG method 1114's worked example: 49°53'09.2927\"N 99°54'41.0572\"W, 373.795 m at 2010.0 "
                  "to 49°53'09.2931\"N 99°54'41.0588\"W, 373.819 m at 1997.0, as printed; its velocities are not "
                  "quite this grid's, a difference below the printed precision over 13 years",
        "sourceVersion": "EPSG coordinate operation method 1114, revised 2025-08-19",
        "tolerance": {"result.lat.value": {"abs": 0.00005 / 3600}, "result.lon.value": {"abs": 0.00005 / 3600},
                      "result.height.value": {"abs": 0.0005}},
    }]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": f"{h} m", "from_epoch": 1997.0, "to_epoch": 2010.0},
                        cct(la, lo, h, 13.0),
                        f"PROJ 9.9.0 deformation applying ca_nrc_NAD83v70VG.tif: {name}, 1997.0 to 2010.0"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": f"{h} m", "from_epoch": 2010.0, "to_epoch": 2002.0},
                        cct(la, lo, h, -8.0),
                        f"PROJ 9.9.0 deformation applying ca_nrc_NAD83v70VG.tif: {name}, 2010.0 back to 2002.0"))
    # The same epoch: nothing moves.
    rows.append(row({"lat": 45.4215, "lon": -75.6972, "height": "80 m", "from_epoch": 2010.0, "to_epoch": 2010.0},
                    (45.4215, -75.6972, 80.0), "The same epoch on both sides: the position does not move"))
    rows.append({
        "input": {"lat": 40.5, "lon": -75.0, "height": "0 m", "from_epoch": 1997.0, "to_epoch": 2010.0},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "NRCan's velocity grid stops at 41°N; 40°30'N 75°W, in New Jersey, is outside it",
        "sourceVersion": "NRCan NAD83v70VG",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
