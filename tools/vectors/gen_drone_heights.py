#!/usr/bin/env python3
"""Appends golden vectors for the drone tools' typed heights:

- drone.mission.terrain-following: height = DEM ground + height over the
  ground + clearance margin, above sea level; minus the takeoff elevation
  above takeoff; plus the EGM96 geoid height N above the ellipsoid.
- drone.photogrammetry.terrain-overlap with a DEM profile: the highest sample
  above takeoff into o_t = 1 - (1 - o) h / (h - t) (Pryor 1959).
- drone.ops.part107-altitude and structure-altitude with a site: the HAE limit
  is the MSL limit plus EGM96 N at the site.

N comes from GeographicLib's GeoidEval (egm96-15, its default cubic
interpolation), an independent program reading the same grid file, at its
printed 0.1 mm. Everything else is arithmetic here, without the core.

Published vectors are frozen: this script only appends ids that are not in
the file yet, so re-running it changes nothing.

    python3 tools/vectors/gen_drone_heights.py
"""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GRID_DIR = ROOT / "assets/data/egm96-15/2009-08-29"
FT = 0.3048
TIGHT = {"rel": 1e-9, "abs": 1e-9}
GEOID_M = {"abs": 0.001}  # GeoidEval prints N to 0.1 mm
GEOID_FT = {"abs": 0.001 / FT}

FOLLOW_SRC = "Height = DEM ground + height over the ground + clearance margin (add-drone-suite mission-patterns spec), evaluated in Python (tools/vectors/gen_drone_heights.py)"
FOLLOW_HAE_SRC = "Height = DEM ground + height + margin + EGM96 N, with N from GeographicLib GeoidEval (egm96-15, cubic) (tools/vectors/gen_drone_heights.py)"
PROFILE_SRC = "Overlap at the highest profile sample, o_t = 1 - (1 - o) h / (h - t) (Pryor 1959, HRB Bulletin 228, pp. 36-37), evaluated in Python (tools/vectors/gen_drone_heights.py)"
PART107_SRC = "14 CFR 107.51(b) limit plus ground elevation, and EGM96 N at the site from GeographicLib GeoidEval (egm96-15, cubic) (tools/vectors/gen_drone_heights.py)"


def geoid(lat, lon):
    out = subprocess.run(
        ["GeoidEval", "-n", "egm96-15", "-d", str(GRID_DIR)],
        input=f"{lat} {lon}\n", capture_output=True, text=True, check=True,
    ).stdout.split()
    return float(out[0])


def append(tool, vectors):
    path = ROOT / "core/vectors" / f"{tool}.jsonl"
    lines = path.read_text().splitlines() if path.exists() else []
    seen = [json.loads(l) for l in lines if l.strip()]
    keys = {json.dumps(v["input"], sort_keys=True) for v in seen}
    n = len(seen)
    added = 0
    with path.open("a") as f:
        for v in vectors:
            if json.dumps(v["input"], sort_keys=True) in keys:
                continue
            n += 1
            f.write(json.dumps({"id": f"v{n:03d}", **v}, ensure_ascii=False, separators=(",", ":")) + "\n")
            added += 1
    print(f"{tool}: {added} appended, {n} total")


# ------------------------------------------------------------ terrain following

RIDGE = [(39.74, -105.25, 1810.0), (39.74, -105.245, 1862.0), (39.74, -105.24, 1905.0), (39.74, -105.235, 1871.0)]


def follow_input(pts, agl, **extra):
    return {
        "waypoints": [{"lat": la, "lon": lo, "ground": f"{g} m"} for la, lo, g in pts],
        "height_agl": agl,
        "dem_name": extra.pop("dem_name", "Copernicus GLO-30"),
        "dem_accuracy": extra.pop("dem_accuracy", "4 m"),
        "surface_model_acknowledged": "yes",
        **extra,
    }


def follow(pts, agl_m, margin=15.0, ref="msl", takeoff=None, agl=None, **extra):
    inp = follow_input(pts, agl or f"{agl_m} m", **extra)
    if margin != 15.0 or "clearance_margin" in extra:
        inp["clearance_margin"] = f"{margin} m"
    if ref != "msl":
        inp["output_reference"] = ref
    if takeoff is not None:
        inp["takeoff_elevation"] = f"{takeoff} m"
    if ref == "hae":
        offs = [geoid(la, lo) for la, lo, _ in pts]
    elif ref == "takeoff":
        offs = [-takeoff] * len(pts)
    else:
        offs = [0.0] * len(pts)
    hs = [g + agl_m + margin + o for (_, _, g), o in zip(pts, offs)]
    tol = GEOID_M if ref == "hae" else TIGHT
    expect = {"result.highest.value": max(hs), "result.lowest.value": min(hs),
              "result.clearance_margin.value": margin, "ok": True}
    for i, h in enumerate(hs):
        expect[f"result.waypoints.{i}.height.value"] = h
    expect["result.waypoints.0.reference"] = ref
    return {"input": inp, "expect": expect, "source": FOLLOW_HAE_SRC if ref == "hae" else FOLLOW_SRC,
            "sourceVersion": "GeographicLib GeoidEval 2.7, egm96-15 (2009-08-29)" if ref == "hae" else "add-drone-suite spec, 2026-12-14",
            "tolerance": {k: tol for k in expect if k.startswith("result.") and k.endswith(".value")}}


