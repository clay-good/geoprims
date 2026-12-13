#!/usr/bin/env python3
"""Golden vectors for geodesy.height.raf20 (add-international-grids,
geodesy/national-grids: "RGF93 Lambert-93 with the IGN grids and RAF20", the
height half).

The oracle is PROJ 9.9.0's vgridshift applying fr_ign_RAF20.tif, the same IGN
grid the asset is packed from (pinned in tools/data/raf20-assets.mjs):
H = h - N forward, h = H + N in reverse. No IGN worked point was found to
reproduce, so there are no issuer points.

    gen_raf20.py GRID_TIF OUT.jsonl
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
    ("Paris, Notre-Dame", 48.853000, 2.349900, 100.0),
    ("Brest", 48.390400, -4.486100, 80.0),
    ("Strasbourg Cathedral", 48.581800, 7.750800, 190.0),
    ("Lille", 50.629200, 3.057300, 70.0),
    ("Marseille, Notre-Dame de la Garde", 43.284000, 5.371000, 200.0),
    ("Toulouse", 43.604700, 1.444200, 190.0),
    ("Bordeaux", 44.837800, -0.579200, 60.0),
    ("Lyon, Fourviere", 45.762300, 4.822700, 340.0),
    ("Nantes", 47.218400, -1.553600, 60.0),
    ("Chamonix", 45.923700, 6.869400, 1080.0),
    ("Mont Ventoux", 44.173900, 5.278800, 1960.0),
    ("Pic du Midi de Bigorre", 42.936400, 0.142200, 2930.0),
    ("Perpignan", 42.698600, 2.895400, 80.0),
    ("Nice", 43.710200, 7.262000, 60.0),
    ("Cherbourg", 49.633700, -1.622200, 60.0),
    ("Dunkirk", 51.034400, 2.376800, 50.0),
    ("Clermont-Ferrand, Puy de Dome", 45.772200, 2.964400, 1510.0),
    ("Dijon", 47.322000, 5.041500, 290.0),
    ("Sete", 43.403000, 3.697000, 60.0),
    ("Biarritz", 43.483200, -1.558600, 70.0),
]


def row(inp, value, source):
    return {
        "input": inp,
        "expect": {"ok": True, "result.converted.value": value},
        "source": source,
        "sourceVersion": "PROJ 9.9.0; IGN RAF20 (fr_ign_RAF20.tif)",
        "tolerance": {"result.converted.value": {"abs": 1e-5}},
    }


def main(out):
    rows = [row({"lat": 48.85, "lon": 2.35, "height": 150}, cct(48.85, 2.35, 150),
                "PROJ 9.9.0 vgridshift applying fr_ign_RAF20.tif at 48°51'N 2°21'E: ellipsoidal to IGN69")]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": h}, cct(la, lo, h),
                        f"PROJ 9.9.0 vgridshift applying fr_ign_RAF20.tif: {name}, ellipsoidal to IGN69"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": h, "from": "orthometric"}, cct(la, lo, h, inverse=True),
                        f"PROJ 9.9.0 vgridshift in reverse applying fr_ign_RAF20.tif: {name}, IGN69 to ellipsoidal"))
    # A grid node, where no interpolation happens: 47°N 1°E.
    rows.append(row({"lat": 47.0, "lon": 1.0, "height": 0}, cct(47.0, 1.0, 0),
                    "PROJ 9.9.0 vgridshift applying fr_ign_RAF20.tif at the node 47°N 1°E"))
    rows.append({
        "input": {"lat": 42.15, "lon": 9.0, "height": 100},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "RAF20 stops at 8.5°E; central Corsica, at 42°09'N 9°E, is outside it and has its own grid",
        "sourceVersion": "IGN RAF20",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
