#!/usr/bin/env python3
"""Golden vectors for geodesy.height.ausgeoid2020 (add-international-grids,
geodesy/national-grids, "GDA2020 and AUSGeoid2020").

The oracle is PROJ 9.9.0's vgridshift applying au_ga_AUSGeoid2020_20180201.tif,
the same Geoscience Australia grid the tiles are packed from (pinned in
tools/data/height-tiles-assets.mjs): H = h - N forward, h = H + N in reverse.
Near the shore PROJ leaves out the offshore no-data nodes and reweights the
rest; the coastal rows pin that. GA prints no worked point; its own NTv2 file
agrees with PROJ-data's node for node (see the derivation note).

    gen_ausgeoid2020.py GRID_TIF OUT.jsonl
"""
import json
import subprocess
import sys

TIF = sys.argv[1]
SRC = "PROJ 9.9.0; GA AUSGeoid2020 (au_ga_AUSGeoid2020_20180201.tif)"


def cct(lat, lon, h, inverse=False):
    args = ["cct", "-d", "6"] + (["-I"] if inverse else []) + ["+proj=vgridshift", f"+grids={TIF}"]
    out = subprocess.run(args, input=f"{lon} {lat} {h} 0\n", check=True, capture_output=True,
                         text=True).stdout.split()
    return float(out[2])


PLACES = [
    ("Sydney Opera House", -33.856800, 151.215300, 20.0),
    ("Melbourne, Flinders Street", -37.818300, 144.966800, 30.0),
    ("Brisbane", -27.469800, 153.025100, 40.0),
    ("Perth", -31.950500, 115.860500, 10.0),
    ("Adelaide", -34.928500, 138.600700, 50.0),
    ("Hobart", -42.882100, 147.327200, 20.0),
    ("Darwin", -12.463400, 130.845600, 30.0),
    ("Alice Springs", -23.698000, 133.880700, 600.0),
    ("Cairns", -16.918600, 145.778100, 20.0),
    ("Broome", -17.955100, 122.239300, 20.0),
    ("Uluru", -25.344400, 131.036900, 860.0),
    ("Mount Kosciuszko summit", -36.455900, 148.263500, 2228.0),
    ("Townsville", -19.258900, 146.816900, 20.0),
    ("Kalgoorlie", -30.748900, 121.465800, 380.0),
    ("Mount Isa", -20.725600, 139.492700, 360.0),
    ("Thursday Island", -10.580000, 142.220000, 20.0),
    ("Christmas Island, Flying Fish Cove", -10.421000, 105.679000, 20.0),
    ("Cocos (Keeling) Islands, West Island", -12.188000, 96.830000, 10.0),
    ("Launceston", -41.433200, 147.144100, 20.0),
    ("Esperance", -33.861300, 121.891900, 20.0),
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
    rows = [row({"lat": -35.3081, "lon": 149.1245, "height": 600}, cct(-35.3081, 149.1245, 600),
                "PROJ 9.9.0 vgridshift applying au_ga_AUSGeoid2020_20180201.tif at Parliament House, Canberra: ellipsoidal to AHD")]
    for name, la, lo, h in PLACES:
        rows.append(row({"lat": la, "lon": lo, "height": h}, cct(la, lo, h),
                        f"PROJ 9.9.0 vgridshift applying au_ga_AUSGeoid2020_20180201.tif: {name}, ellipsoidal to AHD"))
    for name, la, lo, h in PLACES[:6]:
        rows.append(row({"lat": la, "lon": lo, "height": h, "from": "orthometric"}, cct(la, lo, h, inverse=True),
                        f"PROJ 9.9.0 vgridshift in reverse applying au_ga_AUSGeoid2020_20180201.tif: {name}, AHD to ellipsoidal"))
    # Tile corners and edges: 30°S 140°E where four tiles meet, 20°S 130°E,
    # and 25°S on the 120°E edge.
    for la, lo in [(-30.0, 140.0), (-20.0, 130.0), (-25.0, 120.0)]:
        rows.append(row({"lat": la, "lon": lo, "height": 0}, cct(la, lo, 0),
                        f"PROJ 9.9.0 vgridshift applying au_ga_AUSGeoid2020_20180201.tif on a tile edge at {-la}°S {lo}°E"))
    # One arc-minute off Fraser Island's coast, where one of the four nodes
    # is offshore and has no value: PROJ leaves it out and reweights the
    # other three, and so does the tool.
    rows.append(row({"lat": -24.74, "lon": 153.74, "height": 0}, cct(-24.74, 153.74, 0),
                    "PROJ 9.9.0 vgridshift applying au_ga_AUSGeoid2020_20180201.tif at 24.74°S 153.74°E, beside a no-data node"))
    rows.append({
        "input": {"lat": -30.0, "lon": 160.0, "height": 0},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "The Tasman Sea at 30°S 160°E: AUSGeoid2020 has no value offshore, and PROJ 9.9.0 refuses it too",
        "sourceVersion": "GA AUSGeoid2020 as PROJ-data distributes it",
        "tolerance": {},
    })
    rows.append({
        "input": {"lat": -41.29, "lon": 174.78, "height": 0},
        "expect": {"ok": False, "error.code": "OUT_OF_DOMAIN"},
        "source": "Wellington, New Zealand, at 174.78°E is past AUSGeoid2020's east edge at 173.98°E",
        "sourceVersion": "GA AUSGeoid2020 as PROJ-data distributes it",
        "tolerance": {},
    })
    with open(out, "w") as f:
        f.write("\n".join(json.dumps({"id": f"v{i:03d}", **r}, ensure_ascii=False,
                                     separators=(",", ":")) for i, r in enumerate(rows, 1)) + "\n")


if __name__ == "__main__":
    main(sys.argv[2])