def fail(inp, field=None):
    e = {"ok": False, "error.code": "INVALID_INPUT"}
    if field:
        e["error.field"] = field
    return {"input": inp, "expect": e, "source": FOLLOW_SRC, "sourceVersion": "add-drone-suite spec, 2026-12-14", "tolerance": {}}


def follow_vectors():
    v = [
        follow(RIDGE, 80),  # the spec scenario, 15 m default margin
        follow(RIDGE, 80, margin=0.0),  # DEM + 80 m exactly
        follow(RIDGE, 80, ref="hae"),
        follow(RIDGE, 80, ref="takeoff", takeoff=1810.0),
        follow(RIDGE, 120, margin=25.0),
        follow(RIDGE, 0, agl="0 ft", margin=15.0),
        follow(RIDGE, 400 * FT, agl="400 ft"),
        follow([(46.5, 7.9, 3200.0), (46.51, 7.91, 2890.0), (46.52, 7.92, 3410.0)], 60, ref="hae"),  # Alps
        follow([(-33.9, 18.4, 120.0), (-33.91, 18.41, 260.0)], 100, ref="hae"),  # Cape Town
        follow([(64.1, -21.9, 30.0), (64.11, -21.89, 85.0), (64.12, -21.88, 12.0)], 50, ref="hae"),  # Reykjavik
        follow([(0.0, 179.999, 5.0), (0.0, -179.999, 8.0)], 40, ref="hae"),  # across the antimeridian
        follow([(31.5, 35.4, -390.0), (31.51, 35.41, -350.0)], 70),  # below sea level, Dead Sea
        follow([(27.98, 86.92, 8000.0)], 30, ref="takeoff", takeoff=7900.0),
        follow([(40.0, -105.0, 1600.0)] * 3, 80, ref="takeoff", takeoff=1650.0),
        follow(RIDGE, 80, dem_name="USGS 3DEP 1/3 arc-second", dem_accuracy="1 m"),
        follow([(39.74, -105.25 + 0.001 * i, 1800.0 + 7.0 * i) for i in range(30)], 90, margin=10.0),
        fail({**follow_input(RIDGE, "80 m"), "surface_model_acknowledged": None}),
        fail({**follow_input(RIDGE, "80 m"), "output_reference": "takeoff"}, "/takeoff_elevation"),
        fail({**follow_input(RIDGE, "80 m"), "clearance_margin": "-1 m"}, "/clearance_margin"),
        fail(follow_input(RIDGE, "-5 m"), "/height_agl"),
        fail(follow_input([(91.0, 0.0, 10.0)], "80 m"), "/waypoints/0/lat"),
        fail(follow_input([(10.0, 0.0, 12000.0)], "80 m"), "/waypoints/0/ground"),
        fail({**follow_input(RIDGE, "80 m"), "dem_name": "   "}, "/dem_name"),
        # 2026-12-14: the takeoff elevation is held to the ground's -500 to 9,000 m.
        follow([(31.5, 35.4, -390.0), (31.51, 35.41, -350.0)], 70, ref="takeoff", takeoff=-420.0),  # Dead Sea shore
        fail({**follow_input(RIDGE, "80 m"), "output_reference": "takeoff", "takeoff_elevation": "9001 m"}, "/takeoff_elevation"),
        fail({**follow_input(RIDGE, "80 m"), "output_reference": "takeoff", "takeoff_elevation": "-501 m"}, "/takeoff_elevation"),
    ]
    # A missing acknowledgment is a missing required input.
    v[16]["input"].pop("surface_model_acknowledged")
    return v


# ------------------------------------------------------------ terrain overlap profile

def overlap(h, t, o):
    return 100 * (1 - (1 - o / 100) * h / (h - t))


def profile_vec(h, profile, front, side=None, takeoff=None, target=None):
    inp = {"height": f"{h} m", "terrain_profile": [
        ({"distance": f"{d} m"} if d is not None else {}) | {"elevation": f"{e} m"} for d, e in profile]}
    if takeoff is not None:
        inp["takeoff_elevation"] = f"{takeoff} m"
    inp["front_overlap"] = front
    if side is not None:
        inp["side_overlap"] = side
    if target is not None:
        inp["target_overlap"] = target
    base = takeoff or 0.0
    best = max(range(len(profile)), key=lambda i: (profile[i][1], -i))
    t = profile[best][1] - base
    e = {"result.effective_height.value": h - t, "result.front_overlap_worst": overlap(h, t, front),
         "result.highest_terrain_used.value": t}
    if side is not None:
        e["result.side_overlap_worst"] = overlap(h, t, side)
    if profile[best][0] is not None:
        e["result.highest_at.value"] = profile[best][0]
    e["ok"] = True
    return {"input": inp, "expect": e, "source": PROFILE_SRC, "sourceVersion": "Bulletin 228 (1959)",
            "tolerance": {k: TIGHT for k in e if k.startswith("result.")}}


