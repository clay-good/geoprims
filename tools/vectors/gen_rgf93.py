#!/usr/bin/env python3
"""Golden vectors for geodesy.datum.rgf93 (add-international-grids,
geodesy/national-grids: "RGF93 Lambert-93 with the IGN grids").

Two sources:
- the worked example the EPSG registry prints for method 1087, both ways,
  to its printed ten-thousandth (forward) and thousandth (reverse) of a
  second;
- PROJ 9.9.0 applying fr_ign_gr3df97a.tif (the file the asset is packed from,
  pinned in tools/data/gr3df97a-assets.mjs) by the pipeline PROJ itself picks
  for EPSG 9327, NTF to RGF93: xyzgridshift with grid_ref=output_crs. PROJ
  iterates the forward where IGN's method makes one pass from its mean
  translation, so the forward tolerance is 1e-8 degrees (about 1 mm); the
  reverse is the same computation in both and holds to 1e-9.

    gen_rgf93.py GRID_TIF OUT.jsonl
"""
import json
import subprocess
import sys

TIF = sys.argv[1]


def pipeline(inverse):
    steps = ["+proj=pipeline", "+step", "+proj=unitconvert", "+xy_in=deg", "+xy_out=rad",
             "+step", "+proj=cart", "+ellps=clrk80ign",
             "+step", "+proj=xyzgridshift", f"+grids={TIF}", "+grid_ref=output_crs", "+ellps=GRS80",
             "+step", "+inv", "+proj=cart", "+ellps=GRS80",
             "+step", "+proj=unitconvert", "+xy_in=rad", "+xy_out=deg"]
    return (["-I"] if inverse else []) + steps


def cct(lat, lon, inverse=False):
    out = subprocess.run(["cct", "-d", "12"] + pipeline(inverse), input=f"{lon} {lat} 0 0\n",
                         check=True, capture_output=True, text=True).stdout.split()
    return float(out[1]), float(out[0])


def dms(d, m, s):
    return d + m / 60 + s / 3600


PLACES = [
    ("Paris, Notre-Dame", 48.853000, 2.349900),
    ("Brest", 48.390400, -4.486100),
    ("Strasbourg Cathedral", 48.581800, 7.750800),
    ("Lille", 50.629200, 3.057300),
    ("Marseille, Notre-Dame de la Garde", 43.284000, 5.371000),
    ("Toulouse", 43.604700, 1.444200),
    ("Bordeaux", 44.837800, -0.579200),
    ("Lyon, Fourviere", 45.762300, 4.822700),
    ("Nantes", 47.218400, -1.553600),
    ("Chamonix", 45.923700, 6.869400),
    ("Ajaccio, Corsica", 41.919200, 8.738600),
    ("Bastia, Corsica", 42.697300, 9.450900),
    ("Perpignan", 42.698600, 2.895400),
    ("Nice", 43.710200, 7.262000),
    ("Cherbourg", 49.633700, -1.622200),
    ("Dunkirk", 51.034400, 2.376800),
    ("Clermont-Ferrand", 45.777200, 3.087000),
    ("Dijon", 47.322000, 5.041500),
    ("Biarritz", 43.483200, -1.558600),
    ("Pointe du Raz", 48.039500, -4.737600),
]

PROJ_VERSION = "PROJ 9.9.0; IGN gr3df97a (fr_ign_gr3df97a.tif)"


def row(inp, lat, lon, tol, source, version=PROJ_VERSION):
    return {
        "input": inp,
        "expect": {"ok": True, "result.lat.value": lat, "result.lon.value": lon},
        "source": source,
        "sourceVersion": version,
        "tolerance": {"result.lat.value": {"abs": tol}, "result.lon.value": {"abs": tol}},
    }


def main(out):
    epsg = "EPSG coordinate operation method 1087, revised 2025-08-19"
    rows = [
        row({"lat": dms(48, 50, 40.2441), "lon": dms(2, 25, 32.4187)}, dms(48, 50, 40.0050),
            dms(2, 25, 29.8960), 0.00005 / 3600,
            "EPSG method 1087's worked example: NTF 48°50'40.2441\"N 2°25'32.4187\"E to RGF93 "
            "48°50'40.0050\"N 2°25'29.8960\"E, as printed", epsg),
        row({"lat": dms(48, 50, 40.0050), "lon": dms(2, 25, 29.8960), "direction": "to-ntf"},
            dms(48, 50, 40.244), dms(2, 25, 32.419), 0.0005 / 3600,
            "EPSG method 1087's worked example in reverse: RGF93 48°50'40.0050\"N 2°25'29.8960\"E to "
            "NTF 48°50'40.244\"N 2°25'32.419\"E, as printed", epsg),
    ]
    for name, la, lo in PLACES:
        rows.append(row({"lat": la, "lon": lo}, *cct(la, lo), 1e-8,
                        f"PROJ 9.9.0 xyzgridshift applying fr_ign_gr3df97a.tif: {name}, NTF to RGF93"))
    for name, la, lo in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "direction": "to-ntf"}, *cct(la, lo, inverse=True), 1e-9,
                        f"PROJ 9.9.0 xyzgridshift in reverse applying fr_ign_gr3df97a.tif: {name}, RGF93 to NTF"))
    rows.append({
        "input": {"lat": 40.5, "lon": 3.0},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "gr3df97a stops at 41°N; 40°30'N 3°E, at sea south of the Golfe du Lion, is outside it",
        "sourceVersion": "IGN gr3df97a",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