def profile_vectors():
    ridge = [(0, 1600), (200, 1618), (400, 1645), (600, 1631), (800, 1607)]
    return [
        profile_vec(120, ridge, 80, 70, takeoff=1600, target=70),
        profile_vec(100, [(0, 0), (100, 10), (250, 40), (400, 25)], 75, 65),  # the hill scenario as a profile
        profile_vec(100, [(None, 12), (None, 40), (None, 3)], 75),
        profile_vec(150, [(0, 300), (500, 280), (1000, 260)], 80, 70, takeoff=310),  # all below takeoff
        profile_vec(90, [(0, 50), (10, 50), (20, 49)], 70),  # a tie keeps the first
        profile_vec(200, [(i * 30, 1000 + 40 * __import__("math").sin(i / 5)) for i in range(60)], 80, 60, takeoff=1000),
        {"input": {"height": "100 m", "highest_terrain": "40 m", "terrain_profile": [{"elevation": "30 m"}], "front_overlap": 75},
         "expect": {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/terrain_profile"}, "source": PROFILE_SRC,
         "sourceVersion": "Bulletin 228 (1959)", "tolerance": {}},
        {"input": {"height": "100 m", "front_overlap": 75},
         "expect": {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/highest_terrain"}, "source": PROFILE_SRC,
         "sourceVersion": "Bulletin 228 (1959)", "tolerance": {}},
        {"input": {"height": "100 m", "terrain_profile": [{"elevation": "1700 m"}], "takeoff_elevation": "1600 m", "front_overlap": 75},
         "expect": {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/terrain_profile"}, "source": PROFILE_SRC,
         "sourceVersion": "Bulletin 228 (1959)", "tolerance": {}},
    ]


# ------------------------------------------------------------ Part 107 HAE by EGM96

def part107(lat, lon, ground_ft, structure=None, geoid_m=None):
    inp = {}
    agl = 400.0
    if structure:
        sh, sd = structure
        inp["structure_height"] = f"{sh} ft"
        inp["structure_distance"] = f"{sd} ft"
        agl = max(sh + 400.0, 400.0) if sd <= 400 else 400.0
    inp["ground_elevation"] = f"{ground_ft} ft"
    if geoid_m is not None:
        inp["geoid_height"] = f"{geoid_m} m"
    inp["lat"], inp["lon"] = lat, lon
    n = geoid_m if geoid_m is not None else geoid(lat, lon)
    msl = ground_ft + agl
    e = {"result.max_agl.value": agl, "result.max_msl.value": msl, "result.max_hae.value": msl + n / FT, "ok": True}
    tol = {"result.max_agl.value": TIGHT, "result.max_msl.value": TIGHT,
           "result.max_hae.value": TIGHT if geoid_m is not None else GEOID_FT}
    return {"input": inp, "expect": e, "source": PART107_SRC,
            "sourceVersion": "eCFR 14 CFR 107.51, last amended 2016-12-30; GeographicLib GeoidEval 2.7, egm96-15 (2009-08-29)",
            "tolerance": tol}


def part107_vectors(structure_only=False):
    sites = [(39.7392, -104.9903, 5280.0), (46.8523, -121.7603, 5400.0), (21.3069, -157.8583, 20.0),
             (-33.8688, 151.2093, 100.0), (61.2181, -149.9003, 100.0)]
    out = []
    for i, (la, lo, g) in enumerate(sites):
        s = (300.0, 200.0) if structure_only or i % 2 else None
        out.append(part107(la, lo, g, s))
    out.append(part107(39.7392, -104.9903, 5280.0, (300.0, 200.0), geoid_m=-17.0))  # an entered N wins
    lon_only = {"ground_elevation": "5280 ft", "lon": -104.9903}
    if structure_only:
        lon_only |= {"structure_height": "300 ft", "structure_distance": "200 ft"}
    out.append({"input": lon_only, "expect": {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/lat"},
                "source": PART107_SRC, "sourceVersion": "eCFR 14 CFR 107.51, last amended 2016-12-30", "tolerance": {}})
    return out


if __name__ == "__main__":
    append("drone.mission.terrain-following", follow_vectors())
    append("drone.photogrammetry.terrain-overlap", profile_vectors())
    append("drone.ops.part107-altitude", part107_vectors())
    append("drone.ops.structure-altitude", part107_vectors(structure_only=True))
