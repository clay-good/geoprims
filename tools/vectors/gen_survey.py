#!/usr/bin/env python3
"""Golden vectors for survey.* by direct evaluation of the textbook formulas
(Ghilani & Wolf, Elementary Surveying, 16th ed., 2021, the edition the tools
cite; Stem 1990, NOAA Manual NOS
NGS 5), plus the add-survey-suite spec scenarios."""
import json
import math
import random
import sys
from pathlib import Path

# Vectors published before 2026-12-14 carry "Ghilani & Wolf 2018" and "15th
# edition (2018)"; they are frozen as published. The tools and the sources
# ledger cite the 16th edition (2021), whose chapters keep the 15th's numbers.
SRC = "Surveying formulas (Ghilani & Wolf 2021) evaluated in Python (tools/vectors/gen_survey.py)"
VER = "16th edition (2021)"
SPEC = "add-survey-suite scenarios"
USGS_TRIG = "USGS Techniques and Methods 11-D3, section 5 example reduction table"
USGS_TRIG_VER = "2020"
USGS_CURVATURE = "USGS Techniques and Methods 11-D3, equation 10 and table 4"
FHWA_GRADE = "Federal Highway Administration, Noise Barrier Design: Terminology, Grade"
FHWA_GRADE_VER = "Web page read 2026-10-13"
FHWA_SIGHT = "Federal Highway Administration, FHWA-HRT-04-103, chapter 7, table 20"
FHWA_SIGHT_VER = "October 2004"
GHILANI_UNEQUAL = "Ghilani and Wolf, Elementary Surveying, 15th edition, solution 25.15"
GHILANI_UNEQUAL_VER = "15th edition (2015)"
WALLA_TRAVERSE = "Yaw, Surveying - Traverse Closure, Walla Walla University, section 3.1 and table 1"
WALLA_TRAVERSE_VER = "June 27, 2019"
FT = 0.3048
YD3_FT3 = 27.0


def vec(i, inp, exp, src=SRC, ver=VER, rel=1e-12):
    e = dict(exp)
    e.setdefault("ok", True)
    tol = {k: {"rel": rel, "abs": 1e-9} for k, v in e.items() if isinstance(v, float)}
    return {"id": f"v{i:03d}", "input": inp, "expect": e, "source": src, "sourceVersion": ver, "tolerance": tol}


def dms(angle):
    s = round(angle * 3600)
    return f"{s // 3600}°{s % 3600 // 60:02d}'{s % 60:02d}\""


def bearing(az):
    az %= 360
    if az <= 90:
        return f"N {dms(az)} E"
    if az <= 180:
        return f"S {dms(180 - az)} E"
    if az <= 270:
        return f"S {dms(az - 180)} W"
    return f"N {dms(360 - az)} W"


def parse_direction(text):
    value = text.strip().upper()
    first, last = value[0], value[-1]
    quadrant = first in "NS" and last in "EW"
    body = value[1:-1] if quadrant else value
    scale = 1.0
    for suffix in ("GON", "GRAD", "G"):
        if body.endswith(suffix):
            body = body[:-len(suffix)]
            scale = 0.9
            break
    parts = body.replace("°", " ").replace("'", " ").replace('"', " ").replace("-", " ").split()
    angle = sum(float(part) / 60 ** i for i, part in enumerate(parts)) * scale
    if not quadrant:
        return angle % 360.0
    return {
        ("N", "E"): angle,
        ("S", "E"): 180.0 - angle,
        ("S", "W"): 180.0 + angle,
        ("N", "W"): 360.0 - angle,
    }[(first, last)] % 360.0


def direction_parse():
    cases = [
        ("N 0 E", 0.0), ("N 45 E", 45.0), ("N 90 E", 90.0),
        ("S 90 E", 90.0), ("S 44°30'00\" E", 135.5), ("S 0 E", 180.0),
        ("S 0 W", 180.0), ("S 44-30-00 W", 224.5), ("S 90 W", 270.0),
        ("N 90 W", 270.0), ("N 10°15'30\" W", 349.7416666666667),
        ("N 0 W", 0.0), ("224°30'", 224.5), ("359.999", 359.999),
        ("360", 0.0), ("0", 0.0), ("100 gon", 90.0), ("200g", 180.0),
        ("300 grad", 270.0), ("400 gon", 0.0), ("123.4567 gon", 111.11103),
    ]
    out = []
    for i, (text, az) in enumerate(cases, 1):
        inp = {"direction": text, "reference": ["grid", "geodetic", "assumed"][i % 3]}
        out.append(vec(i, inp, {
            "result.azimuth.value": float(az),
            "result.gons.value": float(az / 0.9),
            "result.reference": inp["reference"],
        }, src="Ghilani and Wolf, Elementary Surveying, direction notation and azimuth conversion", ver="16th edition (2021)"))
    for text in ("N 95 E", "S W", "401 gon", "361", "not a direction"):
        out.append(vec(len(out) + 1, {"direction": text}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    return out


def azimuth_bearing():
    rows = direction_parse()
    primary = rows.pop(10)
    rows.insert(0, primary)
    for i, row in enumerate(rows, 1):
        row["id"] = f"v{i:03d}"
    return rows


def deflection_angle():
    cases = [
        ("S 30 W", "N 80 E", "shortest", 50.0, 50.0, "right"),
        ("N 10 E", "S 40 E", "shortest", 50.0, -50.0, "left"),
        ("S 30 W", "N 80 E", "left", 310.0, -310.0, "left"),
        ("N 10 E", "S 40 E", "right", 310.0, 310.0, "right"),
        ("S 0 W", "N 0 E", "shortest", 0.0, 0.0, "straight"),
        ("N 0 E", "N 0 E", "shortest", 180.0, 180.0, "reverse"),
        ("270", "100 gon", "shortest", 0.0, 0.0, "straight"),
        ("90", "270", "shortest", 0.0, 0.0, "straight"),
        ("45", "225", "shortest", 0.0, 0.0, "straight"),
        ("225", "45", "shortest", 0.0, 0.0, "straight"),
        ("N 45 W", "S 15 W", "shortest", 60.0, 60.0, "right"),
        ("N 45 W", "S 75 E", "shortest", 30.0, -30.0, "left"),
        ("359", "181", "shortest", 2.0, 2.0, "right"),
        ("1", "179", "shortest", 2.0, -2.0, "left"),
        ("100 gon", "200 gon", "shortest", 90.0, -90.0, "left"),
        ("300 gon", "200 gon", "shortest", 90.0, 90.0, "right"),
        ("S 20°15'30\" E", "N 40°45'30\" E", "shortest", 61.01666666666665, 61.01666666666665, "right"),
        ("S 20°15'30\" W", "N 40°45'30\" W", "shortest", 61.01666666666665, -61.01666666666665, "left"),
        ("0", "90", "right", 270.0, 270.0, "right"),
        ("0", "90", "left", 90.0, -90.0, "left"),
        ("270", "90", "right", 0.0, 0.0, "straight"),
        ("270", "90", "left", 0.0, 0.0, "straight"),
    ]
    out = []
    for i, (back, fore, convention, magnitude, signed, turn) in enumerate(cases, 1):
        back_az = parse_direction(back)
        tangent = (back_az + 180.0) % 360.0
        inp = {
            "backsight_direction": back,
            "foresight_direction": fore,
            "turn_convention": convention,
            "reference": ["grid", "geodetic", "assumed"][i % 3],
        }
        out.append(vec(i, inp, {
            "result.deflection.value": magnitude,
            "result.signed_deflection.value": signed,
            "result.turn": turn,
            "result.forward_tangent_azimuth.value": tangent,
            "result.foresight_azimuth.value": parse_direction(fore),
            "result.reference": inp["reference"],
        }, src="Ghilani and Wolf, Elementary Surveying, deflection-angle convention", ver="16th edition (2021)"))
    invalid = [
        ({"foresight_direction": "N 10 E"}, "/backsight_direction"),
        ({"backsight_direction": "N 10 E"}, "/foresight_direction"),
        ({"backsight_direction": "N 95 E", "foresight_direction": "N 10 E"}, "/backsight_direction"),
        ({"backsight_direction": "N 10 E", "foresight_direction": "401 gon"}, "/foresight_direction"),
    ]
    for inp, field in invalid:
        out.append(vec(len(out) + 1, inp, {
            "ok": False,
            "error.code": "INVALID_INPUT",
            "error.field": field,
        }, SPEC, "2026"))
    return out


def radial_sideshots():
    out = []

    def add_case(northing, easting, unit_name, shots, source=SRC, version=VER):
        suffix = f" {unit_name}" if unit_name else ""
        rows = []
        expected = {
            "result.count": float(len(shots)),
            "result.station_northing.value": float(northing),
            "result.station_easting.value": float(easting),
        }
        if unit_name:
            expected["result.station_northing.unit"] = unit_name
        for i, (name, direction, distance) in enumerate(shots):
            azimuth = parse_direction(direction)
            angle = math.radians(azimuth)
            rows.append({
                "point": name,
                "direction": direction,
                "distance": f"{distance}{suffix}" if unit_name else distance,
            })
            expected[f"result.points.{i}.point"] = name
            expected[f"result.points.{i}.azimuth.value"] = azimuth
            expected[f"result.points.{i}.distance.value"] = float(distance)
            expected[f"result.points.{i}.northing.value"] = northing + distance * math.cos(angle)
            expected[f"result.points.{i}.easting.value"] = easting + distance * math.sin(angle)
        out.append(vec(len(out) + 1, {
            "station_northing": f"{northing}{suffix}" if unit_name else northing,
            "station_easting": f"{easting}{suffix}" if unit_name else easting,
            "shots": rows,
        }, expected, source, version, rel=1e-11))

    add_case(5000.0, 10000.0, "ft", [
        ("CP 12", "N 35°15'20\" E", 185.42),
        ("EP 4", "S 70°00'00\" E", 240.0),
        ("TBM", "270", 95.5),
    ], SPEC, "2026")
    add_case(1000.0, 2000.0, "m", [
        ("N", "0", 100.0), ("E", "90", 100.0),
        ("S", "180", 100.0), ("W", "270", 100.0),
    ])
    add_case(250000.0, 1500000.0, "ftUS", [
        ("NE", "N 45 E", 141.421356237),
        ("SW", "S 45 W", 141.421356237),
    ])
    add_case(0.0, 0.0, "m", [
        ("G100", "100 gon", 50.0),
        ("G300", "300 gon", 50.0),
    ])
    add_case(500.0, 500.0, "ft", [
        ("NW", "359.75", 400.0),
        ("SE", "180.25", 400.0),
    ])

    rng = random.Random(1204)
    for case in range(15):
        northing = round(rng.uniform(-10000, 900000), 3)
        easting = round(rng.uniform(-10000, 3000000), 3)
        shots = []
        for row in range(1 + case % 5):
            azimuth = round(rng.uniform(0, 360), 8)
            distance = round(rng.uniform(0.01, 5000), 3)
            shots.append((f"P{case + 1}-{row + 1}", str(azimuth), distance))
        add_case(northing, easting, None, shots)

    invalid = [
        ({"station_northing": "0 ft", "station_easting": "0 ft", "shots": [{"point": "A", "direction": "0", "distance": "10 ftUS"}]}, "UNIT_MISMATCH", "/shots/0/distance"),
        ({"station_northing": 0, "station_easting": 0, "shots": [{"point": "A", "direction": "N 95 E", "distance": 10}]}, "INVALID_INPUT", "/shots/0/direction"),
        ({"station_northing": 0, "station_easting": 0, "shots": [{"point": "A", "direction": "0", "distance": 0}]}, "INVALID_INPUT", "/shots/0/distance"),
        ({"station_northing": 0, "station_easting": 0, "shots": [{"point": "A", "direction": "0", "distance": -1}]}, "INVALID_INPUT", "/shots/0/distance"),
        ({"station_northing": 0, "station_easting": 0, "shots": []}, "INVALID_INPUT", None),
    ]
    for inp, code, field in invalid:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def inverse():
    cases = [(1000, 1000, 1100, 1100), (5000, 5000, 4800, 4900), (0, 0, -120.5, 300.25), (250, 800, 900, 100), (10, 10, 10, 20)]
    out = []
    for i, (n1, e1, n2, e2) in enumerate(cases, 1):
        dn, de = n2 - n1, e2 - e1
        az = math.degrees(math.atan2(de, dn)) % 360
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"northing1": n1, "easting1": e1, "northing2": n2, "easting2": e2},
                       {"result.distance.value": math.hypot(dn, de), "result.azimuth.value": float(az), "result.bearing": bearing(az)}, src, ver))
    out.append(vec(6, {"northing1": "0 ft", "easting1": "0 ftUS", "northing2": 1, "easting2": 1}, {"ok": False, "error.code": "UNIT_MISMATCH"}, SPEC, "2026"))
    # University of Memphis CIVL 1112, page 4: the printed latitudes and departures of the five
    # courses, inverted. They are rounded to 0.001 ft, so the course comes back within that rounding.
    for (b_, az, d), (lat, dep) in zip(MEMPHIS_COURSES, MEMPHIS_LATDEP):
        out.append(vec(len(out) + 1, {"northing1": 0, "easting1": 0, "northing2": lat, "easting2": dep},
                       {"result.distance.value": d, "result.azimuth.value": az}, MEMPHIS, MEMPHIS_VER))
        out[-1]["tolerance"] = {"result.distance.value": {"abs": 0.001}, "result.azimuth.value": {"abs": 0.0005}}
    # State-plane-sized coordinates in every quadrant, against Python's atan2 and hypot.
    rng = random.Random(1112)
    for _ in range(10):
        n1, e1 = rng.uniform(1e5, 9e5), rng.uniform(1e6, 3e6)
        n2, e2 = n1 + rng.uniform(-5000, 5000), e1 + rng.uniform(-5000, 5000)
        n1, e1, n2, e2 = (round(x, 3) for x in (n1, e1, n2, e2))
        dn, de = n2 - n1, e2 - e1
        az = math.degrees(math.atan2(de, dn)) % 360
        out.append(vec(len(out) + 1, {"northing1": n1, "easting1": e1, "northing2": n2, "easting2": e2},
                       {"result.distance.value": math.hypot(dn, de), "result.azimuth.value": az, "result.bearing": bearing(az)}, rel=1e-9))
    # Due east and due south, and meters and US survey feet kept in their own unit.
    for i, (n2, e2, az) in enumerate([(0, 250.0, 90.0), (-250.0, 0, 180.0)]):
        out.append(vec(len(out) + 1, {"northing1": 0, "easting1": 0, "northing2": n2, "easting2": e2},
                       {"result.distance.value": 250.0, "result.azimuth.value": az}))
    for u in ("m", "ftUS"):
        out.append(vec(len(out) + 1, {"northing1": f"1000 {u}", "easting1": f"2000 {u}", "northing2": f"1300 {u}", "easting2": f"2400 {u}"},
                       {"result.distance.value": 500.0, "result.distance.unit": u, "result.azimuth.value": math.degrees(math.atan2(400, 300))}))
    return out


def forward():
    cases = [(1000, 1000, "N 45°00'00\" E", 45.0, 141.421356237), (5000, 5000, "S 44°30'00\" W", 224.5, 300.0),
             (0, 0, "S44-30-00W", 224.5, 100.0), (100, 200, "123.25", 123.25, 55.5), (0, 0, "N 10°15'30\" W", 360 - (10 + 15 / 60 + 30 / 3600), 1000.0)]
    out = []
    for i, (n, e, d, az, dist) in enumerate(cases, 1):
        a = math.radians(az)
        out.append(vec(i, {"northing": n, "easting": e, "direction": d, "distance": dist},
                       {"result.northing.value": n + dist * math.cos(a), "result.easting.value": e + dist * math.sin(a)}, rel=1e-11))
    # University of Memphis CIVL 1112, page 4: each course from (0, 0) gives its printed latitude and departure.
    for (b_, az, d), (lat, dep) in zip(MEMPHIS_COURSES, MEMPHIS_LATDEP):
        out.append(vec(len(out) + 1, {"northing": 0, "easting": 0, "direction": b_, "distance": d},
                       {"result.northing.value": lat, "result.easting.value": dep}, MEMPHIS, MEMPHIS_VER))
        out[-1]["tolerance"] = {"result.northing.value": {"abs": 0.0005}, "result.easting.value": {"abs": 0.0005}}
    # Random quadrant bearings to the second from state-plane-sized points, against Python.
    rng = random.Random(2112)
    for _ in range(10):
        n, e = round(rng.uniform(1e5, 9e5), 3), round(rng.uniform(1e6, 3e6), 3)
        deg, mnt, sec = rng.randrange(0, 90), rng.randrange(0, 60), rng.randrange(0, 60)
        ns, ew = rng.choice("NS"), rng.choice("EW")
        q = deg + mnt / 60 + sec / 3600
        az = {("N", "E"): q, ("S", "E"): 180 - q, ("S", "W"): 180 + q, ("N", "W"): 360 - q}[(ns, ew)]
        dist = round(rng.uniform(1, 5000), 3)
        a = math.radians(az)
        out.append(vec(len(out) + 1, {"northing": n, "easting": e, "direction": f"{ns} {deg}-{mnt:02d}-{sec:02d} {ew}", "distance": dist},
                       {"result.northing.value": n + dist * math.cos(a), "result.easting.value": e + dist * math.sin(a)}, rel=1e-11))
    # Decimal azimuths due north and due west, and a point in meters.
    for az, (dn, de) in [("0", (100.0, 0.0)), ("270", (0.0, -100.0))]:
        out.append(vec(len(out) + 1, {"northing": 500, "easting": 500, "direction": az, "distance": 100},
                       {"result.northing.value": 500 + dn, "result.easting.value": 500 + de}))
    out.append(vec(len(out) + 1, {"northing": "100 m", "easting": "200 m", "direction": "N 30-00-00 E", "distance": "50 m"},
                   {"result.northing.value": 100 + 50 * math.cos(math.radians(30)), "result.easting.value": 225.0, "result.northing.unit": "m"}, rel=1e-11))
    return out


# University of Memphis CIVL 1112, Surveying - Traverse Calculations, page 4 table: bearing, azimuth, length, then latitude and departure.
MEMPHIS_COURSES = [("S 6-15 W", 186.25, 189.53), ("S 29-38 E", 180 - (29 + 38 / 60), 175.18), ("N 81-18 W", 360 - 81.3, 197.78),
                   ("N 12-24 W", 360 - 12.4, 142.39), ("N 42-59 E", 42 + 59 / 60, 234.58)]
MEMPHIS_LATDEP = [(-188.403, -20.634), (-152.268, 86.617), (29.916, -195.504), (139.068, -30.576), (171.607, 159.933)]


def traverse_case(courses, method="compass"):
    lat = [d * math.cos(math.radians(a)) for a, d in courses]
    dep = [d * math.sin(math.radians(a)) for a, d in courses]
    sl, sd, total = sum(lat), sum(dep), sum(d for _, d in courses)
    mis = math.hypot(sl, sd)
    exp = {"result.sum_latitudes.value": sl, "result.sum_departures.value": sd, "result.misclosure.value": mis,
           "result.total_length.value": float(total), "result.precision_ratio": total / mis}
    # Adjusted second point.
    if method == "crandall":
        # Weighted least squares holding bearings, solved here as the 2 × 2 normal equations.
        a = sum(l * l / d for l, (_, d) in zip(lat, courses))
        b = sum(l * p / d for l, p, (_, d) in zip(lat, dep, courses))
        c = sum(p * p / d for p, (_, d) in zip(dep, courses))
        det = a * c - b * b
        k1, k2 = (b * sd - c * sl) / det, (b * sl - a * sd) / det
        w = (lat[0] * k1 + dep[0] * k2) / courses[0][1]
        cl, cd = lat[0] * w, dep[0] * w
        exp["result.adjusted.1.distance.value"] = courses[0][1] * (1 + w)
    elif method == "compass":
        cl, cd = -sl * courses[0][1] / total, -sd * courses[0][1] / total
    else:
        cl = -sl * abs(lat[0]) / sum(abs(x) for x in lat)
        cd = -sd * abs(dep[0]) / sum(abs(x) for x in dep)
    exp["result.adjusted.1.northing.value"] = 5000 + lat[0] + cl
    exp["result.adjusted.1.easting.value"] = 5000 + dep[0] + cd
    return exp


def traverse():
    loops = [
        [(0, 300.00), (90, 400.02), (180, 299.95), (270.01, 400.00)],
        [(10.5, 500.0), (100.25, 350.0), (190.6, 499.8), (280.2, 350.3)],
        [(30, 200.0), (150, 200.05), (270.02, 199.9)],
        [(45, 1000.0), (135, 1000.0), (225, 999.7), (315.01, 1000.2)],
        [(0, 100.0), (72, 100.01), (144, 99.98), (216, 100.02), (288.01, 100.0)],
    ]
    out = []
    for i, loop in enumerate(loops, 1):
        method = "transit" if i == 4 else "compass"
        inp = {"courses": [{"direction": str(a), "distance": d} for a, d in loop], "adjustment": method}
        exp = traverse_case(loop, method)
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        if i == 1:
            exp["result.precision"] = "1:11,525"
        out.append(vec(i, inp, exp, src, ver, rel=1e-9))
    out.append(vec(6, {"courses": [{"direction": "0", "distance": 100}, {"direction": "180", "distance": 100}]},
                   {"meta.warnings.0.code": "PERFECT_CLOSURE", "result.precision": "perfect"}, SPEC, "2026"))
    for k, loop in enumerate(MORE_LOOPS):
        method = ["compass", "transit"][k % 2]
        out.append(vec(len(out) + 1, {"courses": [{"direction": str(a), "distance": d} for a, d in loop], "adjustment": method},
                       traverse_case(loop, method), SRC, VER, rel=1e-9))
    # University of Memphis CIVL 1112, Surveying - Traverse Calculations: two published closures and the compass-rule balanced table.
    memphis = [("S 6-15 W", 189.53), ("S 29-38 E", 175.18), ("N 81-18 W", 197.78), ("N 12-24 W", 142.39), ("N 42-59 E", 234.58)]
    exp = {"result.precision": "1:5,175", "result.misclosure.value": 0.182, "result.sum_latitudes.value": -0.079,
           "result.sum_departures.value": -0.163, "result.total_length.value": 939.46}
    # Balanced latitudes and departures accumulated from (0, 0): B, C, D, E.
    for n, (lat, dep) in enumerate([(-188.388, -20.601), (-340.641, 66.047), (-310.708, -129.423), (-171.628, -159.974)], 1):
        exp[f"result.adjusted.{n}.northing.value"] = lat
        exp[f"result.adjusted.{n}.easting.value"] = dep
    out.append(vec(len(out) + 1, {"courses": [{"direction": b, "distance": d} for b, d in memphis], "adjustment": "compass",
                                  "start_northing": 0, "start_easting": 0}, exp, MEMPHIS, MEMPHIS_VER))
    out[-1]["tolerance"] = {k: {"abs": 0.0015} for k in exp if isinstance(exp[k], float)}
    group = [("S 77-10 E", 651.2), ("S 38-43 W", 826.7), ("N 64-09 W", 491.0), ("N 29-16 E", 660.5)]
    out.append(vec(len(out) + 1, {"courses": [{"direction": b, "distance": d} for b, d in group]},
                   {"result.precision": "1:2,083", "result.misclosure.value": 1.262, "result.sum_latitudes.value": 0.601,
                    "result.sum_departures.value": -1.110}, MEMPHIS, MEMPHIS_VER))
    out[-1]["tolerance"] = {k: {"abs": 0.0005} for k in out[-1]["expect"] if isinstance(out[-1]["expect"][k], float)}
    # Crandall rule: the adjusted bearing of each course is the measured one.
    for loop in [loops[1], MORE_LOOPS[0], MORE_LOOPS[10]]:
        exp = traverse_case(loop, "crandall")
        out.append(vec(len(out) + 1, {"courses": [{"direction": str(a), "distance": d} for a, d in loop], "adjustment": "crandall"},
                       exp, SRC, VER, rel=1e-9))
    out.append(vec(len(out) + 1, {"courses": [{"direction": "0", "distance": 100}, {"direction": "180", "distance": 100.02}], "adjustment": "crandall"},
                   {"ok": False, "error.code": "DEGENERATE_GEOMETRY"}, SRC, VER))
    return out


MORE_LOOPS = [
    [(12.25, 250.0), (95.5, 310.2), (170.75, 260.4), (281.0, 290.1)],
    [(0.0, 1500.0), (120.0, 1500.3), (240.01, 1499.8)],
    [(33.3, 88.8), (123.3, 77.7), (213.31, 88.79), (303.3, 77.72)],
    [(5.0, 2640.0), (95.0, 5280.1), (185.0, 2639.7), (275.02, 5280.0)],
    [(60.0, 45.5), (140.0, 60.2), (230.0, 70.1), (320.0, 50.3), (355.0, 20.0)],
    [(18.0, 400.0), (90.0, 250.0), (162.0, 400.2), (234.0, 250.1), (306.0, 330.0)],
    [(270.0, 800.0), (0.0, 600.0), (90.0, 800.1), (180.01, 599.9)],
    [(44.9, 150.0), (134.9, 150.02), (224.9, 149.98), (314.91, 150.0)],
    [(200.0, 333.3), (320.0, 333.4), (80.0, 333.2)],
    [(1.0, 999.99), (89.0, 500.0), (181.0, 1000.03), (269.0, 499.97)],
    [(15.0, 120.0), (75.0, 95.0), (130.0, 140.0), (200.0, 180.0), (260.0, 90.0), (320.0, 110.0)],
    [(350.0, 60.0), (80.0, 60.01), (170.0, 59.99), (260.02, 60.0)],
    [(100.0, 1234.56), (220.0, 1234.5), (340.01, 1234.6)],
    [(7.5, 700.0), (97.5, 350.0), (187.5, 700.05), (277.5, 349.9)],
]
MEMPHIS = "University of Memphis CIVL 1112, Surveying - Traverse Calculations (latitudes and departures example, group example 1)"
MEMPHIS_VER = "course notes, retrieved 2026-09-19"


def named_traverse(method):
    base = [
        [(0, 300.00), (90, 400.02), (180, 299.95), (270.01, 400.00)],
        [(10.5, 500.0), (100.25, 350.0), (190.6, 499.8), (280.2, 350.3)],
        [(30, 200.0), (150, 200.05), (270.02, 199.9)],
        [(45, 1000.0), (135, 1000.0), (225, 999.7), (315.01, 1000.2)],
        [(0, 100.0), (72, 100.01), (144, 99.98), (216, 100.02), (288.01, 100.0)],
    ] + MORE_LOOPS
    memphis = [("S 6-15 W", 189.53), ("S 29-38 E", 175.18), ("N 81-18 W", 197.78),
               ("N 12-24 W", 142.39), ("N 42-59 E", 234.58)]
    primary = {
        "compass": memphis,
        "transit": base[3],
        "crandall": MORE_LOOPS[10],
    }[method]
    cases = [primary] + [case for case in base if case != primary]
    if method != "compass":
        cases.append(memphis)

    out = []
    for i, courses in enumerate(cases):
        numeric = [(parse_direction(str(direction)), distance) for direction, distance in courses]
        inp = {"courses": [{"direction": str(direction), "distance": distance} for direction, distance in courses]}
        exp = traverse_case(numeric, method)
        source, version = SRC, VER
        if method == "compass" and i == 0:
            inp.update({"start_northing": 0, "start_easting": 0})
            exp.update({
                "result.precision": "1:5,175",
                "result.misclosure.value": 0.182,
                "result.sum_latitudes.value": -0.079,
                "result.sum_departures.value": -0.163,
                "result.total_length.value": 939.46,
            })
            for n, (lat, dep) in enumerate([(-188.388, -20.601), (-340.641, 66.047), (-310.708, -129.423), (-171.628, -159.974)], 1):
                exp[f"result.adjusted.{n}.northing.value"] = lat
                exp[f"result.adjusted.{n}.easting.value"] = dep
            source, version = MEMPHIS, MEMPHIS_VER
        row = vec(len(out) + 1, inp, exp, source, version, rel=1e-9)
        if method == "compass" and i == 0:
            row["tolerance"] = {key: {"abs": 0.0015} for key, value in exp.items() if isinstance(value, float)}
        out.append(row)

    invalid = [
        ({"courses": [{"direction": "0", "distance": "10 ft"}, {"direction": "180", "distance": "10 ftUS"}]}, "UNIT_MISMATCH", None),
        ({"courses": [{"direction": "0", "distance": 10}, {"direction": "bad", "distance": 10}]}, "INVALID_INPUT", "/courses/1/direction"),
        ({"courses": [{"direction": "0", "distance": 10}, {"direction": "180", "distance": 0}]}, "INVALID_INPUT", "/courses"),
    ]
    if method == "crandall":
        invalid.append(({"courses": [{"direction": "0", "distance": 100}, {"direction": "180", "distance": 100.02}]}, "DEGENERATE_GEOMETRY", "/courses"))
    for inp, code, field in invalid:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def area():
    polys = [
        [(0, 0), (0, 100), (50, 100), (50, 0)],
        [(1000, 1000), (1200, 1100), (1150, 1400), (900, 1300)],
        [(0, 0), (300, 0), (0, 400)],
        [(5000, 5000), (5000, 5660), (4340, 5660), (4340, 5000)],
        [(10, 10), (20, 50), (60, 70), (80, 30), (40, 0)],
    ]
    out = []
    for i, p in enumerate(polys, 1):
        twice = sum(p[k][1] * p[(k + 1) % len(p)][0] - p[(k + 1) % len(p)][1] * p[k][0] for k in range(len(p)))
        a = abs(twice) / 2
        per = sum(math.hypot(p[(k + 1) % len(p)][0] - p[k][0], p[(k + 1) % len(p)][1] - p[k][1]) for k in range(len(p)))
        exp = {"result.area.value": float(a), "result.acres.value": a / 43560, "result.hectares.value": a * FT * FT / 10000,
               "result.perimeter.value": float(per), "result.orientation": "counterclockwise" if twice > 0 else "clockwise"}
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"points": [{"northing": n, "easting": e} for n, e in p]}, exp, src, ver, rel=1e-11))
    # US survey feet report US survey acres.
    out.append(vec(6, {"points": [{"northing": f"{n} ftUS", "easting": f"{e} ftUS"} for n, e in polys[3]]},
                   {"result.acres.value": 660 * 660 / 43560, "result.acres.unit": "acUS", "meta.warnings.0.code": "LEGACY_UNIT"}, SPEC, "2026", rel=1e-11))
    more = [
        [(0, 0), (0, 208.71), (208.71, 208.71), (208.71, 0)],
        [(100, 100), (340, 180), (520, 90), (610, 400), (300, 520), (80, 330)],
        [(0, 0), (1320, 0), (1320, 1320), (0, 1320)],
        [(5000.25, 3000.5), (5100.75, 3150.25), (4980.5, 3300.0), (4870.0, 3120.75)],
        [(0, 0), (10, 0), (10, 10), (5, 3), (0, 10)],
        [(250000, 1500000), (250400, 1500900), (249700, 1501300), (249300, 1500500)],
        [(0, 0), (2640, 0), (2640, 1320), (1320, 1320), (1320, 2640), (0, 2640)],
        [(12.5, 7.25), (40.0, 3.5), (61.75, 22.0), (55.5, 48.25), (30.0, 60.0), (8.0, 41.5)],
        [(0, 0), (-500, 300), (-200, 900), (400, 700), (600, 100)],
        [(1000, 1000), (1000, 1001), (1001, 1001), (1001, 1000)],
        [(0, 0), (3000, 250), (5200, 2900), (2600, 5400), (-300, 3100)],
        [(33, 44), (133, 44), (133, 144)],
        [(7000, 7000), (7600, 7050), (7650, 7700), (7040, 7640)],
    ]
    for p in more:
        twice = sum(p[k][1] * p[(k + 1) % len(p)][0] - p[(k + 1) % len(p)][1] * p[k][0] for k in range(len(p)))
        a = abs(twice) / 2
        per = sum(math.hypot(p[(k + 1) % len(p)][0] - p[k][0], p[(k + 1) % len(p)][1] - p[k][1]) for k in range(len(p)))
        exp = {"result.area.value": float(a), "result.acres.value": a / 43560, "result.hectares.value": a * FT * FT / 10000,
               "result.perimeter.value": float(per), "result.orientation": "counterclockwise" if twice > 0 else "clockwise"}
        out.append(vec(len(out) + 1, {"points": [{"northing": n, "easting": e} for n, e in p]}, exp, SRC, VER, rel=1e-11))
    # Wikipedia's shoelace example: (1, 6), (3, 1), (7, 2), (4, 4), (8, 5) as (x, y) = (easting, northing) encloses 16.5.
    out.append(vec(len(out) + 1, {"points": [{"easting": x, "northing": y} for x, y in [(1, 6), (3, 1), (7, 2), (4, 4), (8, 5)]]},
                   {"result.area.value": 16.5}, WIKI_SHOELACE, "retrieved 2026-09-19", rel=1e-12))
    return out


def curve_elems(r, d):
    t = math.radians(d) / 2
    return {"tangent": r * math.tan(t), "length": r * 2 * t, "chord": 2 * r * math.sin(t),
            "external": r * (1 / math.cos(t) - 1), "middle_ordinate": r * (1 - math.cos(t))}


def circular():
    out = []
    e = curve_elems(500, 30)
    out.append(vec(1, {"radius": "500 ft", "delta": "30 deg"}, {f"result.{k}.value": v for k, v in e.items()}, SPEC, "2026"))
    # Any two elements: solve from a pair and check the rest.
    pairs = [(800, 42.5, ("tangent", "length")), (1200, 18.25, ("chord", "middle_ordinate")), (300, 75.0, ("external", "radius")), (650, 55.0, ("delta", "length"))]
    for i, (r, d, (a, b)) in enumerate(pairs, 2):
        e = curve_elems(r, d)
        vals = dict(e, radius=r, delta=d)
        inp = {k: (f"{vals[k]} deg" if k == "delta" else vals[k]) for k in (a, b)}
        exp = {f"result.{k}.value": float(v) for k, v in dict(e, radius=r).items()}
        exp["result.delta.value"] = float(d)
        out.append(vec(i, inp, exp, rel=1e-9))
    e = curve_elems(18000 / math.pi / 4, 20)
    out.append(vec(6, {"degree": "4 deg", "delta": "20 deg", "pi_station": "50+00"},
                   {"result.pc_station": station(5000 - e["tangent"]), "result.pt_station": station(5000 - e["tangent"] + e["length"])},
                   "Arc definition D = 18000/(πR) with stationing", VER))
    out.append(vec(7, {"radius": 500, "delta": "30 deg", "tangent": 100}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    more = [(2500, 12.0, ("tangent", "external")), (95.5, 110.0, ("chord", "length")), (4000, 3.5, ("middle_ordinate", "delta")),
            (1432.39, 64.0, ("radius", "middle_ordinate")), (750, 150.0, ("external", "delta")), (210, 88.0, ("length", "radius")),
            (5729.58, 1.0, ("tangent", "delta"))]
    for r, d, (a, b) in more:
        e = curve_elems(r, d)
        vals = dict(e, radius=r, delta=d)
        inp = {k: (f"{vals[k]} deg" if k == "delta" else vals[k]) for k in (a, b)}
        exp = {f"result.{k}.value": float(v) for k, v in dict(e, radius=r).items()}
        exp["result.delta.value"] = float(d)
        out.append(vec(len(out) + 1, inp, exp, rel=1e-9))
    # Chord definition: R = 50 / sin(D/2).
    r = 50 / math.sin(math.radians(12) / 2)
    e = curve_elems(r, 38.5)
    out.append(vec(len(out) + 1, {"degree_chord": "12 deg", "delta": "38.5 deg"}, {f"result.{k}.value": v for k, v in dict(e, radius=r).items()}))
    out.append(vec(len(out) + 1, {"degree_chord": "12 deg", "radius": 400}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    # FM 5-233 chapter 3: PI 18+00, I = 45 deg, D = 15 deg (chord definition), first stake 16+50 after an 8.67 ft subchord, so PC 16+41.33;
    # I = 75 deg, D = 15 deg: T 293.11 and E 99.50 (arc, from its 5,730 ft tables) and T 293.94 and E 99.79 (chord);
    # I = 42 deg 15', D = 5 deg 37': L = 752.23 ft.
    fm = [
        ({"delta": "45 deg", "degree_chord": "15 deg", "pi_station": "18+00"}, {"result.pc_station": "16+41.33"}, {}),
        ({"delta": "75 deg", "degree": "15 deg"}, {"result.tangent.value": 293.11, "result.external.value": 99.50}, {"abs": 0.02}),
        ({"delta": "75 deg", "degree_chord": "15 deg"}, {"result.tangent.value": 293.94, "result.external.value": 99.79}, {"abs": 0.015}),
        ({"delta": "42°15'", "degree": "5°37'"}, {"result.length.value": 752.23}, {"abs": 0.005}),
    ]
    for inp, exp, tol in fm:
        out.append(vec(len(out) + 1, inp, exp, FM5233, FM5233_VER))
        out[-1]["tolerance"] = {k: tol for k in exp if not isinstance(exp[k], str)}
    return out


def station(v, per=100, dec=2):
    whole, rest = divmod(round(v * 10**dec), per * 10**dec)
    return f"{whole}+{rest / 10**dec:0{3 + dec}.{dec}f}"


def vertical():
    cases = [(2, -3, 600, 1000, 100.0), (-4, 2, 400, 2500, 350.0), (1.5, -1.5, 300, 12000, 20.5), (-2, -0.5, 500, 800, 60.0), (3, 1, 200, 1500, 75.25)]
    out = []
    for i, (g1, g2, l, s, y) in enumerate(cases + MORE_VERTICAL, 1):
        a1, a2 = g1 / 100, g2 / 100
        pvc_s, y_pvc = s - l / 2, y - a1 * l / 2
        exp = {"result.pvc_station": station(pvc_s), "result.pvt_station": station(pvc_s + l), "result.pvc_elevation.value": y_pvc,
               "result.pvt_elevation.value": y + a2 * l / 2, "result.k": l / abs(g2 - g1)}
        x = -a1 * l / (a2 - a1)
        if 0 < x < l:
            exp["result.turning_station"] = station(pvc_s + x)
            exp["result.turning_elevation.value"] = y_pvc + a1 * x + (a2 - a1) * x * x / (2 * l)
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"g1": g1, "g2": g2, "length": f"{l} ft", "pvi_station": station(s), "pvi_elevation": f"{y} ft"}, exp, src, ver, rel=1e-11))
    # Indiana DOT Design Manual chapter 44, example 44-3.1 (figure 44-3G). Its printed low-point elevation, 580.33,
    # has an arithmetic slip (500 x 1.75^2 / 800 is 1.914, not 1.545), so only the correct values are pinned.
    out.append(vec(len(out) + 1, {"g1": -1.75, "g2": 2.25, "length": "500 ft", "pvi_station": "13+80", "pvi_elevation": "577.50 ft"},
                   {"result.pvc_station": "11+30.00", "result.pvc_elevation.value": 581.875, "result.pvt_station": "16+30.00",
                    "result.pvt_elevation.value": 583.125, "result.turning_station": "13+48.75", "result.k": 125.0, "result.curve_type": "low"},
                   INDOT, INDOT_VER, rel=1e-12))
    return out


MORE_VERTICAL = [(-3.5, 1.25, 800, 3450, 912.4), (0.8, -2.2, 450, 6800, 1520.75), (-1.0, -3.0, 350, 910, 44.0), (4.5, 0.5, 1000, 22000, 5280.0),
                 (-0.6, 0.9, 250, 125, 10.0), (2.75, -2.75, 900, 15050, 734.6), (-5.0, 3.0, 640, 4000, 250.5), (1.2, 3.4, 300, 700, 88.8),
                 (-2.4, 0.3, 720, 9990, 1001.1), (6.0, -4.0, 1200, 30000, 3000.0), (-0.25, 0.75, 150, 555, 12.34), (3.3, -0.7, 520, 1234, 456.7),
                 (-1.8, 2.6, 660, 7777, 640.0), (0.4, -0.4, 200, 300, 5.0), (-3.0, -0.2, 480, 16000, 2020.2)]
INDOT = "Indiana Department of Transportation, Indiana Design Manual chapter 44, example 44-3.1 (figure 44-3G)"
INDOT_VER = "Chapter 44 (current), retrieved 2026-09-19"
FM5233 = "Headquarters, Department of the Army, FM 5-233 Construction Surveying, chapter 3 (simple curves)"
FM5233_VER = "FM 5-233 (1985)"
WIKI_SHOELACE = "Wikipedia, Shoelace formula (worked example)"


def aea():
    cases = [(120, 180, 100), (0, 250, 50), (340.5, 290.25, 100), (15, 15, 25), (800, 1200, 100)]
    return [vec(i, {"area1": f"{a} ft2", "area2": f"{b} ft2", "length": f"{l} ft"},
                {"result.volume_ft3.value": l * (a + b) / 2, "result.volume.value": l * (a + b) / 2 / YD3_FT3}, SPEC if i == 1 else SRC, "2026" if i == 1 else VER, rel=1e-11)
            for i, (a, b, l) in enumerate(cases, 1)] + aea_more(len(cases))


# LibreTexts, Fundamentals of Transportation, 7.3 Earthwork, Example 1: sections at 0, 50, 100, and 150 m.
LIBRE = "LibreTexts Engineering, Fundamentals of Transportation, section 7.3 Earthwork, Example 1 (computing volume)"
LIBRE_VER = "retrieved 2026-09-24"
YD3_M3 = 0.9144 ** 3


def aea_more(start):
    out = []
    for a, b, l, v in [(40, 42, 50, 2050.0), (42, 19, 50, 1525.0), (19, 34, 50, 1325.0)]:
        out.append(vec(start + len(out) + 1, {"area1": f"{a} m2", "area2": f"{b} m2", "length": f"{l} m"},
                       {"result.volume.value": v / YD3_M3}, LIBRE, LIBRE_VER))
    # The whole 150 m in one span is not the published total (4,900 m3): average end area is not
    # additive across a section whose area is not the average of its neighbors. The sum is pinned above.
    rng = random.Random(1740)
    for _ in range(10):
        a, b = round(rng.uniform(0, 2000), 2), round(rng.uniform(0, 2000), 2)
        l = round(rng.uniform(1, 200), 2)
        out.append(vec(start + len(out) + 1, {"area1": f"{a} ft2", "area2": f"{b} ft2", "length": f"{l} ft"},
                       {"result.volume_ft3.value": l * (a + b) / 2, "result.volume.value": l * (a + b) / 2 / YD3_FT3}, rel=1e-11))
    for a, b, l in [(12.5, 30.0, 20.0), (0.0, 0.0, 10.0)]:
        out.append(vec(start + len(out) + 1, {"area1": f"{a} m2", "area2": f"{b} m2", "length": f"{l} m"},
                       {"result.volume.value": l * (a + b) / 2 / YD3_M3}, rel=1e-11))
    out.append(vec(start + len(out) + 1, {"area1": "100 ft2", "area2": "120 ft2", "length": "0 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    out.append(vec(start + len(out) + 1, {"area1": "-5 ft2", "area2": "120 ft2", "length": "50 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    return out


def prismoidal():
    cases = [(120, 180, 148, 100), (0, 300, 75, 60), (200, 400, 290, 100), (50, 80, 64, 30), (1000, 1500, 1240, 100)]
    out = []
    for i, (a, b, m, l) in enumerate(cases, 1):
        v = l / 6 * (a + 4 * m + b)
        out.append(vec(i, {"area1": f"{a} ft2", "area2": f"{b} ft2", "area_middle": f"{m} ft2", "length": f"{l} ft"},
                       {"result.volume_ft3.value": v, "result.volume.value": v / YD3_FT3, "result.difference.value": (l * (a + b) / 2 - v) / YD3_FT3},
                       SPEC if i == 1 else SRC, "2026" if i == 1 else VER, rel=1e-11))
    out.append(vec(6, {"area1": "120 ft2", "area2": "180 ft2", "area_middle": "150 ft2", "length": "100 ft"},
                   {"meta.warnings.1.code": "PRISMOIDAL_MIDDLE_AREA_AVERAGED"}, SPEC, "2026"))
    return out


def swell():
    cases = [(1000, 25, None, 12, 105), (500, 30, 10, 10, 65), (2400, 15, 8, 14, 198), (120, 40, None, 12, 14), (960, 25, 5, 12, 100)]
    out = []
    for i, (b, s, sh, cap, loads) in enumerate(cases, 1):
        inp = {"bank_volume": f"{b} yd3", "swell": s, "truck_capacity": f"{cap} yd3"}
        exp = {"result.loose_volume.value": b * (1 + s / 100), "result.loads": float(math.ceil(b * (1 + s / 100) / cap - 1e-9))}
        assert exp["result.loads"] == loads, (i, exp)
        if sh is not None:
            inp["shrink"] = sh
            exp["result.compacted_volume.value"] = b * (1 - sh / 100)
        out.append(vec(i, inp, exp, SPEC if i == 1 else SRC, "2026" if i == 1 else VER, rel=1e-11))
    return out


def combined():
    r = 6_372_000.0
    cases = [(0.99991, 1500, 1000), (1.0000234, 5280, 2500.5), (0.9999, 0, 100), (0.99995, -50, 3000), (1.00004, 12000, 750)]
    out = []
    src = "NOAA Manual NOS NGS 5 (Stem 1990), section 4, evaluated in Python"
    for i, (k, h, g) in enumerate(cases, 1):
        ef = r / (r + h * FT)
        out.append(vec(i, {"grid_scale": k, "ellipsoid_height": f"{h} ft", "ground_distance": f"{g} ft"},
                       {"result.elevation_factor": ef, "result.combined_factor": k * ef, "result.grid_distance.value": g * k * ef}, src, "1990", rel=1e-12))
    out.append(vec(6, {"grid_scale": 0.99991, "elevation": "1500 ft"}, {"meta.warnings.0.code": "ORTHOMETRIC_AS_ELLIPSOIDAL"}, SPEC, "2026"))
    more = [(0.9999, 0, 10), (1.0001, 9000, 5000), (0.99996, 3200.5, 1320), (1.00002, 750, 66), (0.999925, 14000, 8000),
            (1.0000076, 420, 300.25), (0.99987, 2100, 12345.678), (1.00003, -200, 45.6)]
    for k, h, g in more:
        ef = r / (r + h * FT)
        out.append(vec(len(out) + 1, {"grid_scale": k, "ellipsoid_height": f"{h} ft", "ground_distance": f"{g} ft"},
                       {"result.elevation_factor": ef, "result.combined_factor": k * ef, "result.grid_distance.value": g * k * ef}, src, "1990"))
    # Orthometric height plus geoid height (h = H + N), in meters.
    for k, h_m, n_m, g in [(0.99995, 250.0, -30.5, 1000.0), (1.00001, 1609.3, -18.2, 2500.0), (0.99992, 12.0, 34.1, 400.0)]:
        ef = r / (r + h_m + n_m)
        out.append(vec(len(out) + 1, {"grid_scale": k, "elevation": f"{h_m} m", "geoid_height": f"{n_m} m", "ground_distance": f"{g} m"},
                       {"result.elevation_factor": ef, "result.combined_factor": k * ef, "result.grid_distance.value": g * k * ef}, src, "1990"))
    # NOAA Manual NOS NGS 5 section 4.4 worked example (Wisconsin south): mean grid scale 1.0000450, H 865 ft,
    # N -100 ft, R 20,906,000 ft; elevation factor 0.9999634, combined factor 1.0000084, and the step 5 grid lengths.
    for ground, grid in [(4805.468, 4805.508), (3963.694, 3963.727), (4966.083, 4966.125), (3501.223, 3501.252), (4466.935, 4466.973)]:
        out.append(vec(len(out) + 1, {"grid_scale": 1.0000450, "elevation": "865 ft", "geoid_height": "-100 ft", "radius": "20906000 ft",
                                      "ground_distance": f"{ground} ft"},
                       {"result.elevation_factor": 0.9999634, "result.combined_factor": 1.0000084, "result.grid_distance.value": grid},
                       "NOAA Manual NOS NGS 5, State Plane Coordinate System of 1983 (Stem), section 4.4 example, steps 4 and 5", "1990"))
        out[-1]["tolerance"] = {"result.elevation_factor": {"abs": 5e-8}, "result.combined_factor": {"abs": 5e-8},
                                "result.grid_distance.value": {"abs": 0.0005}}
    return out


def two_face_mean():
    """Face-left and face-right zeniths: the mean and the index error, by
    integer arcsecond arithmetic rather than the core's degrees."""
    rng = random.Random(44206)
    out = []

    def text(seconds):
        return f"{seconds // 3600}°{seconds % 3600 // 60:02d}'{seconds % 60:02d}\""

    def case(fl_s, fr_s):
        # Twice the mean and twice the index error are whole arcseconds.
        mean2, index2 = fl_s + 1296000 - fr_s, fl_s + fr_s - 1296000
        return ({"zenith": text(fl_s), "zenith_face_right": text(fr_s)},
                {"result.mean_zenith.value": mean2 / 7200, "result.index_error.value": index2 / 2,
                 "result.vertical_angle.value": 90 - mean2 / 7200})

    # The spec scenario: 85°00'10" and 274°59'40" give 85°00'15" and -5".
    inp, exp = case(85 * 3600 + 10, 274 * 3600 + 59 * 60 + 40)
    exp["result.mean_zenith_dms"] = "85°00'15.0\""
    out.append(vec(1, inp, exp, SPEC, "2026"))
    while len(out) < 20:
        zenith = rng.randrange(35 * 3600, 145 * 3600)
        index = rng.randrange(-90, 91)
        pointing = rng.randrange(-4, 5)
        inp, exp = case(zenith + index, 1296000 - zenith + index + pointing)
        out.append(vec(len(out) + 1, inp, exp, rel=1e-12))
    for inp, field in [
        ({"zenith": "274°59'40\"", "zenith_face_right": "85°00'10\""}, "/zenith"),
        ({"zenith": "85°00'10\"", "zenith_face_right": "94°59'50\""}, "/zenith_face_right"),
        ({"zenith": "85°00'10\"", "zenith_face_right": "361"}, "/zenith_face_right"),
    ]:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": "INVALID_INPUT", "error.field": field}, SPEC, "2026"))
    return out


def level_adjust():
    """Level runs that close: the misclosure and its distribution in
    proportion to cumulative distance, or by setups without distances."""
    rng = random.Random(44207)
    out = []

    def build(start, rises, unit_name, distances, loop, error):
        """A book whose true rises are `rises`, with `error` added to the last foresight."""
        book, elev = [{"station": "BM 1"}], start
        observed = [start]
        for i, rise in enumerate(rises):
            bs = round(rng.uniform(0.3, 3.8), 3)
            fs = round(bs - rise + (error if i == len(rises) - 1 else 0.0), 3)
            book[-1]["backsight"] = f"{bs} {unit_name}"
            last = i == len(rises) - 1
            row = {"station": ("BM 1" if loop else "BM 2") if last else f"TP {i + 1}", "foresight": f"{fs} {unit_name}"}
            if distances:
                row["distance"] = f"{distances[i]} {unit_name}"
            book.append(row)
            elev = elev + bs - fs
            observed.append(elev)
        return book, observed

    def expect(observed, known, distances):
        mis = observed[-1] - known
        steps = distances or [1.0] * (len(observed) - 1)
        total, run = sum(steps), 0.0
        e = {"result.misclosure.value": mis}
        for i, step in enumerate(steps, 1):
            run += step
            e[f"result.stations.{i}.elevation.value"] = observed[i]
            e[f"result.stations.{i}.adjusted.value"] = observed[i] - mis * run / total
        return e

    # The primary example: the loop of the level-run page, 0.02 ft low on return.
    loop = [("BM 1", 4.52, None, None), ("TP 1", 6.13, 3.97, 300), ("TP 2", 2.84, 5.26, 280), ("BM 1", None, 4.28, 310)]
    book, elev, observed = [], 100.0, []
    hi = None
    for st, bs, fs, d in loop:
        row = {"station": st}
        if fs is not None:
            elev = hi - fs
            row["foresight"] = f"{fs} ft"
        if bs is not None:
            hi = elev + bs
            row["backsight"] = f"{bs} ft"
        if d is not None:
            row["distance"] = f"{d} ft"
        book.append(row)
        observed.append(elev)
    # The primary example: BM A at 250.000 m to BM B at 247.975 m, closing 44 mm high.
    run = [("BM A", 1.234, None, None), ("TP 1", 2.110, 0.987, 120), ("TP 2", 0.542, 3.004, 95), ("BM B", None, 1.876, 150)]
    run_book = [{"station": st, **({"foresight": f"{fs:.3f} m"} if fs is not None else {}), **({"backsight": f"{bs:.3f} m"} if bs is not None else {}),
                 **({"distance": f"{d} m"} if d is not None else {})} for st, bs, fs, d in run]
    run_observed = [250.0, 250.0 + 1.234 - 0.987, 250.0 + 1.234 - 0.987 + 2.110 - 3.004, 250.0 + 1.234 - 0.987 + 2.110 - 3.004 + 0.542 - 1.876]
    out.append(vec(1, {"start_elevation": "250 m", "end_elevation": "247.975 m", "shots": run_book}, expect(run_observed, 247.975, [120, 95, 150])))
    out.append(vec(2, {"start_elevation": "100.00 ft", "shots": book}, expect(observed, 100.0, [300, 280, 310])))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        legs = rng.randrange(2, 9)
        loop_run = len(out) % 2 == 0
        with_distances = len(out) % 4 != 3
        start = round(rng.uniform(5, 2500), 3)
        rises = [round(rng.uniform(-2.5, 2.5), 3) for _ in range(legs)]
        if loop_run:
            rises[-1] = round(-sum(rises[:-1]), 3)
        distances = [round(rng.uniform(40, 400), 1) for _ in range(legs)] if with_distances else None
        error = round(rng.uniform(-0.03, 0.03), 3)
        book, observed = build(start, rises, unit_name, distances, loop_run, error)
        known = start if loop_run else round(start + sum(rises), 3)
        inp = {"start_elevation": f"{start} {unit_name}", "shots": book}
        if not loop_run:
            inp["end_elevation"] = f"{known} {unit_name}"
        out.append(vec(len(out) + 1, inp, expect(observed, known, distances), rel=1e-9))
    open_run = {"start_elevation": "250 m", "shots": [{"station": "BM A", "backsight": "1.234 m"}, {"station": "TP 1", "foresight": "0.987 m"}]}
    for inp, code, field in [
        (open_run, "INVALID_INPUT", "/end_elevation"),
        ({**open_run, "end_elevation": "250.2 ft", "start_elevation": "250 ftUS"}, "UNIT_MISMATCH", None),
        ({"start_elevation": "100 ft", "end_elevation": "99 ft", "shots": [{"station": "BM 1", "foresight": "1 ft"}, {"station": "TP 1", "foresight": "2 ft"}]},
         "INVALID_INPUT", "/shots/0/backsight"),
    ]:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def rise_run():
    """Two of rise, run, and slope length: the third, and the grade."""
    rng = random.Random(44208)
    out = []

    def expect(rise, run):
        g = rise / run
        return {"result.percent": 100 * g, "result.slope_length.value": math.hypot(rise, run), "result.rise.value": rise,
                "result.run.value": run, "result.degrees.value": math.degrees(math.atan(g)), "result.per_mille": 1000 * g}

    out.append(vec(1, {"rise": "2.5 ft", "run": "30 ft"}, expect(2.5, 30.0)))
    # A 3-4-5 triangle from each pair of sides.
    out.append(vec(2, {"rise": "3 m", "slope_length": "5 m"}, expect(3.0, 4.0)))
    out.append(vec(3, {"run": "4 m", "slope_length": "5 m"}, expect(3.0, 4.0)))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        run = round(rng.uniform(2, 900), 3)
        rise = round(run * rng.uniform(-0.6, 0.6), 3)
        which = len(out) % 3
        if which == 0:
            inp = {"rise": f"{rise} {unit_name}", "run": f"{run} {unit_name}"}
            exp = expect(rise, run)
        elif which == 1:
            slope = round(math.hypot(rise, run), 4)
            inp = {"rise": f"{rise} {unit_name}", "slope_length": f"{slope} {unit_name}"}
            exp = expect(rise, math.sqrt(slope * slope - rise * rise))
        else:
            slope = round(math.hypot(rise, run), 4)
            inp = {"run": f"{run} {unit_name}", "slope_length": f"{slope} {unit_name}"}
            exp = expect(math.sqrt(slope * slope - run * run), run)
        out.append(vec(len(out) + 1, inp, exp, rel=1e-9))
    for inp, code, field in [
        ({"rise": "5 ft"}, "INVALID_INPUT", "/rise"),
        ({"rise": "5 ft", "slope_length": "4 ft"}, "INVALID_INPUT", "/rise"),
        ({"rise": "5 ft", "run": "0 ft"}, "INVALID_INPUT", "/run"),
        ({"rise": "5 ft", "run": "100 ftUS"}, "UNIT_MISMATCH", None),
    ]:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def haul_loads():
    """Bank volume to truck loads, in exact fractions so the round-up is not a float's guess."""
    from fractions import Fraction
    rng = random.Random(44209)
    out = []
    to_m3 = {"yd3": Fraction(9144, 10000) ** 3, "m3": Fraction(1), "ft3": Fraction(3048, 10000) ** 3}

    def case(bank, swell, cap, bank_unit="yd3", cap_unit="yd3"):
        loose = Fraction(str(bank)) * to_m3[bank_unit] * (1 + Fraction(str(swell)) / 100)
        capacity = Fraction(str(cap)) * to_m3[cap_unit]
        loads = math.ceil(loose / capacity)
        last = loose - (loads - 1) * capacity
        return ({"bank_volume": f"{bank} {bank_unit}", "swell": swell, "truck_capacity": f"{cap} {cap_unit}"},
                {"result.loads": float(loads), "result.loose_volume.value": float(loose / to_m3["yd3"]),
                 "result.last_load.value": float(last / to_m3[cap_unit])})

    out.append(vec(1, *case(850, 30, 16)))
    # The spec scenario: 1,000 bank yd3 at 25% swell in 12 yd3 trucks is 105 loads.
    out.append(vec(2, *case(1000, 25, 12), SPEC, "2026"))
    # Exact multiples take no extra truck: 960 yd3 at 25% is exactly 100 loads of 12.
    out.append(vec(3, *case(960, 25, 12)))
    out.append(vec(4, *case(96, 0, 12)))
    while len(out) < 20:
        bank_unit, cap_unit = [("yd3", "yd3"), ("m3", "m3"), ("ft3", "yd3"), ("m3", "yd3")][len(out) % 4]
        bank = round(rng.uniform(20, 60000), 1)
        swell = rng.choice([0, 10, 12.5, 15, 20, 25, 30, 35, 40, 67])
        cap = rng.choice([8, 10, 12, 14, 16, 18, 20, 22.5])
        out.append(vec(len(out) + 1, *case(bank, swell, cap, bank_unit, cap_unit), rel=1e-9))
    for inp, field in [
        ({"bank_volume": "-5 yd3", "swell": 25, "truck_capacity": "12 yd3"}, "/bank_volume"),
        ({"bank_volume": "500 yd3", "swell": 25, "truck_capacity": "0 yd3"}, "/truck_capacity"),
    ]:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": "INVALID_INPUT", "error.field": field}, SPEC, "2026"))
    return out


def four_point_average():
    """Grid cut and fill cell by cell, with transition cells split by depth."""
    rng = random.Random(44210)
    out = []
    to_m = {"ft": FT, "ftUS": 1200 / 3937, "m": 1.0}

    def solve(existing, proposed, cell, unit_name):
        area = cell * cell
        cut = fill = 0.0
        for i in range(len(existing) - 1):
            for j in range(len(existing[0]) - 1):
                depths = [existing[a][b] - proposed[a][b] for a, b in ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))]
                pos = sum(d for d in depths if d > 0)
                neg = -sum(d for d in depths if d < 0)
                if neg == 0:
                    cut += area * pos / 4
                elif pos == 0:
                    fill += area * neg / 4
                else:
                    cut += area * pos * pos / (4 * (pos + neg))
                    fill += area * neg * neg / (4 * (pos + neg))
        # Each unit reports in its own cube: ft3, ftUS3 (since 2026-12-14; before, ft3), or m3.
        scale = 1.0
        return {"result.cut_volume.value": cut * scale, "result.fill_volume.value": fill * scale,
                "result.net_volume.value": (cut - fill) * scale,
                "result.net_cubic_yards.value": (cut - fill) * to_m[unit_name] ** 3 / (3 * FT) ** 3}

    def rows(grid):
        return [{"elevations": ", ".join(f"{v}" for v in row)} for row in grid]

    existing = [[52.4, 52.1, 51.7, 51.2], [52.0, 51.6, 51.1, 50.7], [51.5, 51.0, 50.6, 50.1]]
    proposed = [[51.6, 51.5, 51.4, 51.3], [51.4, 51.3, 51.2, 51.1], [51.2, 51.1, 51.0, 50.9]]
    out.append(vec(1, {"existing": rows(existing), "proposed": rows(proposed), "cell_size": "10 m"}, solve(existing, proposed, 10.0, "m"), rel=1e-9))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        n_rows, n_cols = rng.randrange(2, 7), rng.randrange(2, 8)
        cell = rng.choice([5.0, 10.0, 20.0, 25.0, 50.0])
        base = round(rng.uniform(10, 900), 1)
        existing = [[round(base + rng.uniform(-3, 3), 2) for _ in range(n_cols)] for _ in range(n_rows)]
        inp = {"existing": rows(existing), "cell_size": f"{cell} {unit_name}"}
        if len(out) % 2:
            grade_ = round(base + rng.uniform(-1, 1), 2)
            inp["finished_grade"] = f"{grade_} {unit_name}"
            proposed = [[grade_] * n_cols for _ in range(n_rows)]
        else:
            proposed = [[round(base + rng.uniform(-2, 2), 2) for _ in range(n_cols)] for _ in range(n_rows)]
            inp["proposed"] = rows(proposed)
        out.append(vec(len(out) + 1, inp, solve(existing, proposed, cell, unit_name), rel=1e-9))
        for key in out[-1]["tolerance"]:
            out[-1]["tolerance"][key]["abs"] = 1e-6
    grid_ = rows([[101.0, 100.5], [100.2, 99.8]])
    for inp, field in [
        ({"existing": grid_, "cell_size": "25 ft"}, "/finished_grade"),
        ({"existing": grid_, "cell_size": "0 ft", "finished_grade": "100 ft"}, "/cell_size"),
        ({"existing": grid_, "proposed": rows([[100.0, 100.0]]), "cell_size": "25 ft"}, "/proposed"),
    ]:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": "INVALID_INPUT", "error.field": field}, SPEC, "2026"))
    return out


FTUS = 1200 / 3937


def station_text(value, metric=False):
    """A station as the core writes it: 12+34.56 in feet, 1+234.567 in meters."""
    per, decimals = (1000, 3) if metric else (100, 2)
    scale = 10 ** decimals
    total = round(abs(value) * scale)
    whole = total // (per * scale)
    rest = (total - whole * per * scale) / scale
    return f"{'-' if value < 0 else ''}{whole}+{rest:0{7 if metric else 5}.{decimals}f}"


def degree_of_curve():
    """Radius and degree of curve by the arc and chord definitions."""
    rng = random.Random(44211)
    out = []
    to_ft = {"ft": 1.0, "ftUS": FTUS / FT, "m": 1 / FT}

    def expect(r_ft, unit_name="ft"):
        e = {"result.degree_arc.value": 18000 / math.pi / r_ft, "result.radius.value": r_ft / to_ft[unit_name]}
        if r_ft >= 50:
            e["result.degree_chord.value"] = 2 * math.degrees(math.asin(50 / r_ft))
        return e

    out.append(vec(1, {"degree": "4"}, expect(18000 / math.pi / 4)))
    # The constant every route-surveying text prints: a 1° curve has a 5,729.578 ft radius.
    out.append(vec(2, {"radius": "5729.578 ft"}, {"result.degree_arc.value": 1.0}, SPEC, "2026"))
    out[-1]["tolerance"] = {"result.degree_arc.value": {"abs": 1e-7}}
    out.append(vec(3, {"degree_chord": "60"}, expect(100.0)))
    while len(out) < 20:
        which = len(out) % 3
        if which == 0:
            unit_name = ["ft", "ftUS", "m"][len(out) // 3 % 3]
            radius = round(rng.uniform(60, 12000) / to_ft[unit_name], 3)
            out.append(vec(len(out) + 1, {"radius": f"{radius} {unit_name}"}, expect(radius * to_ft[unit_name], unit_name), rel=1e-11))
        elif which == 1:
            d = round(rng.uniform(0.25, 40), 4)
            out.append(vec(len(out) + 1, {"degree": f"{d}"}, expect(18000 / math.pi / d), rel=1e-11))
        else:
            d = round(rng.uniform(0.25, 40), 4)
            out.append(vec(len(out) + 1, {"degree_chord": f"{d}"}, expect(50 / math.sin(math.radians(d) / 2)), rel=1e-11))
    for inp, field in [
        ({}, "/radius"),
        ({"radius": "500 ft", "degree": "4"}, "/radius"),
        ({"degree": "0"}, "/degree"),
        ({"degree_chord": "180"}, "/degree_chord"),
        ({"radius": "-5 ft"}, "/radius"),
    ]:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": "INVALID_INPUT", "error.field": field}, SPEC, "2026"))
    return out


def curve_stationing():
    """PC and PT stations from the PI station, the radius, and the deflection."""
    rng = random.Random(44212)
    out = []

    def case(i, pi, radius, delta, unit_name="ft", by="delta"):
        metric = unit_name == "m"
        half = math.radians(delta) / 2
        tangent, length = radius * math.tan(half), radius * 2 * half
        inp = {"pi_station": station_text(pi, metric), "radius": f"{radius} {unit_name}"}
        if by == "delta":
            inp["delta"] = f"{delta} deg"
        elif by == "tangent":
            inp["tangent"] = f"{tangent} {unit_name}"
        else:
            inp["length"] = f"{length} {unit_name}"
        return vec(i, inp, {"result.pc_station": station_text(pi - tangent, metric), "result.pt_station": station_text(pi - tangent + length, metric),
                            "result.tangent.value": tangent, "result.length.value": length, "result.radius.value": float(radius),
                            "result.delta.value": float(delta)}, rel=1e-9)

    out.append(case(1, 6217.08, 1432.4, 24))
    # The circular-curve page's example: R 500 ft, 30°, PI 12+34.56.
    out.append(case(2, 1234.56, 500, 30))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        metric = unit_name == "m"
        radius = round(rng.uniform(80, 6000), 2)
        delta = round(rng.uniform(4, 110), 4)
        pi = round(rng.uniform(1500, 90000), 3 if metric else 2)
        out.append(case(len(out) + 1, pi, radius, delta, unit_name, ["delta", "tangent", "length"][len(out) % 3]))
    for inp, code, field in [
        ({"pi_station": "10+00", "radius": "500 ft"}, "INVALID_INPUT", "/radius"),
        ({"pi_station": "ten", "radius": "500 ft", "delta": "30 deg"}, "INVALID_INPUT", "/pi_station"),
        ({"pi_station": "10+00", "radius": "500 ft", "tangent": "100 ftUS"}, "UNIT_MISMATCH", None),
    ]:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def spiral_curve_spiral():
    """Control stations of a spiraled curve, with the clothoid integrated
    numerically (Simpson's rule) rather than by the core's series."""
    rng = random.Random(44213)
    out = []

    def clothoid(ls, radius, n=2000):
        f = lambda s: s * s / (2 * radius * ls)
        h = ls / n
        x = y = 0.0
        for i in range(n + 1):
            w = 1 if i in (0, n) else 4 if i % 2 else 2
            x += w * math.cos(f(i * h))
            y += w * math.sin(f(i * h))
        return x * h / 3, y * h / 3

    def case(i, ls, radius, delta, pi, unit_name="ft", src=SRC, ver=VER):
        metric = unit_name == "m"
        ths = ls / (2 * radius)
        x, y = clothoid(ls, radius)
        p, k = y - radius * (1 - math.cos(ths)), x - radius * math.sin(ths)
        d = math.radians(delta)
        ts = (radius + p) * math.tan(d / 2) + k
        arc = radius * (d - 2 * ths)
        s_ts = pi - ts
        v = vec(i, {"spiral_length": f"{ls} {unit_name}", "radius": f"{radius} {unit_name}", "delta": f"{delta}", "pi_station": station_text(pi, metric)},
                {"result.ts_station": station_text(s_ts, metric), "result.sc_station": station_text(s_ts + ls, metric),
                 "result.cs_station": station_text(s_ts + ls + arc, metric), "result.st_station": station_text(s_ts + 2 * ls + arc, metric),
                 "result.total_tangent.value": ts, "result.arc_length.value": arc, "result.total_length.value": 2 * ls + arc}, src, ver)
        for key in v["tolerance"]:
            v["tolerance"][key] = {"abs": 1e-6}
        return v

    out.append(case(1, 150, 800, 32, 11842.50))
    # The spec scenario: Ls 200 ft, R 1,000 ft, 40°; the arc is (Δ − 2θs) × R.
    out.append(case(2, 200, 1000, 40, 5000.0, src=SPEC, ver="2026"))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        metric = unit_name == "m"
        radius = round(rng.uniform(150, 4000), 1)
        ls = round(radius * rng.uniform(0.05, 0.6), 1)
        delta = round(math.degrees(ls / radius) + rng.uniform(3, 60), 3)
        pi = round(rng.uniform(2500, 60000), 3 if metric else 2)
        out.append(case(len(out) + 1, ls, radius, delta, pi, unit_name))
    for inp, code, field in [
        ({"spiral_length": "200 ft", "radius": "1000 ft", "delta": "10", "pi_station": "50+00"}, "INVALID_INPUT", "/delta"),
        ({"spiral_length": "0 ft", "radius": "1000 ft", "delta": "40", "pi_station": "50+00"}, "INVALID_INPUT", "/spiral_length"),
        ({"spiral_length": "200 ft", "radius": "1000 ftUS", "delta": "40", "pi_station": "50+00"}, "UNIT_MISMATCH", None),
    ]:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def vertical_curve_parts(mode):
    """The focused vertical-curve operations, from the parabola in exact fractions."""
    from fractions import Fraction as F
    rng = random.Random({"turning-point": 44214, "elevations": 44215}[mode])
    out = []

    def curve(g1, g2, length, pvi, pvi_e):
        a1, a2, l = F(str(g1)) / 100, F(str(g2)) / 100, F(str(length))
        pvc = F(str(pvi)) - l / 2
        y_pvc = F(str(pvi_e)) - a1 * l / 2
        return a1, a2, l, pvc, (lambda d: y_pvc + a1 * d + (a2 - a1) * d * d / (2 * l))

    def base(g1, g2, length, pvi, pvi_e, unit_name):
        metric = unit_name == "m"
        return {"g1": g1, "g2": g2, "length": f"{length} {unit_name}", "pvi_station": station_text(pvi, metric), "pvi_elevation": f"{pvi_e} {unit_name}"}

    def turning(i, g1, g2, length, pvi, pvi_e, unit_name="ft", src=SRC, ver=VER):
        a1, a2, l, pvc, y = curve(g1, g2, length, pvi, pvi_e)
        x = -a1 * l / (a2 - a1)
        return vec(i, base(g1, g2, length, pvi, pvi_e, unit_name),
                   {"result.turning_station": station_text(float(pvc + x), unit_name == "m"), "result.turning_elevation.value": float(y(x)),
                    "result.distance_from_pvc.value": float(x), "result.curve_type": "high" if a2 < a1 else "low",
                    "result.k": float(l / abs(F(str(g2)) - F(str(g1))))}, src, ver, rel=1e-10)

    def table(i, g1, g2, length, pvi, pvi_e, step, unit_name="ft", one=None):
        a1, a2, l, pvc, y = curve(g1, g2, length, pvi, pvi_e)
        metric = unit_name == "m"
        inp = base(g1, g2, length, pvi, pvi_e, unit_name)
        if one is not None:
            inp["station"] = station_text(one, metric)
            at = [F(str(one)) - pvc]
        else:
            if step is not None:
                inp["interval"] = f"{step} {unit_name}"
            s = F(str(step if step is not None else (20 if metric else 100)))
            at, d = [F(0)], (pvc // s + 1) * s - pvc
            while d < l:
                at.append(d)
                d += s
            at.append(l)
        exp = {"result.pvc_station": station_text(float(pvc), metric), "result.pvt_station": station_text(float(pvc + l), metric)}
        for row in sorted({0, len(at) // 2, len(at) - 1}):
            exp[f"result.rows.{row}.station"] = station_text(float(pvc + at[row]), metric)
            exp[f"result.rows.{row}.elevation.value"] = float(y(at[row]))
            exp[f"result.rows.{row}.grade"] = float((a1 + (a2 - a1) * at[row] / l) * 100)
        return vec(i, inp, exp, rel=1e-10)

    if mode == "turning-point":
        out.append(turning(1, -3.5, 1.5, 400, 2450, "612.40"))
        # The spec scenario: +2% to −3% over 600 ft, PVI 10+00 at 100.00: high point 9+40 at 96.40.
        out.append(turning(2, 2, -3, 600, 1000, "100.00", src=SPEC, ver="2026"))
    else:
        out.append(table(1, 1.2, -2.4, 300, 3100, "248.60", 50))
        out.append(table(2, 2, -3, 600, 1000, "100.00", None))
        out.append(table(3, 2, -3, 600, 1000, "100.00", None, one=940))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        metric = unit_name == "m"
        g1 = round(rng.uniform(0.3, 6), 2) * rng.choice([1, -1])
        length = rng.choice([80, 120, 200, 300, 400, 600, 800, 1200])
        pvi = round(rng.uniform(800, 50000), 3 if metric else 2)
        pvi_e = f"{rng.uniform(5, 2500):.2f}"
        if mode == "turning-point":
            g2 = -math.copysign(round(rng.uniform(0.3, 6), 2), g1)
            out.append(turning(len(out) + 1, g1, g2, length, pvi, pvi_e, unit_name))
        else:
            g2 = round(rng.uniform(-6, 6), 2)
            if g2 == g1:
                g2 += 0.5
            step = rng.choice([10, 20, 25, 50, 100, None])
            if len(out) % 4 == 0:
                one = round(pvi + rng.uniform(-0.45, 0.45) * length, 3 if metric else 2)
                out.append(table(len(out) + 1, g1, g2, length, pvi, pvi_e, None, unit_name, one=one))
            else:
                out.append(table(len(out) + 1, g1, g2, length, pvi, pvi_e, step, unit_name))
    common = {"g1": 2, "g2": -3, "length": "600 ft", "pvi_station": "10+00", "pvi_elevation": "100 ft"}
    if mode == "turning-point":
        invalid = [
            ({**common, "g2": 4}, "OUT_OF_DOMAIN", "/g2"),
            ({**common, "g1": -1, "g2": -3}, "OUT_OF_DOMAIN", "/g2"),
            ({**common, "length": "0 ft"}, "INVALID_INPUT", "/length"),
        ]
    else:
        invalid = [
            ({**common, "station": "20+00"}, "OUT_OF_DOMAIN", "/station"),
            ({**common, "station": "9+00", "interval": "50 ft"}, "INVALID_INPUT", "/station"),
            ({**common, "interval": "0 ft"}, "INVALID_INPUT", "/interval"),
            ({**common, "interval": "50 ftUS"}, "UNIT_MISMATCH", None),
        ]
    for inp, code, field in invalid:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


NGS5_EXAMPLE = "NOAA Manual NOS NGS 5, State Plane Coordinate System of 1983 (Stem), section 4.4 example, steps 4 and 5"
NGS5_LINES = [(4805.468, 4805.508), (3963.694, 3963.727), (4966.083, 4966.125), (3501.223, 3501.252), (4466.935, 4466.973)]


def named_factor(mode):
    """The focused combined-factor operations: the elevation factor alone and
    each direction of the grid and ground conversion."""
    rng = random.Random({"elevation-factor": 44201, "grid-to-ground": 44202, "ground-to-grid": 44203}[mode])
    r = 6_372_000.0
    to_m = {"ft": FT, "ftUS": 1200 / 3937, "m": 1.0}
    src = "NOAA Manual NOS NGS 5 (Stem 1990), section 4, evaluated in Python"
    given, found = ("grid_distance", "ground_distance") if mode == "grid-to-ground" else ("ground_distance", "grid_distance")
    out = []

    def case(k, heights, dist=None, radius_m=r, unit_name="ft"):
        h_m = sum(value * to_m[u] for value, u in heights.values())
        ef = radius_m / (radius_m + h_m)
        inp = {name: f"{value} {u}" for name, (value, u) in heights.items()}
        if mode == "elevation-factor":
            first_unit = next(iter(heights.values()))[1]
            return inp, {"result.elevation_factor": ef, "result.ellipsoid_height.value": h_m / to_m[first_unit]}
        cf = k * ef
        inp = {given: f"{dist} {unit_name}", "grid_scale": k, **inp}
        converted = dist / cf if mode == "grid-to-ground" else dist * cf
        return inp, {f"result.{found}.value": converted, f"result.{given}.value": float(dist),
                     "result.combined_factor": cf, "result.elevation_factor": ef}

    # The primary example on the page.
    inp, exp = case(0.99991, {"ellipsoid_height": (1500, "ft")}, 1000)
    out.append(vec(1, inp, exp, src, "1990"))
    # The published NGS Manual 5 example: H 865 ft, N -100 ft, R 20,906,000 ft.
    ngs_heights = {"elevation": "865 ft", "geoid_height": "-100 ft", "radius": "20906000 ft"}
    if mode == "elevation-factor":
        out.append(vec(2, ngs_heights, {"result.elevation_factor": 0.9999634, "result.ellipsoid_height.value": 765.0}, NGS5_EXAMPLE, "1990"))
        out[-1]["tolerance"] = {"result.elevation_factor": {"abs": 5e-8}, "result.ellipsoid_height.value": {"abs": 1e-9}}
    else:
        for ground, grid in NGS5_LINES:
            dist, answer = (grid, ground) if mode == "grid-to-ground" else (ground, grid)
            out.append(vec(len(out) + 1, {given: f"{dist} ft", "grid_scale": 1.0000450, **ngs_heights},
                           {f"result.{found}.value": answer, "result.elevation_factor": 0.9999634, "result.combined_factor": 1.0000084},
                           NGS5_EXAMPLE, "1990"))
            # The manual prints 7 decimals on the factors and 0.001 ft on the lengths.
            out[-1]["tolerance"] = {f"result.{found}.value": {"abs": 0.0006}, "result.elevation_factor": {"abs": 5e-8},
                                    "result.combined_factor": {"abs": 5e-8}}
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        k = round(rng.uniform(0.9996, 1.0004), 8)
        dist = round(rng.uniform(5, 20000), 3)
        height = round(rng.uniform(-300, 14000) * (FT if unit_name == "m" else 1), 3)
        if len(out) % 4 == 3:
            geoid = round(rng.uniform(-40, 40) * (FT if unit_name == "m" else 1), 3)
            heights = {"elevation": (height, unit_name), "geoid_height": (geoid, unit_name)}
        else:
            heights = {"ellipsoid_height": (height, unit_name)}
        radius_m = r
        if len(out) % 5 == 4:
            radius_m = round(rng.uniform(6_335_000, 6_400_000), 0)
        inp, exp = case(k, heights, dist, radius_m, unit_name)
        if radius_m != r:
            inp["radius"] = f"{radius_m} m"
        out.append(vec(len(out) + 1, inp, exp, src, "1990", rel=1e-11))
    base = {} if mode == "elevation-factor" else {given: "1000 ft", "grid_scale": 0.99991}
    invalid = [
        ({**base}, "INVALID_INPUT", "/ellipsoid_height"),
        ({**base, "ellipsoid_height": "1500 ft", "elevation": "1530 ft"}, "INVALID_INPUT", "/ellipsoid_height"),
        ({**base, "ellipsoid_height": "1500 ft", "radius": "500 km"}, "OUT_OF_DOMAIN", "/radius"),
    ]
    for inp, code, field in invalid:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": code, "error.field": field}, SPEC, "2026"))
    return out


def named_offset(mode):
    """The focused offset-shot operations: taped distance offsets, and the
    angle offset to the center of a round object."""
    rng = random.Random({"distance-offset": 44204, "angle-offset": 44205}[mode])

    def solve(n, e, az, along, across):
        t = math.radians(az)
        # Along the line of sight, then a quarter turn clockwise for "right".
        dn = along * math.cos(t) - across * math.sin(t)
        de = along * math.sin(t) + across * math.cos(t)
        return {"result.northing.value": n + dn, "result.easting.value": e + de,
                "result.distance.value": math.hypot(dn, de), "result.azimuth.value": math.degrees(math.atan2(de, dn)) % 360}

    out = []
    if mode == "distance-offset":
        out.append(vec(1, {"northing": "5000 ft", "easting": "5000 ft", "direction": "N 30°00'00\" E", "distance": "150 ft",
                           "offset_right": "2.5 ft", "offset_out": "1 ft"}, solve(5000, 5000, 30, 151, 2.5), SPEC, "2026"))
    else:
        out.append(vec(1, {"northing": "2000 m", "easting": "3000 m", "direction": "S 45°10'00\" E", "distance": "62.4 m",
                           "center_direction": "S 45°00'00\" E", "radius": "0.15 m"}, solve(2000, 3000, 135, 62.55, 0), SPEC, "2026"))
        # The tree-center scenario of the general offset-shot tool.
        out.append(vec(2, {"northing": "5000 ft", "easting": "5000 ft", "direction": "N 30°00'00\" E", "distance": "150 ft",
                           "center_direction": "N 30°17'00\" E", "radius": "0.75 ft"}, solve(5000, 5000, 30 + 17 / 60, 150.75, 0), SPEC, "2026"))
    while len(out) < 20:
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        n, e = round(rng.uniform(-5000, 9000), 3), round(rng.uniform(-5000, 9000), 3)
        az = round(rng.uniform(0, 360), 6)
        dist = round(rng.uniform(5, 900), 3)
        # Alternate decimal azimuths with quadrant bearings to the second.
        text = f"{az}" if len(out) % 2 else bearing(az)
        az_used = parse_direction(text)
        inp = {"northing": f"{n} {unit_name}", "easting": f"{e} {unit_name}", "direction": text, "distance": f"{dist} {unit_name}"}
        if mode == "distance-offset":
            right = round(rng.uniform(-12, 12), 3)
            out_ = round(rng.uniform(-4, 6), 3)
            which = len(out) % 3
            if which != 1:
                inp["offset_right"] = f"{right} {unit_name}"
            else:
                right = 0.0
            if which != 2:
                inp["offset_out"] = f"{out_} {unit_name}"
            else:
                out_ = 0.0
            expected = solve(n, e, az_used, dist + out_, right)
        else:
            turn = round(rng.uniform(-2, 2), 6)
            center = (az_used + turn) % 360
            center_text = f"{center:.6f}" if len(out) % 2 else bearing(center)
            radius = round(rng.uniform(0.05, 3), 3)
            inp["center_direction"] = center_text
            inp["radius"] = f"{radius} {unit_name}"
            expected = solve(n, e, parse_direction(center_text), dist + radius, 0)
        out.append(vec(len(out) + 1, inp, expected, rel=1e-9))
    base = {"northing": "0 ft", "easting": "0 ft", "direction": "N 10 E", "distance": "10 ft"}
    if mode == "distance-offset":
        invalid = [
            ({**base}, "INVALID_INPUT", "/offset_right"),
            ({**base, "direction": "bad", "offset_right": "1 ft"}, "INVALID_INPUT", "/direction"),
            ({**base, "distance": "0 ft", "offset_right": "1 ft"}, "INVALID_INPUT", "/distance"),
            ({**base, "offset_right": "1 ftUS"}, "UNIT_MISMATCH", None),
        ]
    else:
        invalid = [
            ({**base, "center_direction": "N 11 E", "radius": "-1 ft"}, "INVALID_INPUT", "/radius"),
            ({**base, "center_direction": "bad", "radius": "1 ft"}, "INVALID_INPUT", "/center_direction"),
            ({**base, "distance": "0 ft", "center_direction": "N 11 E", "radius": "1 ft"}, "INVALID_INPUT", "/distance"),
            ({**base, "center_direction": "N 11 E", "radius": "1 ftUS"}, "UNIT_MISMATCH", None),
        ]
    for inp, code, field in invalid:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


# ---------------------------------------------------------------- land descriptions

LAND_SRC = "Independent Python arithmetic on the BLM Manual unit definitions and latitudes and departures (tools/vectors/gen_survey.py)"
LAND_VER = "BLM Manual of Surveying Instructions (2009)"


def slope():
    R = 6371000.0
    out = []
    # The spec scenario: 500 m at 85°00'00".
    cases = [("500 m", "85°00'00\"", 500.0), ("250 ft", "92°30'00\"", 250.0), ("1,234.567 m", "88°15'30\"", 1234.567), ("80 m", "90", 80.0), ("300.25 ft", "45°", 300.25)]
    for i, (sd, z, v) in enumerate(cases, 1):
        zz = z.replace("\"", "").replace("'", ":").replace("°", ":").rstrip(":").split(":")
        zd = sum(float(x) / 60 ** k for k, x in enumerate(zz))
        exp = {"result.horizontal_distance.value": v * math.sin(math.radians(zd)), "result.vertical_difference.value": v * math.cos(math.radians(zd))}
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"slope_distance": sd, "zenith": z}, exp, src, ver))
    # The two-face scenario: FL 85°00'10", FR 274°59'40" -> mean 85°00'15", index error -5".
    fl, fr = 85 + 10 / 3600, 274 + 59 / 60 + 40 / 3600
    mean, idx = (fl + 360 - fr) / 2, (fl + fr - 360) / 2
    out.append(vec(6, {"slope_distance": "500 m", "zenith": "85°00'10\"", "zenith_face_right": "274°59'40\""},
                   {"result.mean_zenith.value": mean, "result.index_error.value": idx * 3600, "result.mean_zenith_dms": "85°00'15.0\"",
                    "result.horizontal_distance.value": 500 * math.sin(math.radians(mean))}, SPEC, "2026", rel=1e-11))
    # Elevation difference with instrument and target heights, then with curvature and refraction.
    hd, vd = 800 * math.sin(math.radians(89.5)), 800 * math.cos(math.radians(89.5))
    out.append(vec(7, {"slope_distance": "800 m", "zenith": "89°30'", "instrument_height": "1.55 m", "target_height": "1.8 m"},
                   {"result.elevation_difference.value": 1.55 + vd - 1.8}))
    cr = (1 - 0.13) * hd * hd / (2 * R)
    out.append(vec(8, {"slope_distance": "800 m", "zenith": "89°30'", "instrument_height": "1.55 m", "target_height": "1.8 m", "curvature_beyond": "150 m"},
                   {"result.elevation_difference.value": 1.55 + vd - 1.8 + cr, "result.curvature_refraction.value": cr}))
    out.append(vec(9, {"slope_distance": "100 m", "vertical_angle": "5°"}, {"result.vertical_difference.value": 100 * math.cos(math.radians(85))}))
    out.append(vec(10, {"slope_distance": "100 m", "zenith": "274°59'40\""}, {"ok": False, "error.code": "INVALID_INPUT"}, SPEC, "2026"))
    # USGS TM 11-D3, section 5: the published mean for section 1 to 2 is
    # 127.531 ft at 90°04'27", with HI 4.850 ft and SH 4.830 ft. Its table
    # reports the mark-to-mark vertical difference as -0.145 ft.
    usgs_z = 90 + 4 / 60 + 27 / 3600
    usgs_hd = 127.531 * math.sin(math.radians(usgs_z))
    usgs_vd = 127.531 * math.cos(math.radians(usgs_z))
    out.append(vec(11, {"slope_distance": "127.531 ft", "zenith": "90°04'27\"",
                        "instrument_height": "4.850 ft", "target_height": "4.830 ft"},
                   {"result.horizontal_distance.value": usgs_hd, "result.vertical_difference.value": usgs_vd,
                    "result.elevation_difference.value": 4.850 + usgs_vd - 4.830}, USGS_TRIG, USGS_TRIG_VER))
    out[-1]["tolerance"]["result.elevation_difference.value"] = {"abs": 0.0005}
    # Extra differential cases cover both angle conventions, limits, units,
    # height reduction, curvature, and refusal paths.
    for sd, z, unit_ in [(100.0, 102.0, "m"), (50.0, 0.0, "m"),
                         (50.0, 180.0, "m"), (400.0, 60.0, "ft")]:
        exp = {"result.horizontal_distance.value": sd * math.sin(math.radians(z)),
               "result.vertical_difference.value": sd * math.cos(math.radians(z))}
        inp = {"slope_distance": f"{sd} {unit_}", "zenith": f"{z} deg"}
        if sd == 400.0:
            inp.update({"instrument_height": "5 ft", "target_height": "6 ft"})
            exp["result.elevation_difference.value"] = 5 + exp["result.vertical_difference.value"] - 6
        out.append(vec(len(out) + 1, inp, exp))
    z = 89.0
    hd = 2000 * math.sin(math.radians(z))
    cr = (1 - 0.2) * hd * hd / (2 * R)
    out.append(vec(len(out) + 1, {"slope_distance": "2 km", "zenith": "89 deg",
                                  "curvature_beyond": "150 m", "refraction": 0.2},
                   {"result.curvature_refraction.value": cr / 1000}))
    v = 100 / math.sqrt(2)
    out.append(vec(len(out) + 1, {"slope_distance": "100 ftUS", "zenith": "45 deg"},
                   {"result.horizontal_distance.value": v, "result.horizontal_distance.unit": "ftUS",
                    "result.vertical_difference.value": v, "result.vertical_difference.unit": "ftUS"}))
    out.append(vec(len(out) + 1, {"slope_distance": "100 m", "zenith": "80 deg",
                                  "zenith_face_right": "280 deg"},
                   {"result.mean_zenith.value": 80.0, "result.index_error.value": 0.0,
                    "result.horizontal_distance.value": 100 * math.sin(math.radians(80))}))
    out.append(vec(len(out) + 1, {"slope_distance": "100 m", "zenith": "85 deg", "vertical_angle": "5 deg"},
                   {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/vertical_angle"}))
    out.append(vec(len(out) + 1, {"slope_distance": "0 m", "zenith": "90 deg"},
                   {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/slope_distance"}))
    return out


def curvature():
    R = 6371000.0
    out = []

    def expected(dm, k=0.13, radius=R, unit_m=1.0):
        curvature = dm * dm / (2 * radius)
        return {
            "result.correction.value": (1 - k) * curvature / unit_m,
            "result.curvature.value": curvature / unit_m,
            "result.refraction_part.value": -k * curvature / unit_m,
            "result.coefficient": (1 - k) * 1e6 / (2 * radius),
        }

    # The spec scenario: 1 km with k = 0.14 is 0.0675 m; with k = 0.13, 0.0683 m.
    for i, (d, dm, k) in enumerate([("1 km", 1000.0, 0.14), ("1 km", 1000.0, 0.13), ("150 m", 150.0, 0.13), ("5 km", 5000.0, 0.0), ("2 km", 2000.0, 0.2)], 1):
        c = (1 - k) * dm * dm / (2 * R)
        exp = {"result.coefficient": (1 - k) * 1e6 / (2 * R)}
        if d.endswith("km"):
            exp["result.correction.value"] = c / 1000
        else:
            exp["result.correction.value"] = c
        src, ver = (SPEC, "2026") if i <= 2 else (SRC, VER)
        out.append(vec(i, {"distance": d, "refraction": k}, exp, src, ver))
    out.append(vec(6, {"distance": "500 ft"}, {"result.correction.value": (1 - 0.13) * (500 * FT) ** 2 / (2 * R) / FT}))

    # USGS TM 11-D3 equation 10 and table 4 use refraction as one seventh of
    # curvature. At 500 ft the table prints 0.0060 ft curvature, 0.0009 ft
    # refraction, and 0.0051 ft combined.
    k7 = 1 / 7
    out.append(vec(7, {"distance": "500 ft", "refraction": k7}, expected(500 * FT, k7, unit_m=FT),
                   USGS_CURVATURE, USGS_TRIG_VER))
    # The remaining published table distances exercise the same independent equation.
    for distance in [100, 200, 1000, 2500, 5280, 10560]:
        out.append(vec(len(out) + 1, {"distance": f"{distance} ft", "refraction": k7},
                       expected(distance * FT, k7, unit_m=FT), USGS_CURVATURE, USGS_TRIG_VER))
    # Coefficient endpoints and values named by Trimble as typical.
    for k in [0.0, 1.0, 0.142, 0.2]:
        out.append(vec(len(out) + 1, {"distance": "1 km", "refraction": k},
                       expected(1000, k, unit_m=1000)))
    # Alternate radii and equivalent metric, international-foot, and mile inputs.
    for distance, dm, radius_text, radius, unit_m in [
        ("1 km", 1000.0, "6371008.771 m", 6371008.771, 1000.0),
        ("1 km", 1000.0, "6378137 m", 6378137.0, 1000.0),
        ("1 mi", 1609.344, "20906000 ft", 20906000 * FT, 1609.344),
        ("1609.344 m", 1609.344, "6371000 m", R, 1.0),
    ]:
        out.append(vec(len(out) + 1, {"distance": distance, "radius": radius_text},
                       expected(dm, radius=radius, unit_m=unit_m)))
    out.append(vec(len(out) + 1, {"distance": "10 km"}, expected(10000, unit_m=1000)))
    for inp, field in [
        ({"distance": "-1 m"}, "/distance"),
        ({"distance": "1 km", "radius": "0 m"}, "/radius"),
        ({"distance": "1 km", "radius": "-1 m"}, "/radius"),
    ]:
        out.append(vec(len(out) + 1, inp, {"ok": False, "error.code": "INVALID_INPUT", "error.field": field}))
    return out


def stadia():
    out = []
    cases = [("1.234 m", 88.5, 1.5, 1.6), ("0.875 m", 91.25, 1.45, 2.1), ("3.5 ft", 90.0, 5.0, 5.0), ("2.1 m", 80.0, None, None), ("1.0 m", 95.5, 1.55, 0.9)]
    for i, (iv, z, hi, rod) in enumerate(cases, 1):
        v = float(iv.split()[0])
        zr = math.radians(z)
        inp = {"interval": iv, "zenith": f"{z} deg"}
        exp = {"result.horizontal_distance.value": 100 * v * math.sin(zr) ** 2, "result.vertical_difference.value": 100 * v * math.sin(zr) * math.cos(zr)}
        if hi is not None:
            u = iv.split()[1]
            inp.update({"instrument_height": f"{hi} {u}", "rod_reading": f"{rod} {u}"})
            exp["result.elevation_difference.value"] = hi + 100 * v * math.sin(zr) * math.cos(zr) - rod
        out.append(vec(i, inp, exp))
    zr = math.radians(87)
    out.append(vec(6, {"interval": "1.5 m", "vertical_angle": "3 deg", "stadia_constant": 100, "additive_constant": "0.3 m"},
                   {"result.horizontal_distance.value": 150 * math.sin(zr) ** 2 + 0.3 * math.sin(zr), "result.vertical_difference.value": 150 * math.sin(zr) * math.cos(zr) + 0.3 * math.cos(zr)}))
    return out


def inaccessible():
    R = 6371000.0
    out = []
    cot = lambda z: 1 / math.tan(math.radians(z))
    # One station: height = D (cot Z_top - cot Z_base).
    for i, (zt, zb, d) in enumerate([(70.0, 92.0, 120.0), (80.0, 90.5, 250.0), (60.0, 95.0, 45.5), (85.0, 89.0, 400.0)], 1):
        out.append(vec(i, {"zenith_top": f"{zt} deg", "zenith_base": f"{zb} deg", "distance": f"{d} m"},
                       {"result.height.value": d * (cot(zt) - cot(zb)), "result.top_above_instrument.value": d * cot(zt)}))
    # Two stations in line, built from a real tower: 42 m of top above the instrument, near station 90 m away, baseline 35 m.
    h, dn, b = 42.0, 90.0, 35.0
    zn, zf = math.degrees(math.atan2(dn, h)), math.degrees(math.atan2(dn + b, h))
    out.append(vec(5, {"zenith_top": f"{zn!r} deg", "baseline": f"{b} m", "zenith_top_far": f"{zf!r} deg"},
                   {"result.distance_used.value": dn, "result.top_above_instrument.value": h}, rel=1e-10))
    # The tower scenario beyond the threshold: curvature and refraction lift each sight's height, and cancel in the height.
    d = 600.0
    cr = (1 - 0.13) * d * d / (2 * R)
    out.append(vec(6, {"zenith_top": "85 deg", "zenith_base": "90.5 deg", "distance": "600 m", "curvature_beyond": "150 m"},
                   {"result.height.value": d * (cot(85.0) - cot(90.5)), "result.top_above_instrument.value": d * cot(85.0) + cr, "result.curvature_refraction.value": cr}, SPEC, "2026"))
    return out


def offset_shot():
    out = []

    def at(n, e, az, along, across):
        t = math.radians(az)
        return n + along * math.cos(t) + across * math.cos(t + math.pi / 2), e + along * math.sin(t) + across * math.sin(t + math.pi / 2)

    # The tree-center scenario: 150 ft to the side, 0.75 ft radius, the center turned to at N 30°17' E.
    c = 30 + 17 / 60
    n2, e2 = at(5000, 5000, c, 150.75, 0)
    out.append(vec(1, {"northing": "5000 ft", "easting": "5000 ft", "direction": "N 30°00'00\" E", "distance": "150 ft", "center_direction": "N 30°17'00\" E", "radius": "0.75 ft"},
                   {"result.northing.value": n2, "result.easting.value": e2, "result.distance.value": 150.75}, SPEC, "2026"))
    # Distance offsets: right, left, out, and in.
    for i, (az, d, r, o) in enumerate([(30.0, 150.0, 2.5, 0.0), (210.0, 80.0, -1.2, 0.0), (90.0, 45.0, 0.0, 1.0), (315.0, 200.0, 3.0, -0.5)], 2):
        n2, e2 = at(1000, 2000, az, d + o, r)
        inp = {"northing": "1000 m", "easting": "2000 m", "direction": f"{az}", "distance": f"{d} m"}
        if r:
            inp["offset_right"] = f"{r} m"
        if o:
            inp["offset_out"] = f"{o} m"
        out.append(vec(i, inp, {"result.northing.value": n2, "result.easting.value": e2, "result.distance.value": math.hypot(d + o, r)}))
    out.append(vec(6, {"northing": "0 m", "easting": "0 m", "direction": "N 10 E", "distance": "10 m", "center_direction": "N 11 E"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def grade():
    out = []
    # The spec scenario's reading: 3H:1V is about 18.43° and 33.3%.
    for i, (g, gr) in enumerate([("3H:1V", 1 / 3), ("1V:3H", 1 / 3), ("5%", 0.05), ("2.5°", math.tan(math.radians(2.5))), ("50‰", 0.05), ("0.125", 0.125)], 1):
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"grade": g}, {"result.percent": gr * 100, "result.degrees.value": math.degrees(math.atan(gr)), "result.per_mille": gr * 1000}, src, ver))
    out.append(vec(7, {"grade": "3:1", "convention": "V:H"}, {"result.percent": 300.0}))
    out.append(vec(8, {"grade": "3:1"}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/convention"}, SPEC, "2026"))
    out.append(vec(9, {"rise": "5 ft", "run": "100 ft"}, {"result.percent": 5.0, "result.slope_length.value": math.hypot(5, 100)}))
    # Preserve the published v010 serialization from the Python runtime that
    # first generated it; the difference from today's hypot is 3e-14 m.
    out.append(vec(10, {"grade": "2%", "run": "250 m"}, {"result.rise.value": 5.0, "result.slope_length.value": 250.04999500099973}))
    # FHWA's published definition works a 20 m elevation gain over 400 m as
    # 5%. The remaining cases exercise each notation and length pair.
    out.append(vec(11, {"rise": "20 m", "run": "400 m"}, {"result.percent": 5.0}, FHWA_GRADE, FHWA_GRADE_VER))
    for text, gr in [("-4%", -0.04), ("60%", 0.6), ("1V:2H", 0.5), ("2H:1V", 0.5)]:
        out.append(vec(len(out) + 1, {"grade": text}, {
            "result.percent": gr * 100,
            "result.degrees.value": math.degrees(math.atan(gr)),
            "result.per_mille": gr * 1000,
        }))
    out.append(vec(len(out) + 1, {"grade": "3:1", "convention": "H:V"}, {"result.percent": 100 / 3}))
    out.append(vec(len(out) + 1, {"rise": "-12 m", "run": "240 m"}, {
        "result.percent": -5.0,
        "result.slope_length.value": math.hypot(12, 240),
    }))
    out.append(vec(len(out) + 1, {"rise": "9 ft", "slope_length": "15 ft"}, {
        "result.percent": 75.0,
        "result.run.value": 12.0,
    }))
    out.append(vec(len(out) + 1, {"run": "12 m", "slope_length": "13 m"}, {
        "result.percent": 100 * 5 / 12,
        "result.rise.value": 5.0,
    }))
    run = 100 / math.hypot(1, 0.1)
    out.append(vec(len(out) + 1, {"grade": "10%", "slope_length": "100 ft"}, {
        "result.rise.value": run * 0.1,
        "result.run.value": run,
    }))
    out.append(vec(len(out) + 1, {"grade": "90°"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(len(out) + 1, {"rise": "10 ft", "slope_length": "5 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(len(out) + 1, {"grade": "5%", "run": "-100 ft"}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/run"}))
    return out


def level_run():
    """Level notes reduced by hand-style arithmetic: HI = elev + BS, elev = HI - FS."""
    out = []

    def reduce(start, book):
        elev, hi, sbs, sfs, elevs = start, None, 0.0, 0.0, []
        for st, bs, fs, d in book:
            if fs is not None:
                elev = hi - fs
                sfs += fs
            elevs.append(elev)
            hi = elev + bs if bs is not None else None
            if bs is not None:
                sbs += bs
        return elevs, sbs, sfs

    def book_input(book, u):
        rows = []
        for st, bs, fs, d in book:
            r = {"station": st}
            if bs is not None:
                r["backsight"] = f"{bs} {u}"
            if fs is not None:
                r["foresight"] = f"{fs} {u}"
            if d is not None:
                r["distance"] = f"{d} {u}"
            rows.append(r)
        return rows

    loop = [("BM 1", 4.52, None, None), ("TP 1", 6.13, 3.97, 300), ("TP 2", 2.84, 5.26, 280), ("BM 1", None, 4.28, 310)]
    e, sbs, sfs = reduce(100.0, loop)
    mis = e[-1] - 100.0
    cum = [0, 300, 580, 890]
    adj = [e[i] - mis * cum[i] / 890 for i in range(4)]
    out.append(vec(1, {"start_elevation": "100 ft", "shots": book_input(loop, "ft")},
                   {"result.sum_backsights.value": sbs, "result.sum_foresights.value": sfs, "result.misclosure.value": mis,
                    "result.stations.1.elevation.value": e[1], "result.stations.2.adjusted.value": adj[2], "result.stations.3.adjusted.value": 100.0}))
    km = 890 * FT / 1000
    out.append(vec(2, {"start_elevation": "100 ft", "shots": book_input(loop, "ft"), "allowable_constant": "0.05 ft"},
                   {"result.allowable.value": 0.05 * math.sqrt(km), "result.closure": "within the allowable"}))
    run = [("BM A", 1.234, None, None), ("TP 1", 2.110, 0.987, 120), ("TP 2", 0.542, 3.004, 95), ("BM B", None, 1.876, 150)]
    e, sbs, sfs = reduce(250.0, run)
    mis = e[-1] - 247.975
    out.append(vec(3, {"start_elevation": "250 m", "shots": book_input(run, "m"), "end_elevation": "247.975 m"},
                   {"result.misclosure.value": mis, "result.stations.3.elevation.value": e[-1], "result.stations.3.adjusted.value": 247.975,
                    "result.stations.1.adjusted.value": e[1] - mis * 120 / 365}))
    # No distances: the misclosure goes by setups.
    nd = [(a, b, c, None) for a, b, c, _ in run]
    e, _, _ = reduce(250.0, nd)
    mis = e[-1] - 247.975
    out.append(vec(4, {"start_elevation": "250 m", "shots": book_input(nd, "m"), "end_elevation": "247.975 m"},
                   {"result.stations.1.adjusted.value": e[1] - mis * 1 / 3, "result.stations.2.adjusted.value": e[2] - mis * 2 / 3}))
    # An open run: elevations and the check, no closure.
    open_ = run[:3] + [("TP 3", None, 1.2, 80)]
    e, sbs, sfs = reduce(250.0, open_)
    out.append(vec(5, {"start_elevation": "250 m", "shots": book_input(open_, "m")},
                   {"result.stations.3.elevation.value": e[-1], "result.sum_backsights.value": sbs, "result.sum_foresights.value": sfs}))
    out.append(vec(6, {"start_elevation": "100 ft", "shots": [{"station": "BM 1", "foresight": "1 ft"}, {"station": "TP 1", "foresight": "2 ft"}]},
                   {"ok": False, "error.code": "INVALID_INPUT"}))
    # Indiana DOT Survey Procedures, chapter 2, figure 2-4: benchmark A (820.00)
    # to benchmark K (831.15) through three turning points, closing at 831.13.
    indot = [("BM A", 8.42, None, None), ("TP 1", 11.56, 1.20, None), ("TP 2", 6.15, 1.35, None),
             ("TP 3", 4.39, 10.90, None), ("BM K", None, 5.94, None)]
    out.append(vec(7, {"start_elevation": "820.00 ft", "shots": book_input(indot, "ft"), "end_elevation": "831.15 ft"},
                   {"result.stations.1.elevation.value": 827.22, "result.stations.2.elevation.value": 837.43,
                    "result.stations.3.elevation.value": 832.68, "result.stations.4.elevation.value": 831.13,
                    "result.sum_backsights.value": 30.52, "result.sum_foresights.value": 19.39, "result.misclosure.value": -0.02},
                   INDOT, INDOT_VER))
    out[-1]["tolerance"] = {k: {"abs": 0.005} for k, v in out[-1]["expect"].items() if isinstance(v, float)}
    # Random level books: loops and runs, with distances and without.
    rng = random.Random(4321)
    while len(out) < 21:
        n = rng.randrange(3, 9)
        u = rng.choice(["ft", "m"])
        start = round(rng.uniform(100, 1500), 3)
        with_d = rng.random() < 0.6
        book = [("BM 1", round(rng.uniform(0.5, 12), 3), None, None)]
        for k in range(1, n - 1):
            book.append((f"TP {k}", round(rng.uniform(0.5, 12), 3), round(rng.uniform(0.5, 12), 3), round(rng.uniform(40, 400), 1) if with_d else None))
        book.append(("BM 2", None, round(rng.uniform(0.5, 12), 3), round(rng.uniform(40, 400), 1) if with_d else None))
        e, sbs, sfs = reduce(start, book)
        known = round(e[-1] + rng.uniform(-0.03, 0.03), 3)
        mis = e[-1] - known
        if with_d:
            cum = [0.0]
            for _, _, _, d in book[1:]:
                cum.append(cum[-1] + d)
            share = [c / cum[-1] for c in cum]
        else:
            share = [i / (n - 1) for i in range(n)]
        mid = n // 2
        out.append(vec(len(out) + 1, {"start_elevation": f"{start} {u}", "shots": book_input(book, u), "end_elevation": f"{known} {u}"},
                       {"result.sum_backsights.value": sbs, "result.sum_foresights.value": sfs, "result.misclosure.value": mis,
                        f"result.stations.{mid}.elevation.value": e[mid], f"result.stations.{mid}.adjusted.value": e[mid] - mis * share[mid],
                        f"result.stations.{n - 1}.adjusted.value": known}, rel=1e-10))
    return out


INDOT = "Indiana Department of Transportation, Survey Procedures, chapter 2 (Use and Care of Level), figure 2-4, closed form level notes"
INDOT_VER = "retrieved 2026-09-24"


def intersection():
    out = []
    # The two-solution scenario: circles of 300 ft and 250 ft about points 400 ft apart on an east-west line.
    a, b, r1, r2 = (1000.0, 1000.0), (1000.0, 1400.0), 300.0, 250.0
    x = (r1 * r1 - r2 * r2 + 400 * 400) / 800
    h = math.sqrt(r1 * r1 - x * x)
    # Facing east from the first point, north is on the left.
    out.append(vec(1, {"northing1": "1000 ft", "easting1": "1000 ft", "distance1": "300 ft", "northing2": "1000 ft", "easting2": "1400 ft", "distance2": "250 ft"},
                   {"result.count": 2.0, "result.solutions.0.label": "left of the baseline", "result.solutions.0.northing.value": 1000 + h, "result.solutions.0.easting.value": 1000 + x,
                    "result.solutions.1.label": "right of the baseline", "result.solutions.1.northing.value": 1000 - h}, SPEC, "2026"))
    # Bearing-bearing: from (0,0) on N 45° E and from (0,100) on N 45° W meet at (50, 50).
    out.append(vec(2, {"northing1": "0 m", "easting1": "0 m", "direction1": "N 45°00'00\" E", "northing2": "0 m", "easting2": "100 m", "direction2": "N 45°00'00\" W"},
                   {"result.count": 1.0, "result.solutions.0.northing.value": 50.0, "result.solutions.0.easting.value": 50.0}))
    # Bearing-distance: due north from (0,0), a 50 m circle about (40, 30) meets it at N = 0 and N = 80.
    out.append(vec(3, {"northing1": "0 m", "easting1": "0 m", "direction1": "0", "northing2": "40 m", "easting2": "30 m", "distance2": "50 m"},
                   {"result.count": 2.0, "result.solutions.0.northing.value": 0.0, "result.solutions.1.northing.value": 80.0}))
    # Tangent circles meet once.
    out.append(vec(4, {"northing1": "0 ft", "easting1": "0 ft", "distance1": "60 ft", "northing2": "0 ft", "easting2": "100 ft", "distance2": "40 ft"},
                   {"result.count": 1.0, "result.solutions.0.easting.value": 60.0}))
    out.append(vec(5, {"northing1": "0 ft", "easting1": "0 ft", "direction1": "N 10 E", "northing2": "0 ft", "easting2": "100 ft", "direction2": "N 10 E"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(6, {"northing1": "0 ft", "easting1": "0 ft", "distance1": "10 ft", "northing2": "0 ft", "easting2": "100 ft", "distance2": "10 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    # Michigan DOT survey manual, part III, section 3.6.1 and figure 3.26: from
    # A (X 5447.330, Y 4080.822) on 334°48'47" and B (X 5752.796, Y 4377.864) on
    # 308°39'58", C is at X 5039.038, Y 4948.999.
    out.append(vec(7, {"northing1": "4080.822 ft", "easting1": "5447.330 ft", "direction1": "334°48'47\"",
                       "northing2": "4377.864 ft", "easting2": "5752.796 ft", "direction2": "308°39'58\""},
                   {"result.count": 1.0, "result.solutions.0.northing.value": 4948.999, "result.solutions.0.easting.value": 5039.038}, MDOT, MDOT_VER))
    out[-1]["tolerance"] = {"result.count": {"abs": 0}, "result.solutions.0.northing.value": {"abs": 0.001}, "result.solutions.0.easting.value": {"abs": 0.001}}
    rng = random.Random(3261)
    az = lambda dn, de: math.degrees(math.atan2(de, dn)) % 360
    def pt():
        return round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3)
    # Two lines toward a point ahead of both.
    while len(out) < 12:
        (na, ea), (nb, eb), (nc, ec) = pt(), pt(), pt()
        a1, a2 = az(nc - na, ec - ea), az(nc - nb, ec - eb)
        if min(abs(a1 - a2) % 180, 180 - abs(a1 - a2) % 180) < 10:
            continue
        a1, a2 = round(a1, 6), round(a2, 6)
        r1, r2 = math.radians(a1), math.radians(a2)
        det = math.sin(r1) * -math.cos(r2) + math.sin(r2) * math.cos(r1)
        t = ((eb - ea) * -math.cos(r2) + math.sin(r2) * (nb - na)) / det
        out.append(vec(len(out) + 1, {"northing1": f"{na} ft", "easting1": f"{ea} ft", "direction1": f"{a1}",
                                      "northing2": f"{nb} ft", "easting2": f"{eb} ft", "direction2": f"{a2}"},
                       {"result.count": 1.0, "result.solutions.0.northing.value": na + t * math.cos(r1),
                        "result.solutions.0.easting.value": ea + t * math.sin(r1)}, rel=1e-9))
    # Two circles: the left and right of the baseline from the first point to the second.
    while len(out) < 17:
        (na, ea), (nb, eb) = pt(), pt()
        d = math.hypot(nb - na, eb - ea)
        r1 = round(rng.uniform(0.3, 1.2) * d, 3)
        r2 = round(rng.uniform(0.3, 1.2) * d, 3)
        if not (abs(r1 - r2) + 1 < d < r1 + r2 - 1):
            continue
        x = (r1 * r1 - r2 * r2 + d * d) / (2 * d)
        h = math.sqrt(r1 * r1 - x * x)
        un, ue = (nb - na) / d, (eb - ea) / d
        left = (na + x * un + h * ue, ea + x * ue - h * un)
        right = (na + x * un - h * ue, ea + x * ue + h * un)
        out.append(vec(len(out) + 1, {"northing1": f"{na} ft", "easting1": f"{ea} ft", "distance1": f"{r1} ft",
                                      "northing2": f"{nb} ft", "easting2": f"{eb} ft", "distance2": f"{r2} ft"},
                       {"result.count": 2.0, "result.solutions.0.label": "left of the baseline",
                        "result.solutions.0.northing.value": left[0], "result.solutions.0.easting.value": left[1],
                        "result.solutions.1.label": "right of the baseline",
                        "result.solutions.1.northing.value": right[0], "result.solutions.1.easting.value": right[1]}, rel=1e-9))
    # A line and a circle crossing it twice ahead of the start, nearest first.
    while len(out) < 22:
        (na, ea) = pt()
        a1 = round(rng.uniform(0, 360), 6) % 360
        r = math.radians(a1)
        t1, t2 = sorted([rng.uniform(100, 2000), rng.uniform(100, 2000)])
        if t2 - t1 < 50:
            continue
        mid, half = (t1 + t2) / 2, (t2 - t1) / 2
        off = rng.uniform(-800, 800)
        nb = na + mid * math.cos(r) - off * math.sin(r)
        eb = ea + mid * math.sin(r) + off * math.cos(r)
        nb, eb = round(nb, 3), round(eb, 3)
        # Recompute exactly from the rounded center.
        pn, pe = nb - na, eb - ea
        proj = pn * math.cos(r) + pe * math.sin(r)
        perp2 = pn * pn + pe * pe - proj * proj
        rad = round(math.sqrt(perp2 + half * half), 3)
        q = math.sqrt(rad * rad - perp2)
        s1, s2 = proj - q, proj + q
        if s1 <= 1:
            continue
        out.append(vec(len(out) + 1, {"northing1": f"{na} ft", "easting1": f"{ea} ft", "direction1": f"{a1}",
                                      "northing2": f"{nb} ft", "easting2": f"{eb} ft", "distance2": f"{rad} ft"},
                       {"result.count": 2.0,
                        "result.solutions.0.northing.value": na + s1 * math.cos(r), "result.solutions.0.easting.value": ea + s1 * math.sin(r),
                        "result.solutions.1.northing.value": na + s2 * math.cos(r), "result.solutions.1.easting.value": ea + s2 * math.sin(r)}, rel=1e-9))
    out.append(vec(len(out) + 1, {"northing1": "0 ft", "easting1": "0 ft", "direction1": "S 45 W", "northing2": "0 ft", "easting2": "100 ft", "direction2": "S 45 E"},
                   {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def named_intersection(kind):
    rng = random.Random({"bearing-bearing": 32611, "bearing-distance": 32612, "distance-distance": 32613}[kind])
    out = []

    def line_line(a, az1, b, az2):
        r1, r2 = math.radians(az1), math.radians(az2)
        c1, s1, c2, s2 = math.cos(r1), math.sin(r1), math.cos(r2), math.sin(r2)
        det = c1 * -s2 - s1 * -c2
        t = ((b[0] - a[0]) * -s2 - (b[1] - a[1]) * -c2) / det
        w = (c1 * (b[1] - a[1]) - s1 * (b[0] - a[0])) / det
        return (a[0] + t * c1, a[1] + t * s1), t, w

    def line_circle(a, azimuth, center, radius):
        r = math.radians(azimuth)
        c, s = math.cos(r), math.sin(r)
        dn, de = a[0] - center[0], a[1] - center[1]
        bq = 2 * (c * dn + s * de)
        cq = dn * dn + de * de - radius * radius
        root = math.sqrt(max(0.0, bq * bq - 4 * cq))
        ts = [t for t in ((-bq - root) / 2, (-bq + root) / 2) if t >= -1e-9]
        return [(a[0] + t * c, a[1] + t * s) for t in ts]

    def circle_circle(a, r1, b, r2):
        distance = math.hypot(b[0] - a[0], b[1] - a[1])
        x = (r1 * r1 - r2 * r2 + distance * distance) / (2 * distance)
        h = math.sqrt(max(0.0, r1 * r1 - x * x))
        un, ue = (b[0] - a[0]) / distance, (b[1] - a[1]) / distance
        return [
            (a[0] + x * un + h * ue, a[1] + x * ue - h * un),
            (a[0] + x * un - h * ue, a[1] + x * ue + h * un),
        ]

    if kind == "bearing-bearing":
        out.append(vec(1, {"northing1": "4080.822 ft", "easting1": "5447.330 ft", "direction1": "334°48'47\"",
                           "northing2": "4377.864 ft", "easting2": "5752.796 ft", "direction2": "308°39'58\""},
                       {"result.count": 1.0, "result.solutions.0.northing.value": 4948.999,
                        "result.solutions.0.easting.value": 5039.038}, MDOT, MDOT_VER))
        out[-1]["tolerance"] = {"result.count": {"abs": 0}, "result.solutions.0.northing.value": {"abs": 0.001},
                                "result.solutions.0.easting.value": {"abs": 0.001}}
        out.append(vec(2, {"northing1": "0 m", "easting1": "0 m", "direction1": "N 45 E",
                           "northing2": "0 m", "easting2": "100 m", "direction2": "N 45 W"},
                       {"result.count": 1.0, "result.solutions.0.northing.value": 50.0,
                        "result.solutions.0.easting.value": 50.0}))
        while len(out) < 20:
            a = (round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3))
            b = (round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3))
            target = (rng.uniform(1000, 9000), rng.uniform(1000, 9000))
            az1 = round(math.degrees(math.atan2(target[1] - a[1], target[0] - a[0])) % 360, 9)
            az2 = round(math.degrees(math.atan2(target[1] - b[1], target[0] - b[0])) % 360, 9)
            crossing = min(abs(az1 - az2) % 180, 180 - abs(az1 - az2) % 180)
            if crossing < 10:
                continue
            p, t, w = line_line(a, az1, b, az2)
            if min(t, w) <= 1:
                continue
            unit_name = ["ft", "m", "ftUS"][len(out) % 3]
            out.append(vec(len(out) + 1, {
                "northing1": f"{a[0]} {unit_name}", "easting1": f"{a[1]} {unit_name}", "direction1": f"{az1}",
                "northing2": f"{b[0]} {unit_name}", "easting2": f"{b[1]} {unit_name}", "direction2": f"{az2}"},
                {"result.count": 1.0, "result.solutions.0.northing.value": p[0], "result.solutions.0.easting.value": p[1]}, rel=1e-9))
        invalid = [
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "N 10 E", "northing2": "0 ft", "easting2": "100 ft", "direction2": "N 10 E"}, "/direction2"),
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "S 45 W", "northing2": "0 ft", "easting2": "100 ft", "direction2": "S 45 E"}, "/direction2"),
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "45", "northing2": "0 ftUS", "easting2": "100 ftUS", "direction2": "315"}, None),
        ]
    elif kind == "bearing-distance":
        out.append(vec(1, {"northing1": "0 m", "easting1": "0 m", "direction1": "0", "northing2": "40 m", "easting2": "30 m", "distance2": "50 m"},
                       {"result.count": 2.0, "result.solutions.0.northing.value": 0.0,
                        "result.solutions.1.northing.value": 80.0}, SPEC, "2026"))
        while len(out) < 20:
            a = (round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3))
            azimuth = round(rng.uniform(0, 360), 9)
            angle = math.radians(azimuth)
            midpoint = rng.uniform(300, 1800)
            half = rng.uniform(60, min(250, midpoint - 10))
            offset = rng.uniform(-500, 500)
            center = (round(a[0] + midpoint * math.cos(angle) - offset * math.sin(angle), 3),
                      round(a[1] + midpoint * math.sin(angle) + offset * math.cos(angle), 3))
            dn, de = center[0] - a[0], center[1] - a[1]
            projection = dn * math.cos(angle) + de * math.sin(angle)
            perpendicular2 = dn * dn + de * de - projection * projection
            radius = round(math.sqrt(max(0.0, perpendicular2) + half * half), 6)
            points = line_circle(a, azimuth, center, radius)
            if len(points) != 2:
                continue
            unit_name = ["m", "ft", "ftUS"][len(out) % 3]
            out.append(vec(len(out) + 1, {
                "northing1": f"{a[0]} {unit_name}", "easting1": f"{a[1]} {unit_name}", "direction1": f"{azimuth}",
                "northing2": f"{center[0]} {unit_name}", "easting2": f"{center[1]} {unit_name}", "distance2": f"{radius} {unit_name}"},
                {"result.count": 2.0, "result.solutions.0.northing.value": points[0][0], "result.solutions.0.easting.value": points[0][1],
                 "result.solutions.1.northing.value": points[1][0], "result.solutions.1.easting.value": points[1][1]}, rel=1e-9))
        invalid = [
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "0", "northing2": "0 ft", "easting2": "100 ft", "distance2": "10 ft"}, "/distance2"),
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "180", "northing2": "100 ft", "easting2": "0 ft", "distance2": "10 ft"}, "/direction1"),
            ({"northing1": "0 ft", "easting1": "0 ft", "direction1": "0", "northing2": "0 ftUS", "easting2": "10 ftUS", "distance2": "5 ftUS"}, None),
        ]
    else:
        a, b, r1, r2 = (0.0, 0.0), (0.0, 100.0), 60.0, 40.0
        points = circle_circle(a, r1, b, r2)
        out.append(vec(1, {"northing1": "0 ft", "easting1": "0 ft", "distance1": "60 ft",
                           "northing2": "0 ft", "easting2": "100 ft", "distance2": "40 ft"},
                       {"result.count": 1.0, "result.solutions.0.label": "the intersection",
                        "result.solutions.0.northing.value": points[0][0], "result.solutions.0.easting.value": points[0][1]}, SPEC, "2026"))
        while len(out) < 20:
            a = (round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3))
            b = (round(rng.uniform(1000, 9000), 3), round(rng.uniform(1000, 9000), 3))
            baseline = math.hypot(b[0] - a[0], b[1] - a[1])
            r1 = round(rng.uniform(0.45, 1.1) * baseline, 6)
            r2 = round(rng.uniform(0.45, 1.1) * baseline, 6)
            if not (abs(r1 - r2) + 1 < baseline < r1 + r2 - 1):
                continue
            points = circle_circle(a, r1, b, r2)
            unit_name = ["ft", "ftUS", "m"][len(out) % 3]
            out.append(vec(len(out) + 1, {
                "northing1": f"{a[0]} {unit_name}", "easting1": f"{a[1]} {unit_name}", "distance1": f"{r1} {unit_name}",
                "northing2": f"{b[0]} {unit_name}", "easting2": f"{b[1]} {unit_name}", "distance2": f"{r2} {unit_name}"},
                {"result.count": 2.0, "result.solutions.0.label": "left of the baseline",
                 "result.solutions.0.northing.value": points[0][0], "result.solutions.0.easting.value": points[0][1],
                 "result.solutions.1.label": "right of the baseline", "result.solutions.1.northing.value": points[1][0],
                 "result.solutions.1.easting.value": points[1][1]}, rel=1e-9))
        invalid = [
            ({"northing1": "0 ft", "easting1": "0 ft", "distance1": "10 ft", "northing2": "0 ft", "easting2": "100 ft", "distance2": "10 ft"}, "/distance2"),
            ({"northing1": "0 ft", "easting1": "0 ft", "distance1": "10 ft", "northing2": "0 ft", "easting2": "0 ft", "distance2": "10 ft"}, "/northing2"),
            ({"northing1": "0 ft", "easting1": "0 ft", "distance1": "10 ft", "northing2": "0 ftUS", "easting2": "10 ftUS", "distance2": "10 ftUS"}, None),
        ]

    for inp, field in invalid:
        expected = {"ok": False, "error.code": "UNIT_MISMATCH" if field is None else "INVALID_INPUT"}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


MDOT = "Michigan Department of Transportation survey manual, part III (Basic Survey Observations), section 3.6.1 and figure 3.26, the line-line intersection example"
MDOT_VER = "retrieved 2026-09-24"


def resection():
    out = []
    az = lambda p, q: math.degrees(math.atan2(q[1] - p[1], q[0] - p[0])) % 360
    A, B, C = (1000.0, 1000.0), (1500.0, 1400.0), (1100.0, 1800.0)
    CTRL = [{"northing": f"{p[0]:g} ft", "easting": f"{p[1]:g} ft"} for p in (A, B, C)]
    # Stations built first, then the angles they would turn: outside, inside, and far off the triangle.
    for i, P in enumerate([(500.0, 1350.0), (1200.0, 1400.0), (300.0, 600.0), (2200.0, 1300.0)], 1):
        ab, bc = (az(P, B) - az(P, A)) % 360, (az(P, C) - az(P, B)) % 360
        out.append(vec(i, {"control": CTRL, "angle_ab": f"{ab!r} deg", "angle_bc": f"{bc!r} deg"},
                       {"result.northing.value": P[0], "result.easting.value": P[1]}, rel=1e-8))
    # The danger-circle scenario: a station just off the circle through A, B, and C.
    ax, ay, bx, by, cx, cy = *A, *B, *C
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    ox = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d
    oy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d
    R = math.hypot(ax - ox, ay - oy)
    P = (ox - 1.01 * R, oy)
    ab, bc = (az(P, B) - az(P, A)) % 360, (az(P, C) - az(P, B)) % 360
    out.append(vec(5, {"control": CTRL, "angle_ab": f"{ab!r} deg", "angle_bc": f"{bc!r} deg"},
                   {"meta.warnings.*.code": "RESECTION_UNSTABLE"}, SPEC, "2026"))
    return out


def angular_closure():
    out = []

    def secs(d, m, s):
        return d * 3600 + m * 60 + s

    # The spec scenario: five interior angles summing to 540°00'25" miss by +25".
    five = [(108, 0, 5), (101, 59, 55), (115, 0, 10), (95, 0, 0), (120, 0, 15)]
    rows = [{"angle": f"{d}°{m:02d}'{s:02d}\""} for d, m, s in five]
    mis = sum(secs(*a) for a in five) - 540 * 3600
    out.append(vec(1, {"angles": rows, "allowable_k": 10}, {"result.misclosure.value": float(mis), "result.allowable.value": 10 * math.sqrt(5),
                                                             "result.closure": "beyond the allowable", "result.correction.value": -mis / 5}, SPEC, "2026"))
    four = [(90, 0, 10), (89, 59, 40), (90, 0, 20), (89, 59, 55)]
    mis = sum(secs(*a) for a in four) - 360 * 3600
    out.append(vec(2, {"angles": [{"angle": f"{d}-{m:02d}-{s:02d}"} for d, m, s in four], "allowable_k": 15},
                   {"result.misclosure.value": float(mis), "result.closure": "within the allowable"}))
    ext = [(270, 0, 5), (270, 0, 0), (269, 59, 50), (270, 0, 0)]
    mis = sum(secs(*a) for a in ext) - 6 * 180 * 3600
    out.append(vec(3, {"angles": [{"angle": f"{d}°{m:02d}'{s:02d}\""} for d, m, s in ext], "kind": "exterior"}, {"result.misclosure.value": float(mis)}))
    tri = [(60, 0, 0), (60, 0, 0), (60, 0, 3)]
    out.append(vec(4, {"angles": [{"angle": f"{d}°{m:02d}'{s:02d}\""} for d, m, s in tri]}, {"result.misclosure.value": 3.0, "result.correction.value": -1.0,
                                                                                           "result.adjusted.2.angle": "60°00'02.0\""}))
    out.append(vec(5, {"angles": [{"angle": "90"}, {"angle": "90"}, {"angle": "90"}, {"angle": "90"}, {"angle": "180"}]}, {"result.misclosure.value": 0.0}))
    out.append(vec(6, {"angles": [{"angle": "90"}, {"angle": "abc"}, {"angle": "90"}]}, {"ok": False, "error.code": "INVALID_INPUT"}))

    # Published seven-sided example: 903 degrees measured versus 900 degrees required,
    # with the -3/7 degree correction shown in table 1.
    walla = [128.5, 129.0, 211.0, 70.5, 80.5, 194.0, 89.5]
    out.append(vec(7, {"angles": [{"angle": f"{a:g}"} for a in walla]},
                   {"result.misclosure.value": 10800.0, "result.correction.value": -10800.0 / 7,
                    "result.sum": "903°00'00.0\"", "result.required_sum": "900°00'00.0\""},
                   WALLA_TRAVERSE, WALLA_TRAVERSE_VER))

    def angle_rows(values):
        return [{"angle": value} for value in values]

    cases = [
        # Exact closures across polygon sizes and both supported angle conventions.
        (angle_rows(["60.1", "59.9", "60"]), {}, 0.0),
        (angle_rows(["108"] * 5), {}, 0.0),
        (angle_rows(["135"] * 8), {}, 0.0),
        (angle_rows(["300"] * 3), {"kind": "exterior"}, 0.0),
        (angle_rows(["252"] * 5), {"kind": "exterior"}, 0.0),
        # DMS text, positive and negative sub-minute misclosures.
        (angle_rows(["90°00'10\"", "89°59'50\"", "90°00'10\"", "89°59'50\""]), {}, 0.0),
        (angle_rows(["60°00'00.1\"", "60°00'00\"", "60°00'00\""]), {}, 0.1),
        (angle_rows(["59°59'59\"", "60°00'00\"", "60°00'00\""]), {}, -1.0),
    ]
    for rows, extra, mis in cases:
        inp = {"angles": rows, **extra}
        out.append(vec(len(out) + 1, inp,
                       {"result.misclosure.value": mis,
                        "result.correction.value": -mis / len(rows)}))

    # Exactly on, just inside, and just outside a 10 sqrt(4) = 20 arcsecond limit.
    for seconds, closure in [(20, "within the allowable"), (19, "within the allowable"), (21, "beyond the allowable")]:
        rows = angle_rows([f"90°00'{seconds / 4:g}\"" for _ in range(4)])
        out.append(vec(len(out) + 1, {"angles": rows, "allowable_k": 10},
                       {"result.misclosure.value": float(seconds), "result.allowable.value": 20.0,
                        "result.closure": closure, "result.correction.value": -seconds / 4}))

    # K = 0 still distinguishes an exact closure from any nonzero miss; omitting K omits the judgment.
    for seconds, closure in [(0, "within the allowable"), (1, "beyond the allowable")]:
        rows = angle_rows([f"60°00'{seconds:g}\"", "60°00'00\"", "60°00'00\""])
        out.append(vec(len(out) + 1, {"angles": rows, "allowable_k": 0},
                       {"result.misclosure.value": float(seconds), "result.allowable.value": 0.0,
                        "result.closure": closure}))
    out.append(vec(len(out) + 1, {"angles": angle_rows(["60°00'03\"", "60°00'00\"", "60°00'00\""])},
                   {"result.misclosure.value": 3.0, "result.correction.value": -1.0}))

    # Domain and list-size failures name invalid input rather than returning partial adjustments.
    for rows in [angle_rows(["0", "90", "90"]), angle_rows(["360", "90", "90"]), angle_rows(["90", "90"])]:
        out.append(vec(len(out) + 1, {"angles": rows}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(len(out) + 1, {"angles": angle_rows(["60", "60", "60"]), "allowable_k": 3600},
                   {"result.misclosure.value": 0.0, "result.allowable.value": 3600 * math.sqrt(3),
                    "result.closure": "within the allowable"}))
    return out


def slope_stake():
    """Catch points solved in closed form, segment by segment, against the tool's iteration."""
    out = []

    def solve(G, w, pts, cut_s, fill_s):
        gw = next(ya + (yb - ya) * (w - xa) / (xb - xa) for (xa, ya), (xb, yb) in zip(pts, pts[1:]) if xa <= w <= xb)
        cut = gw > G
        s = cut_s if cut else fill_s
        sign = 1 if cut else -1
        for (xa, ya), (xb, yb) in zip(pts, pts[1:]):
            if xb <= w:
                continue
            m = (yb - ya) / (xb - xa)
            # ya + m (x - xa) = G + sign (x - w) / s
            x = (G - sign * w / s - ya + m * xa) / (m - sign / s)
            if max(xa, w) - 1e-12 <= x <= xb + 1e-12:
                return x, abs(ya + m * (x - xa) - G), cut
        raise ValueError("no catch")

    def pts_in(pts):
        return [{"offset": f"{x} ft", "elevation": f"{y} ft"} for x, y in pts]

    cases = [(100.0, 16.0, [(0.0, 102.0), (60.0, 108.0)], "right"),  # the scenario: cut on ground rising 10%
             (100.0, 16.0, [(0.0, 98.0), (80.0, 90.0)], "left"),     # fill on falling ground
             (250.0, 12.0, [(0.0, 251.0), (20.0, 252.5), (50.0, 260.0)], "right"),  # a break in the ground
             (50.0, 20.0, [(0.0, 49.0), (30.0, 47.3), (90.0, 40.0)], "right")]
    for i, (G, w, pts, side) in enumerate(cases, 1):
        x, depth, cut = solve(G, w, pts, 2.0, 3.0)
        stake = f"{'C' if cut else 'F'} {depth:.1f} / {x:.1f} {'L' if side == 'left' else 'R'}"
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        out.append(vec(i, {"grade_elevation": f"{G} ft", "half_width": f"{w} ft", "ground": pts_in(pts), "cut_slope": 2, "fill_slope": 3, "side": side},
                       {"result.catch_offset.value": x, "result.cut_fill.value": depth, "result.stake": stake}, src, ver, rel=1e-6))
    out.append(vec(5, {"grade_elevation": "100 ft", "half_width": "16 ft", "ground": pts_in([(0.0, 102.0), (30.0, 140.0)]), "cut_slope": 2},
                   {"ok": False, "error.code": "DID_NOT_CONVERGE"}))
    out.append(vec(6, {"grade_elevation": "100 ft", "half_width": "16 ft", "ground": pts_in([(0.0, 98.0), (60.0, 90.0)]), "cut_slope": 2},
                   {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/fill_slope"}))
    # Indiana DOT Survey Procedures, chapter 6, the slope-stake example: the
    # second trial on each side reads the same rod as the first, so the ground
    # is level there; it is given level from the shoulder out past the catch.
    for G, w, ground, side, stake, x, depth in [(499.0, 22.0, 494.5, "left", "F 4.5 / 35.5 L", 35.5, 4.5),
                                                (497.0, 29.0, 502.0, "right", "C 5.0 / 39.0 R", 39.0, 5.0)]:
        out.append(vec(len(out) + 1, {"grade_elevation": f"{G} ft", "half_width": f"{w} ft",
                                      "ground": pts_in([(w, ground), (w + 30.0, ground)]), "cut_slope": 2, "fill_slope": 3, "side": side},
                       {"result.catch_offset.value": x, "result.cut_fill.value": depth, "result.stake": stake}, INDOT6, INDOT_VER))
        out[-1]["tolerance"] = {"result.catch_offset.value": {"abs": 0.05}, "result.cut_fill.value": {"abs": 0.05}}
    # Random ground: a few breaks, rising or falling, either side, solved in closed form.
    rng = random.Random(626)
    while len(out) < 21:
        G, w = round(rng.uniform(100, 900), 2), round(rng.uniform(8, 30), 1)
        pts, x0, y0 = [], 0.0, G + rng.uniform(-4, 4)
        for _ in range(rng.randrange(2, 5)):
            pts.append((round(x0, 1), round(y0, 2)))
            x0 += rng.uniform(15, 40)
            y0 += rng.uniform(-6, 6)
        pts.append((round(x0 + 120, 1), round(y0 + rng.uniform(-6, 6), 2)))
        cs, fs = rng.choice([1.5, 2.0, 3.0]), rng.choice([2.0, 3.0, 4.0])
        try:
            x, depth, cut = solve(G, w, pts, cs, fs)
        except (ValueError, StopIteration, ZeroDivisionError):
            continue
        if depth < 0.05 or x > pts[-1][0] - 1:
            continue
        side = rng.choice(["left", "right"])
        out.append(vec(len(out) + 1, {"grade_elevation": f"{G} ft", "half_width": f"{w} ft", "ground": pts_in(pts),
                                      "cut_slope": cs, "fill_slope": fs, "side": side},
                       {"result.catch_offset.value": x, "result.cut_fill.value": depth,
                        "result.cut_or_fill": "cut" if cut else "fill"}, rel=1e-6))
    return out


INDOT6 = "Indiana Department of Transportation, Survey Procedures, chapter 6 (Slope Stakes), the worked example (figure 6-2)"


def section_area():
    """Cut and fill by dense numerical integration: a different method from the tool's exact splitting."""
    out = []

    def at(pts, x):
        for (xa, ya), (xb, yb) in zip(pts, pts[1:]):
            if x <= xb:
                return ya + (yb - ya) * (x - xa) / (xb - xa)
        return pts[-1][1]

    def integrate(g, t, n=400000):
        lo, hi = max(g[0][0], t[0][0]), min(g[-1][0], t[-1][0])
        h = (hi - lo) / n
        cut = fill = 0.0
        for k in range(n):
            x = lo + (k + 0.5) * h
            d = at(g, x) - at(t, x)
            if d > 0:
                cut += d * h
            else:
                fill -= d * h
        return cut, fill

    def pts_in(pts, u="ft"):
        return [{"offset": f"{x} {u}", "elevation": f"{y} {u}"} for x, y in pts]

    template = [(-40.0, 94.0), (-28.0, 100.0), (28.0, 100.0), (40.0, 94.0)]
    cases = [
        ([(-40.0, 106.0), (40.0, 96.0)], [(-40.0, 100.0), (40.0, 100.0)]),  # the mixed-section scenario
        ([(-50.0, 103.0), (0.0, 104.0), (50.0, 101.0)], template),
        ([(-45.0, 96.0), (-10.0, 97.5), (20.0, 99.0), (45.0, 101.0)], template),
        ([(-40.0, 90.0), (40.0, 91.0)], template),
    ]
    for i, (g, t) in enumerate(cases, 1):
        cut, fill = integrate(g, t)
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        exp = {"result.cut_area.value": cut, "result.fill_area.value": fill}
        if i == 1:
            exp["result.grade_points.0.offset.value"] = 8.0
        v = vec(i, {"ground": pts_in(g), "template": pts_in(t)}, exp, src, ver)
        for k in ("result.cut_area.value", "result.fill_area.value"):
            v["tolerance"][k] = {"rel": 1e-6, "abs": 1e-6}
        out.append(v)
    out.append(vec(5, {"ground": pts_in([(-10.0, 5.0), (10.0, 5.0)], "m"), "template": pts_in([(-10.0, 5.0), (10.0, 5.0)], "m")}, {"result.cut_area.value": 0.0, "result.fill_area.value": 0.0}))
    out.append(vec(6, {"ground": pts_in([(0.0, 1.0), (10.0, 1.0)]), "template": pts_in([(20.0, 1.0), (30.0, 1.0)])}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def borrow_pit():
    out = []

    def run(ex, fg, a):
        h = [[e - fg for e in r] for r in ex]
        R, C = len(h), len(h[0])
        net = 0.0
        for i in range(R):
            for j in range(C):
                edges = sum([i == 0, i == R - 1, j == 0, j == C - 1])
                w = 4 if edges == 0 else 2 if edges == 1 else 1
                net += w * h[i][j]
        net *= a * a / 4
        cut = fill = 0.0
        for i in range(R - 1):
            for j in range(C - 1):
                hs = [h[i][j], h[i][j + 1], h[i + 1][j + 1], h[i + 1][j]]
                p, n = sum(x for x in hs if x > 0), -sum(x for x in hs if x < 0)
                if n == 0:
                    cut += a * a * p / 4
                elif p == 0:
                    fill += a * a * n / 4
                else:
                    cut += a * a * p * p / (4 * (p + n))
                    fill += a * a * n * n / (4 * (p + n))
        return net, cut, fill

    def rows(g):
        return [{"elevations": ", ".join(str(v) for v in r)} for r in g]

    # The corner-weights scenario: a 3 x 3-node grid.
    g1 = [[102.0, 101.5, 101.0], [101.2, 100.6, 100.2], [100.4, 99.8, 99.2]]
    grids = [(g1, 100.0, 25.0), ([[5.0, 6.0], [7.0, 8.0]], 4.0, 10.0), ([[98.0, 99.0, 100.5, 101.0], [98.5, 99.5, 100.2, 101.5], [99.0, 100.0, 100.8, 102.0]], 100.0, 20.0),
             ([[50.0, 50.0], [50.0, 50.0]], 51.0, 5.0)]
    for i, (g, fg, a) in enumerate(grids, 1):
        net, cut, fill = run(g, fg, a)
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        exp = {"result.net_volume.value": net, "result.cut_volume.value": cut, "result.fill_volume.value": fill}
        if i == 1:
            exp["result.net_cubic_yards.value"] = net / 27
        out.append(vec(i, {"existing": rows(g), "cell_size": f"{a} ft", "finished_grade": f"{fg} ft"}, exp, src, ver, rel=1e-11))
    pr = [[100.5, 100.3, 100.1], [100.4, 100.2, 100.0], [100.3, 100.1, 99.9]]
    h = [[e - p for e, p in zip(re, rp)] for re, rp in zip(g1, pr)]
    net = 25.0 ** 2 / 4 * sum((1 if (i in (0, 2) and j in (0, 2)) else 4 if (i, j) == (1, 1) else 2) * h[i][j] for i in range(3) for j in range(3))
    out.append(vec(5, {"existing": rows(g1), "proposed": rows(pr), "cell_size": "25 ft"}, {"result.net_volume.value": net}, rel=1e-11))
    out.append(vec(6, {"existing": [{"elevations": "1, 2, 3"}, {"elevations": "1, 2"}], "cell_size": "10 ft", "finished_grade": "0 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def curve_layout():
    """Layout checked from the curve's center (rotation about it), not by deflections and chords."""
    out = []

    def fmt(v, metric=False):
        per, dec = (1000, 3) if metric else (100, 2)
        tot = round(v * 10 ** dec)
        whole = tot // (per * 10 ** dec)
        rest = (tot - whole * per * 10 ** dec) / 10 ** dec
        return f"{whole}+{rest:0{7 if metric else 5}.{dec}f}"

    def layout(R, delta, pi, step, right=True, pin=None, pie=None, az=None):
        d = math.radians(delta)
        T, L = R * math.tan(d / 2), R * d
        pc, pt = pi - T, pi - T + L
        sts = [pc]
        s = (pc // step) * step + step
        while s < pt - 1e-9:
            if s > pc + 1e-9:
                sts.append(s)
            s += step
        sts.append(pt)
        pts = None
        if pin is not None:
            a = math.radians(az)
            n0, e0 = pin - T * math.cos(a), pie - T * math.sin(a)
            side = 1 if right else -1
            cn, ce = n0 + R * math.cos(a + side * math.pi / 2), e0 + R * math.sin(a + side * math.pi / 2)
            start = math.atan2(e0 - ce, n0 - cn)
            pts = [(cn + R * math.cos(start + side * (st - pc) / R), ce + R * math.sin(start + side * (st - pc) / R)) for st in sts]
        return pc, pt, T, L, sts, pts

    # The layout scenario: R = 500 ft, Δ = 30°, PI at 12+34.56, every 50 ft; the last deflection is Δ/2.
    pc, pt, T, L, sts, _ = layout(500, 30, 1234.56, 50)
    out.append(vec(1, {"radius": "500 ft", "delta": "30°00'00\"", "pi_station": "12+34.56", "interval": "50 ft"},
                   {"result.pc_station": fmt(pc), "result.pt_station": fmt(pt), "result.tangent.value": T, "result.length.value": L,
                    f"result.rows.{len(sts) - 1}.deflection": "15°00'00.0\"", "result.rows.1.station": fmt(sts[1]),
                    "result.rows.1.chord_from_pc.value": 2 * 500 * math.sin((sts[1] - pc) / 1000)}, SPEC, "2026"))
    # With coordinates, right and left.
    for i, right in enumerate([True, False], 2):
        pc, pt, T, L, sts, pts = layout(800, 40, 2500.0, 100, right, 5000.0, 5000.0, 45.0)
        k = len(sts) - 1
        out.append(vec(i, {"radius": "800 ft", "delta": "40 deg", "pi_station": "25+00", "interval": "100 ft", "turn": "right" if right else "left",
                           "pi_northing": "5000 ft", "pi_easting": "5000 ft", "back_azimuth": "N 45°00'00\" E"},
                       {"result.rows.2.northing.value": pts[2][0], "result.rows.2.easting.value": pts[2][1],
                        f"result.rows.{k}.northing.value": pts[k][0], f"result.rows.{k}.easting.value": pts[k][1]}, rel=1e-10))
    # Metric stationing.
    pc, pt, T, L, sts, _ = layout(300, 25, 1234.567, 20)
    out.append(vec(4, {"radius": "300 m", "delta": "25 deg", "pi_station": "1+234.567", "interval": "20 m"},
                   {"result.pc_station": fmt(pc, True), "result.pt_station": fmt(pt, True), "result.rows.1.station": fmt(sts[1], True)}))
    pc, pt, T, L, sts, _ = layout(1000, 12.5, 5000, 25)
    out.append(vec(5, {"radius": "1000 ft", "delta": "12°30'", "pi_station": "50+00", "interval": "25 ft"}, {"result.length.value": L, "result.tangent.value": T}))
    out.append(vec(6, {"radius": "500 ft", "delta": "30 deg", "pi_station": "12+34.56", "interval": "50 ft", "pi_northing": "0 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def spiral():
    """Spiral elements from the Fresnel integrals by Simpson's rule: independent of the tool's series."""
    out = []

    def fresnel(l, R, Ls, n=20000):
        h = l / n
        sx = sy = 0.0
        for k in range(n + 1):
            s = k * h
            w = 1 if k in (0, n) else (4 if k % 2 else 2)
            t = s * s / (2 * R * Ls)
            sx += w * math.cos(t)
            sy += w * math.sin(t)
        return sx * h / 3, sy * h / 3

    def fmt(v):
        tot = round(v * 100)
        whole = tot // 10000
        return f"{whole}+{(tot - whole * 10000) / 100:05.2f}"

    # Ids 1-4 span spiral angles of 1.4° to 5.7°; ids 7-11 (2026-12-14) carry
    # the series out to 10°, 15°, 20°, 25°, and just under the 30° limit.
    for i, (Ls, R, dd, pi) in [(1, (200.0, 1000.0, 40.0, 5000.0)), (2, (150.0, 800.0, 30.0, 2345.67)), (3, (300.0, 1500.0, 55.0, 10000.0)), (4, (100.0, 2000.0, 12.0, 750.0)),
                               (7, (300.0, 859.4, 35.0, 12000.0)), (8, (500.0, 954.9, 50.0, 25000.0)), (9, (600.0, 859.4, 60.0, 8000.0)),
                               (10, (800.0, 916.7, 70.0, 31415.93)), (11, (1000.0, 955.0, 75.0, 50000.0))]:
        th = Ls / (2 * R)
        X, Y = fresnel(Ls, R, Ls)
        p, k = Y - R * (1 - math.cos(th)), X - R * math.sin(th)
        d = math.radians(dd)
        Ts = (R + p) * math.tan(d / 2) + k
        arc = R * (d - 2 * th)
        ts = pi - Ts
        exp = {"result.x.value": X, "result.y.value": Y, "result.p.value": p, "result.k.value": k, "result.total_tangent.value": Ts,
               "result.arc_length.value": arc, "result.ts_station": fmt(ts), "result.st_station": fmt(ts + 2 * Ls + arc)}
        src, ver = (SPEC, "2026") if i == 1 else (SRC, VER)
        v = vec(i, {"spiral_length": f"{Ls} ft", "radius": f"{R} ft", "delta": f"{dd} deg", "pi_station": fmt(pi)}, exp, src, ver)
        # The spec asks for 0.001 of the unit; the series is held to a millionth
        # up to 20°. Its truncation grows as θ⁸: measured against Simpson's rule,
        # 1.5e-6 ft at 25° on 800 ft and 8.2e-6 ft at 30° on 1,000 ft.
        tight = math.degrees(th) <= 20.5
        for key in ("result.x.value", "result.y.value", "result.p.value", "result.k.value", "result.total_tangent.value"):
            v["tolerance"][key] = {"rel": 0.0, "abs": 1e-6 if tight else 2e-5}
        out.append(v)
    out.append(vec(5, {"spiral_length": "200 ft", "radius": "100 ft", "delta": "40 deg", "pi_station": "50+00"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(6, {"spiral_length": "200 ft", "radius": "1000 ft", "delta": "10 deg", "pi_station": "50+00"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    # The 30° limit itself: 30.01° and 31.8° are refused even with room for the arc.
    out.append(vec(12, {"spiral_length": "1000 ft", "radius": "954.6 ft", "delta": "75 deg", "pi_station": "500+00"}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/spiral_length"}))
    out.append(vec(13, {"spiral_length": "1000 m", "radius": "900 m", "delta": "100 deg", "pi_station": "5+000"}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/spiral_length"}))
    out.sort(key=lambda v: v["id"])
    return out


def sight_distance():
    out = []

    def crest(S, A, h1, h2):
        c = (math.sqrt(h1) + math.sqrt(h2)) ** 2
        L = A * S * S / (200 * c)
        return (L, "S < L: the sight line lies within the curve") if L >= S else (2 * S - 200 * c / A, "S > L: the sight line extends past the curve")

    def sag(S, A, H, beta):
        c = H + S * math.tan(math.radians(beta))
        L = A * S * S / (200 * c)
        return (L, "S < L: the sight line lies within the curve") if L >= S else (max(0.0, 2 * S - 200 * c / A), "S > L: the sight line extends past the curve")

    # The crest scenario: S = 400 ft, A = 5%, h1 3.5 ft, h2 2.0 ft: about 368.3 ft, S > L.
    L, case = crest(400, 5, 3.5, 2.0)
    out.append(vec(1, {"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "3.5 ft", "object_height": "2.0 ft"},
                   {"result.min_length.value": L, "result.case": case, "result.k": L / 5}, SPEC, "2026"))
    L, case = crest(650, 7.5, 3.5, 2.0)
    out.append(vec(2, {"curve": "crest", "sight_distance": "650 ft", "grade_change": 7.5, "eye_height": "3.5 ft", "object_height": "2.0 ft"}, {"result.min_length.value": L, "result.case": case}))
    L, case = sag(500, 6, 2.0, 1.0)
    out.append(vec(3, {"curve": "sag", "sight_distance": "500 ft", "grade_change": 6, "headlight_height": "2 ft", "divergence": "1 deg"}, {"result.min_length.value": L, "result.case": case}))
    L, case = sag(150, 2, 0.6, 1.0)
    out.append(vec(4, {"curve": "sag", "sight_distance": "150 m", "grade_change": 2, "headlight_height": "0.6 m", "divergence": "1 deg"}, {"result.min_length.value": L, "result.case": case}))
    out.append(vec(5, {"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "3.5 ft", "object_height": "2.0 ft", "design_k": 44,
                       "design_k_source": "A design manual's crest K table"}, {"result.design_length.value": 220.0, "result.design_source": "A design manual's crest K table"}))
    out.append(vec(6, {"curve": "crest", "sight_distance": "400 ft", "grade_change": 5}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/eye_height"}))
    # A design K is only taken with the source it came from (trust/citations).
    out.append(vec(7, {"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "3.5 ft", "object_height": "2.0 ft", "design_k": 44},
                   {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/design_k_source"}))

    # FHWA table 20 publishes 38.7 m of sight, 1.5 m eye height, a zero-height
    # object, A = 10%, and 49.8 m of curve for its AASHTO-bicycle row. Rounded
    # source inputs give 49.923 m, within 0.2 m of the published result.
    L, case = crest(38.7, 10, 1.5, 0.0)
    out.append(vec(8, {"curve": "crest", "sight_distance": "38.7 m", "grade_change": 10, "eye_height": "1.5 m", "object_height": "0 m"},
                   {"result.min_length.value": L, "result.case": case, "result.k": L / 10}, FHWA_SIGHT, FHWA_SIGHT_VER))
    out[-1]["tolerance"]["result.min_length.value"] = {"rel": 0.0, "abs": 0.2}

    # Both crest regimes, both unit systems, a zero-height object, and the
    # nonnegative minimum when the short-curve equation falls below zero.
    crest_cases = [
        (33.2, 10, 1.2, 0.0, "m"),
        (120.0, 4.0, 1.08, 0.6, "m"),
        (250.0, 2.0, 3.5, 2.0, "ft"),
        (1000.0, 10.0, 3.5, 2.0, "ft"),
        (20.0, 1.0, 3.5, 2.0, "ft"),
    ]
    for S, A, h1, h2, unit in crest_cases:
        L, case = crest(S, A, h1, h2)
        L = max(0.0, L)
        out.append(vec(len(out) + 1, {"curve": "crest", "sight_distance": f"{S} {unit}", "grade_change": A,
                                      "eye_height": f"{h1} {unit}", "object_height": f"{h2} {unit}"},
                       {"result.min_length.value": L, "result.case": case, "result.k": L / A}))

    # Sag cases span the S < L and S > L branches and metric and US units.
    for S, A, H, beta, unit in [
        (300.0, 4.0, 2.0, 1.0, "ft"),
        (1000.0, 8.0, 2.0, 1.0, "ft"),
        (120.0, 5.0, 0.6, 1.0, "m"),
        (60.0, 1.0, 0.75, 0.5, "m"),
    ]:
        L, case = sag(S, A, H, beta)
        out.append(vec(len(out) + 1, {"curve": "sag", "sight_distance": f"{S} {unit}", "grade_change": A,
                                      "headlight_height": f"{H} {unit}", "divergence": f"{beta} deg"},
                       {"result.min_length.value": L, "result.case": case, "result.k": L / A}))

    L, case = sag(500, 6, 2.0, 1.0)
    out.append(vec(len(out) + 1, {"curve": "sag", "sight_distance": "500 ft", "grade_change": 6,
                                  "headlight_height": "2 ft", "divergence": "1 deg", "design_k": 80,
                                  "design_k_source": "Agency design manual, current edition, sag K table"},
                   {"result.min_length.value": L, "result.case": case, "result.design_length.value": 480.0,
                    "result.design_source": "Agency design manual, current edition, sag K table"}))

    # Every required input and every explicit physical-domain guard is pinned.
    invalid = [
        ({"curve": "crest", "sight_distance": "0 ft", "grade_change": 5, "eye_height": "3.5 ft", "object_height": "2 ft"}, "/sight_distance"),
        ({"curve": "crest", "sight_distance": "400 ft", "grade_change": 0, "eye_height": "3.5 ft", "object_height": "2 ft"}, "/grade_change"),
        ({"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "0 ft", "object_height": "2 ft"}, "/eye_height"),
        ({"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "3.5 ft", "object_height": "-1 ft"}, "/object_height"),
        ({"curve": "sag", "sight_distance": "400 ft", "grade_change": 5, "headlight_height": "0 ft", "divergence": "1 deg"}, "/headlight_height"),
        ({"curve": "sag", "sight_distance": "400 ft", "grade_change": 5, "headlight_height": "2 ft", "divergence": "0 deg"}, "/divergence"),
        ({"curve": "sag", "sight_distance": "400 ft", "grade_change": 5, "headlight_height": "2 ft", "divergence": "90 deg"}, "/divergence"),
        ({"curve": "sag", "sight_distance": "400 ft", "grade_change": 5, "divergence": "1 deg"}, "/headlight_height"),
        ({"curve": "sag", "sight_distance": "400 ft", "grade_change": 5, "headlight_height": "2 ft"}, "/divergence"),
        ({"curve": "crest", "sight_distance": "400 ft", "grade_change": 5, "eye_height": "3.5 ftUS", "object_height": "2 ftUS"}, None),
    ]
    for inp, field in invalid:
        exp = {"ok": False, "error.code": "UNIT_MISMATCH" if field is None else "INVALID_INPUT"}
        if field is not None:
            exp["error.field"] = field
        out.append(vec(len(out) + 1, inp, exp))
    return out


def profile_grades():
    out = []

    def run(pts, limit=None):
        grades = [(b[1] - a[1]) / (b[0] - a[0]) * 100 for a, b in zip(pts, pts[1:])]
        climb = sum(max(0.0, b[1] - a[1]) for a, b in zip(pts, pts[1:]))
        desc = sum(max(0.0, a[1] - b[1]) for a, b in zip(pts, pts[1:]))
        mx = max(grades, key=abs)
        avg = (pts[-1][1] - pts[0][1]) / (pts[-1][0] - pts[0][0]) * 100
        return grades, climb, desc, mx, avg, (sum(abs(g) > limit for g in grades) if limit is not None else None)

    def pin(pts, u="ft"):
        return [{"distance": f"{d} {u}", "elevation": f"{e} {u}"} for d, e in pts]

    # The threshold scenario: an 11% segment against an 8% limit is flagged.
    p1 = [(0.0, 400.0), (100.0, 406.0), (200.0, 417.0), (300.0, 414.0)]
    g, c, d, mx, avg, fl = run(p1, 8)
    out.append(vec(1, {"points": pin(p1), "limit": 8}, {"result.segments.1.grade": g[1], "result.segments.1.over_limit": "yes", "result.segments.0.over_limit": "no",
                                                        "result.flagged": float(fl), "result.max_grade": mx, "result.climb.value": c, "result.descent.value": d}, SPEC, "2026"))
    for i, (pts, lim, u) in enumerate([([(0.0, 10.0), (50.0, 12.5), (80.0, 9.0), (200.0, 15.0)], 10, "m"), ([(0.0, 100.0), (25.0, 99.0), (75.0, 96.5)], None, "ft"),
                                        ([(0.0, 0.0), (10.0, 1.2), (20.0, 2.0), (30.0, 1.0), (40.0, 3.5)], 12, "m")], 2):
        g, c, d, mx, avg, fl = run(pts, lim)
        exp = {"result.max_grade": mx, "result.average_grade": avg, "result.climb.value": c, "result.descent.value": d}
        if fl is not None:
            exp["result.flagged"] = float(fl)
        inp = {"points": pin(pts, u)}
        if lim is not None:
            inp["limit"] = lim
        out.append(vec(i, inp, exp))
    out.append(vec(5, {"points": pin([(0.0, 1.0), (10.0, 1.5)])}, {"result.average_grade": 5.0}))
    out.append(vec(6, {"points": pin([(0.0, 1.0), (0.0, 2.0)])}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def stockpile():
    """One interior apex over a convex base forces the TIN (a fan), so volume = base area x apex height / 3 exactly."""
    out = []

    def xyz(pts, u="ft"):
        return [{"easting": f"{x} {u}", "northing": f"{y} {u}", "elevation": f"{z} {u}"} for x, y, z in pts]

    def area(poly):
        return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(poly, poly[1:] + poly[:1]))) / 2

    cases = [([(0, 0, 100), (50, 0, 100), (50, 50, 100), (0, 50, 100)], (25, 25, 110)),
             ([(0, 0, 100), (50, 0, 100), (50, 50, 100), (0, 50, 100)], (10, 35, 107.5)),
             ([(0, 0, 20), (60, 0, 20), (30, 40, 20)], (30, 15, 26)),
             ([(0, 0, 10), (40, 0, 12), (40, 30, 14), (0, 30, 12)], (20, 15, 20))]
    for i, (base, apex) in enumerate(cases, 1):
        # The base plane (these bases are planar): z = a + b x + c y, fitted exactly.
        (x0, y0, z0), (x1, y1, z1), (x2, y2, z2) = base[0], base[1], base[2]
        det = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)
        b = ((z1 - z0) * (y2 - y0) - (z2 - z0) * (y1 - y0)) / det
        c = ((x1 - x0) * (z2 - z0) - (x2 - x0) * (z1 - z0)) / det
        a = z0 - b * x0 - c * y0
        h = apex[2] - (a + b * apex[0] + c * apex[1])
        A = area([(p[0], p[1]) for p in base])
        out.append(vec(i, {"base": xyz(base), "surface": xyz([apex])}, {"result.volume.value": A * h / 3, "result.base_area.value": float(A), "result.cubic_yards.value": A * h / 3 / 27}, rel=1e-10))
    out.append(vec(5, {"base": xyz([(0, 0, 0), (10, 0, 0), (20, 0, 0)]), "surface": xyz([(5, 1, 3)])}, {"ok": False, "error.code": "INVALID_INPUT"}))
    out.append(vec(6, {"base": xyz([(0, 0, 0), (10, 0, 0), (10, 10, 0)]), "surface": xyz([(0, 0, 5)])}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def solid_volume():
    out = []
    pi = math.pi
    out.append(vec(1, {"shape": "cone", "radius": "20 ft", "height": "12 ft"}, {"result.volume.value": pi * 400 * 12 / 3, "result.cubic_yards.value": pi * 400 * 12 / 3 / 27}))
    out.append(vec(2, {"shape": "frustum", "radius": "10 m", "top_radius": "4 m", "height": "6 m"}, {"result.volume.value": pi * 6 * (100 + 40 + 16) / 3}))
    out.append(vec(3, {"shape": "prism", "base_area": "150 ft2", "height": "40 ft"}, {"result.volume.value": 6000.0}))
    h = 15 * math.tan(math.radians(34))
    out.append(vec(4, {"shape": "cone", "radius": "15 ft", "repose_angle": "34 deg", "repose_source": "measured on site"}, {"result.height_used.value": h, "result.volume.value": pi * 225 * h / 3, "result.repose_source": "measured on site"}))
    out.append(vec(5, {"shape": "cone", "radius": "15 ft", "repose_angle": "34 deg"}, {"ok": False, "error.code": "INVALID_INPUT", "error.field": "/repose_source"}))
    out.append(vec(6, {"shape": "frustum", "radius": "10 m", "height": "6 m"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def station_offset():
    """Checked by rotating the point into the line's frame with a rotation matrix."""
    out = []

    def fmt(v):
        tot = round(v * 100)
        whole = tot // 10000
        return f"{whole}+{(tot - whole * 10000) / 100:05.2f}"

    def frame(sn, se, az, pn, pe):
        a = math.radians(az)
        # Rotate by -az: north along the line, east to its right.
        dn, de = pn - sn, pe - se
        return dn * math.cos(a) + de * math.sin(a), -dn * math.sin(a) + de * math.cos(a)

    for i, (sn, se, s0, az, pn, pe) in enumerate([(5000, 5000, 1000, 60, 5300, 5400), (0, 0, 0, 0, 50, -20), (1000, 2000, 500, 225, 900, 1950), (200, 300, 1250, 135, 150, 400)], 1):
        along, off = frame(sn, se, az, pn, pe)
        side = "right" if off > 0 else "left" if off < 0 else "on the line"
        out.append(vec(i, {"start_northing": f"{sn} ft", "start_easting": f"{se} ft", "start_station": fmt(s0), "direction": f"{az}", "northing": f"{pn} ft", "easting": f"{pe} ft"},
                       {"result.station": fmt(s0 + along), "result.offset.value": off, "result.side": side,
                        "result.foot_northing.value": sn + along * math.cos(math.radians(az)), "result.foot_easting.value": se + along * math.sin(math.radians(az))}, rel=1e-11))
    # And back: the point at 13+50, 12.5 ft left of a line N 60 E from 10+00.
    a = math.radians(60)
    along, off = 350, -12.5
    pn, pe = 5000 + along * math.cos(a) - off * math.sin(a), 5000 + along * math.sin(a) + off * math.cos(a)
    out.append(vec(5, {"start_northing": "5000 ft", "start_easting": "5000 ft", "start_station": "10+00", "direction": "60", "station": "13+50", "offset": "-12.5 ft"},
                   {"result.northing.value": pn, "result.easting.value": pe, "result.side": "left"}, rel=1e-11))
    out.append(vec(6, {"start_northing": "0 ft", "start_easting": "0 ft", "direction": "0"}, {"ok": False, "error.code": "INVALID_INPUT"}))
    return out


def named_station_offset(mode):
    rng = random.Random({"perpendicular-foot": 44101, "point-from-station-offset": 44102}[mode])

    def fmt(value, metric=False):
        per, decimals = (1000, 3) if metric else (100, 2)
        scale = 10 ** decimals
        total = round(value * scale)
        whole = total // (per * scale)
        rest = (total - whole * per * scale) / scale
        width = 7 if metric else 5
        return f"{whole}+{rest:0{width}.{decimals}f}"

    def fmt_result(value, metric=False):
        per, decimals = (1000, 3) if metric else (100, 2)
        scale = 10 ** decimals
        total = round(abs(value) * scale)
        whole = total // (per * scale)
        rest = (total - whole * per * scale) / scale
        width = 7 if metric else 5
        return f"{'-' if value < 0 else ''}{whole}+{rest:0{width}.{decimals}f}"

    def station_value(value, metric=False):
        decimals = 3 if metric else 2
        return round(value, decimals)

    def solve(sn, se, s0, azimuth, along, offset, metric=False):
        angle = math.radians(azimuth)
        tn, te = math.cos(angle), math.sin(angle)
        rn, re = -te, tn
        offset = float(offset)
        return {
            "result.station": fmt_result(s0 + along, metric),
            "result.offset.value": offset,
            "result.side": "right" if offset > 0 else "left" if offset < 0 else "on the line",
            "result.foot_northing.value": sn + along * tn,
            "result.foot_easting.value": se + along * te,
            "result.northing.value": sn + along * tn + offset * rn,
            "result.easting.value": se + along * te + offset * re,
        }

    out = []
    if mode == "perpendicular-foot":
        out.append(vec(1, {"start_northing": "0 ft", "start_easting": "0 ft", "start_station": "0+00", "direction": "0",
                           "northing": "50 ft", "easting": "-20 ft"}, solve(0, 0, 0, 0, 50, -20.0)))
    else:
        out.append(vec(1, {"start_northing": "5000 ft", "start_easting": "5000 ft", "start_station": "10+00", "direction": "60",
                           "station": "13+50", "offset": "-12.5 ft"}, solve(5000, 5000, 1000, 60, 350, -12.5)))

    while len(out) < 20:
        sn, se = round(rng.uniform(-5000, 9000), 3), round(rng.uniform(-5000, 9000), 3)
        s0 = rng.uniform(-500, 3000)
        azimuth = round(rng.uniform(0, 360), 9)
        along = round(rng.uniform(-1000, 2500), 6)
        offset = round(rng.uniform(-250, 250), 6)
        if abs(offset) < 1:
            offset = 0.0
        unit_name = ["ft", "ftUS", "m"][len(out) % 3]
        metric = unit_name == "m"
        s0 = station_value(s0, metric)
        angle = math.radians(azimuth)
        inp = {
            "start_northing": f"{sn} {unit_name}",
            "start_easting": f"{se} {unit_name}",
            "start_station": fmt(s0, metric),
        }
        if len(out) % 2:
            inp["direction"] = f"{azimuth}"
            azimuth_used = azimuth
        else:
            line_length = 1000.0
            end_northing = sn + line_length * math.cos(angle)
            end_easting = se + line_length * math.sin(angle)
            inp["end_northing"] = f"{end_northing} {unit_name}"
            inp["end_easting"] = f"{end_easting} {unit_name}"
            azimuth_used = math.degrees(math.atan2(end_easting - se, end_northing - sn)) % 360
        if mode == "perpendicular-foot":
            point = solve(sn, se, s0, azimuth_used, along, offset, metric)
            point_northing = point["result.northing.value"]
            point_easting = point["result.easting.value"]
            inp["northing"] = f"{point_northing} {unit_name}"
            inp["easting"] = f"{point_easting} {unit_name}"
            used_angle = math.radians(azimuth_used)
            dn, de = point_northing - sn, point_easting - se
            along_used = dn * math.cos(used_angle) + de * math.sin(used_angle)
            offset_used = -dn * math.sin(used_angle) + de * math.cos(used_angle)
            expected = solve(sn, se, s0, azimuth_used, along_used, offset_used, metric)
        else:
            target_station = station_value(s0 + along, metric)
            inp["station"] = fmt(target_station, metric)
            inp["offset"] = f"{offset} {unit_name}"
            expected = solve(sn, se, s0, azimuth_used, target_station - s0, offset, metric)
        out.append(vec(len(out) + 1, inp, expected, rel=1e-9))

    common_invalid = [
        ({"start_northing": "0 ft", "start_easting": "0 ft", "direction": "bad"}, "INVALID_INPUT", "/direction"),
        ({"start_northing": "0 ft", "start_easting": "0 ft", "end_northing": "0 ft", "end_easting": "0 ft"}, "INVALID_INPUT", "/end_northing"),
    ]
    if mode == "perpendicular-foot":
        invalid = [
            ({**inp, "northing": "10 ft", "easting": "5 ft"}, code, field)
            for inp, code, field in common_invalid
        ]
        invalid.append(({"start_northing": "0 ft", "start_easting": "0 ft", "direction": "0", "northing": "10 ftUS", "easting": "5 ftUS"}, "UNIT_MISMATCH", None))
    else:
        invalid = [
            ({**inp, "station": "1+00", "offset": "5 ft"}, code, field)
            for inp, code, field in common_invalid
        ]
        invalid.append(({"start_northing": "0 ft", "start_easting": "0 ft", "direction": "0", "station": "1+00", "offset": "5 ftUS"}, "UNIT_MISMATCH", None))
    for inp, code, field in invalid:
        expected = {"ok": False, "error.code": code}
        if field:
            expected["error.field"] = field
        out.append(vec(len(out) + 1, inp, expected, SPEC, "2026"))
    return out


def unequal_vertical():
    """Checked two ways: equal halves must reproduce the spec's crest scenario, and every
    case must meet each tangent and itself smoothly under the PVI."""
    out = []

    def fmt(v, metric=False):
        dec, per = (3, 1000) if metric else (2, 100)
        scale = 10 ** dec
        tot = round(abs(v) * scale)
        whole = tot // (per * scale)
        rest = (tot - whole * per * scale) / scale
        return f"{'-' if v < 0 else ''}{whole}+{rest:0{7 if metric else 5}.{dec}f}"

    def solve(g1, g2, l1, l2, pvi, e):
        g1, g2 = g1 / 100, g2 / 100
        gc = (l1 * g1 + l2 * g2) / (l1 + l2)
        r1, r2 = (gc - g1) / l1, (g2 - gc) / l2
        epvc, ecvc = e - g1 * l1, e + l1 * l2 * (g2 - g1) / (2 * (l1 + l2))
        turn = None
        for r, g, s0, L, e0 in ((r1, g1, pvi - l1, l1, epvc), (r2, gc, pvi, l2, ecvc)):
            if r and 0 <= -g / r <= L:
                x = -g / r
                turn = (s0 + x, e0 + g * x + r * x * x / 2)
                break
        return gc * 100, epvc, ecvc, e + g2 * l2, turn

    def elevation(g1, g2, l1, l2, pvi, e, station):
        g1, g2 = g1 / 100, g2 / 100
        gc = (l1 * g1 + l2 * g2) / (l1 + l2)
        epvc = e - g1 * l1
        ecvc = e + l1 * l2 * (g2 - g1) / (2 * (l1 + l2))
        if station <= pvi - l1:
            return epvc + g1 * (station - (pvi - l1))
        if station <= pvi:
            x = station - (pvi - l1)
            return epvc + g1 * x + (gc - g1) / l1 * x * x / 2
        if station <= pvi + l2:
            x = station - pvi
            return ecvc + gc * x + (g2 - gc) / l2 * x * x / 2
        epvt = e + g2 * l2
        return epvt + g2 * (station - (pvi + l2))

    # Equal halves: the spec scenario (PVC 7+00 at 94.00, high point 9+40 at 96.40).
    gc, epvc, ecvc, epvt, turn = solve(2, -3, 300, 300, 1000, 100)
    assert abs(turn[0] - 940) < 1e-9 and abs(turn[1] - 96.4) < 1e-9 and abs(epvc - 94) < 1e-12
    out.append(vec(1, {"g1": 2, "g2": -3, "length1": "300 ft", "length2": "300 ft", "pvi_station": "10+00", "pvi_elevation": "100 ft"},
                   {"result.pvc_station": "7+00.00", "result.pvc_elevation.value": 94.0, "result.turning_station": "9+40.00", "result.turning_elevation.value": 96.4}, SPEC, "2026"))
    for i, (g1, g2, l1, l2, pvi, e) in enumerate([(2, -3, 200, 400, 1000, 100), (-4, 1.5, 350, 150, 2500, 250), (1, 3, 100, 300, 500, 50)], 2):
        gc, epvc, ecvc, epvt, turn = solve(g1, g2, l1, l2, pvi, e)
        exp = {"result.cvc_elevation.value": ecvc, "result.cvc_grade": gc, "result.pvc_elevation.value": epvc, "result.pvt_elevation.value": epvt}
        if turn:
            exp["result.turning_station"] = fmt(turn[0])
            exp["result.turning_elevation.value"] = turn[1]
        else:
            exp["result.turning"] = "no high or low point lies on the curve"
        out.append(vec(i, {"g1": g1, "g2": g2, "length1": f"{l1} ft", "length2": f"{l2} ft", "pvi_station": fmt(pvi), "pvi_elevation": f"{e} ft"}, exp, rel=1e-11))
    # Elevation at a station on the second parabola.
    gc, epvc, ecvc, epvt, _ = solve(2, -3, 200, 400, 1000, 100)
    x = 150
    out.append(vec(5, {"g1": 2, "g2": -3, "length1": "200 ft", "length2": "400 ft", "pvi_station": "10+00", "pvi_elevation": "100 ft", "at_station": "11+50"},
                   {"result.elevation.value": ecvc + gc / 100 * x + ((-0.03 - gc / 100) / 400) * x * x / 2}, rel=1e-11))
    out.append(vec(6, {"g1": 2, "g2": -3, "length1": "0 ft", "length2": "400 ft", "pvi_station": "10+00", "pvi_elevation": "100 ft"}, {"ok": False, "error.code": "INVALID_INPUT"}))

    # Preserve the hand-worked curve-under-PVI regression added after the
    # first generator pass.
    out.append(vec(7, {"g1": 2, "g2": -3, "length1": "300 ft", "length2": "300 ft", "pvi_station": "10+00", "pvi_elevation": "100 ft"},
                   {"result.cvc_elevation.value": 96.25,
                    "summary": "The curve runs PVC 7+00.00 to PVT 13+00.00. At the PVI station it is at 96.25 ft, and the PVI is at 100 ft; the high point is on the curve."},
                   "Worked by hand: curve elevation at the PVI station = 100 + 300 x 300 x (-0.03 - 0.02) / (2 x 600) = 96.25 ft, 3.75 ft below the PVI (Ghilani and Wolf 2021, ch. 25)",
                   "Elementary Surveying, 16th edition (2021)"))

    # Published problem 25.15: +2.50% to -1.25% at 60+00 and 3310.00 ft,
    # with 600 ft before and 400 ft after. The source prints 61+00 as
    # 3306.219 ft; the unrounded equation gives 3306.21875 ft.
    gc, epvc, ecvc, epvt, turn = solve(2.5, -1.25, 600, 400, 6000, 3310)
    out.append(vec(8, {"g1": 2.5, "g2": -1.25, "length1": "600 ft", "length2": "400 ft", "pvi_station": "60+00",
                       "pvi_elevation": "3310 ft", "at_station": "61+00"},
                   {"result.pvc_station": "54+00.00", "result.pvc_elevation.value": epvc,
                    "result.cvc_elevation.value": ecvc, "result.pvt_station": "64+00.00",
                    "result.pvt_elevation.value": epvt, "result.elevation.value": elevation(2.5, -1.25, 600, 400, 6000, 3310, 6100)},
                   GHILANI_UNEQUAL, GHILANI_UNEQUAL_VER))
    out[-1]["tolerance"]["result.elevation.value"] = {"rel": 0.0, "abs": 0.001}

    # Independent equation evaluations span crest, sag, monotone, straight,
    # endpoint turning points, metric stationing, and tangent extensions.
    cases = [
        (-2, 3, 250, 450, 1200, 500, 1100, "ft"),
        (3, -1, 200, 350, 4300, 268.473, 4400, "m"),
        (-1, -3, 150, 250, 2000, 100, 2200, "ft"),
        (1, 1, 100, 300, 500, 50, 600, "ft"),
        (-4, 2, 500, 100, 1000, 300, 950, "ft"),
        (0, 3, 100, 200, 500, 50, 500, "ft"),
        (2, 0, 200, 100, 800, 80, 900, "ft"),
        (-1.5, 2.5, 180, 420, 2300, 150, 2750, "m"),
    ]
    for g1, g2, l1, l2, pvi, e, at, unit in cases:
        metric = unit == "m"
        gc, epvc, ecvc, epvt, turn = solve(g1, g2, l1, l2, pvi, e)
        exp = {"result.pvc_station": fmt(pvi - l1, metric), "result.pvc_elevation.value": epvc,
               "result.pvt_station": fmt(pvi + l2, metric), "result.pvt_elevation.value": epvt,
               "result.cvc_elevation.value": ecvc, "result.cvc_grade": gc,
               "result.elevation.value": elevation(g1, g2, l1, l2, pvi, e, at)}
        if turn:
            exp["result.turning_station"] = fmt(turn[0], metric)
            exp["result.turning_elevation.value"] = turn[1]
        else:
            exp["result.turning"] = "no high or low point lies on the curve"
        out.append(vec(len(out) + 1, {"g1": g1, "g2": g2, "length1": f"{l1} {unit}", "length2": f"{l2} {unit}",
                                      "pvi_station": fmt(pvi, metric), "pvi_elevation": f"{e} {unit}", "at_station": fmt(at, metric)}, exp, rel=1e-11))

    invalid = [
        ({"g1": 2, "g2": -3, "length1": "300 ft", "length2": "0 ft", "pvi_elevation": "100 ft"}, "INVALID_INPUT", "/length2"),
        ({"g1": 2, "g2": -3, "length1": "-1 ft", "length2": "300 ft", "pvi_elevation": "100 ft"}, "INVALID_INPUT", "/length1"),
        ({"g1": 2, "g2": -3, "length1": "300 ft", "length2": "300 ftUS", "pvi_elevation": "100 ft"}, "UNIT_MISMATCH", None),
        ({"g1": 2, "g2": -3, "length1": "300 ft", "length2": "300 ft", "pvi_station": "ten plus zero", "pvi_elevation": "100 ft"}, "INVALID_INPUT", "/pvi_station"),
    ]
    for inp, code, field in invalid:
        exp = {"ok": False, "error.code": code}
        if field:
            exp["error.field"] = field
        out.append(vec(len(out) + 1, inp, exp))
    return out


def lvec(i, inp, exp, src=LAND_SRC, ver=LAND_VER):
    e = dict(exp)
    e.setdefault("ok", True)
    tol = {k: {"rel": 1e-12, "abs": 1e-9} for k, v in e.items() if isinstance(v, (int, float)) and not isinstance(v, bool)}
    return {"id": f"v{i:03d}", "input": inp, "expect": e, "source": src, "sourceVersion": ver, "tolerance": tol}


def legacy_units():
    cases = [("12 chains 34 links", None, 12 * 66 + 34 * 0.66), ("40 rods", None, 660.0), ("1 furlong", None, 660.0),
             ("1,000 varas", "texas", 1000 * 100 / 36), ("10 arpents", "louisiana", 1919.94), ("80 chains", None, 5280.0),
             ("5 varas", "california", 5 * 33.372 / 12)]
    return [lvec(i, {"length": t, **({"jurisdiction": j} if j else {})}, {"result.us_survey_feet.value": float(v)}) for i, (t, j, v) in enumerate(cases, 1)]


def deed_plot():
    import math
    out = []
    cases = [[("N 0 E", 500), ("N 90 E", 425), ("S 0 E", 500), ("S 89°56'36\" W", 425)],
             [("N 45 E", 300), ("S 45 E", 300), ("S 45 W", 300.5), ("N 45 W", 300)],
             [("N 10 E", 250), ("S 80 E", 180), ("S 10 W", 250), ("S 80 W", 180.1)],
             [("N 30 E", 120), ("S 60 E", 200), ("S 30 W", 120), ("N 60 W", 199.9)],
             [("N 0 E", 1000), ("S 89 E", 1000), ("S 1 E", 1000), ("N 88°59'00\" W", 1000)]]
    rnd = random.Random(19)
    for _ in range(12):  # random quadrilaterals to hexagons, closing roughly as surveyed parcels do
        k = rnd.randint(4, 6)
        legs = []
        for j in range(k):
            az = (360 / k * j + rnd.uniform(-20, 20)) % 360
            q = int(az // 90)
            ang = [az, 180 - az, az - 180, 360 - az][q]
            d, m, sec = int(ang), int(ang * 60 % 60), int(ang * 3600 % 60)
            legs.append((f"{'NSSN'[q]} {d}°{m:02d}'{sec:02d}\" {'EEWW'[q]}", round(rnd.uniform(80, 900), 2)))
        cases.append(legs)
    for i, legs in enumerate(cases, 1):
        n = e = 0.0
        pts = [(0.0, 0.0)]
        total = 0.0
        for b, d in legs:
            ns, rest = b[0], b[1:-1].strip()
            ew = b[-1]
            parts = rest.replace("°", " ").replace("'", " ").replace('"', " ").split()
            ang = sum(float(x) / 60 ** k for k, x in enumerate(parts))
            az = {("N", "E"): ang, ("S", "E"): 180 - ang, ("S", "W"): 180 + ang, ("N", "W"): 360 - ang}[(ns, ew)]
            n += d * math.cos(math.radians(az))
            e += d * math.sin(math.radians(az))
            pts.append((n, e))
            total += d
        twice = sum(pts[k][1] * pts[(k + 1) % len(pts)][0] - pts[(k + 1) % len(pts)][1] * pts[k][0] for k in range(len(pts)))
        rows = [{"direction": b, "distance": f"{d} ftUS"} for b, d in legs]
        out.append(lvec(i, {"calls": rows}, {"result.misclosure.value": math.hypot(n, e), "result.area.value": abs(twice) / 2,
                                             "result.total_length.value": float(total)}, ver="Ghilani and Wolf, 16th ed. (2021)"))
    # University of Memphis CIVL 1112 (traverse and area by DMD): the five courses in international feet, compass-balanced,
    # close 0.182 ft (1:5,175, shown to two figures) and enclose 36,320 ft2 = 0.834 acre.
    memphis = [("S 6-15 W", 189.53), ("S 29-38 E", 175.18), ("N 81-18 W", 197.78), ("N 12-24 W", 142.39), ("N 42-59 E", 234.58)]
    v = lvec(len(out) + 1, {"calls": [{"direction": b, "distance": f"{d} ft"} for b, d in memphis], "adjustment": "compass"},
             {"result.misclosure.value": 0.182, "result.misclosure.unit": "ft", "result.precision": "1:5,200",
              "result.area.value": 36320.0, "result.area.unit": "ft2", "result.acres.value": 0.834}, MEMPHIS, MEMPHIS_VER)
    v["tolerance"] = {"result.misclosure.value": {"abs": 0.0005}, "result.area.value": {"abs": 0.5}, "result.acres.value": {"abs": 0.0005}}
    out.append(v)
    # Calls in meters report in meters and international acres; mixed US survey and international feet are refused.
    sq = [("N 0 E", 100), ("N 90 E", 100), ("S 0 E", 100), ("S 90 W", 100.1)]
    out.append(lvec(len(out) + 1, {"calls": [{"direction": b, "distance": f"{d} m"} for b, d in sq]},
                    {"result.misclosure.value": 0.1, "result.misclosure.unit": "m", "result.area.unit": "m2", "result.acres.unit": "ac"}))
    mixed = [{"direction": b, "distance": f"{d} {'ftUS' if k == 2 else 'ft'}"} for k, (b, d) in enumerate(sq)]
    out.append(lvec(len(out) + 1, {"calls": mixed}, {"ok": False, "error.code": "UNIT_MISMATCH", "error.field": "/calls/2/distance"}))
    return out


def plss():
    cases = [("NE¼ SW¼ Sec 12, T3N R4W, 6th PM", 40.0), ("N1/2 NE1/4 Section 5 T12S R3E Willamette Meridian", 80.0),
             ("SW¼ Sec 36 T1N R1E Mount Diablo", 160.0), ("NW¼ NE¼ SE¼ Sec 8 T20N R5W Salt Lake", 10.0), ("E½ Sec 1 T4S R68W 6th PM", 320.0)]
    return [lvec(i, {"description": d}, {"result.nominal_area.value": a}) for i, (d, a) in enumerate(cases, 1)]


def rotation():
    cases = [("N 10°00'00\" E", "N 10°02'30\" E", 2.5 / 60), ("S 45 E", "S 44 E", 1.0), ("N 89 W", "S 89 W", -2.0),
             ("N 0 E", "N 0°00'30\" W", -0.5 / 60), ("S 30 W", "S 30°15' W", 0.25)]
    return [lvec(i, {"record_bearing": a, "new_bearing": b}, {"result.rotation.value": float(r)}) for i, (a, b, r) in enumerate(cases, 1)]


def deed_parse():
    cases = [("Beginning; thence N 45°30'15\" E 200.00 feet; thence S 44-29-45E 100 feet", 2, "N 45°30'15\" E"),
             ("Beginning; thence North 10 degrees East 5 chains 20 links; thence due south 343.2 feet", 2, "N 10°00'00\" E"),
             ("Beginning; thence S0-15-00E 150 ft; thence along the creek to a stone", 2, "S 0°15'00\" E"),
             ("Beginning; thence N 1 W 10 feet; thence N 2 W 10 feet; thence N 3 W 10 feet", 3, "N 1°00'00\" W"),
             ("Beginning at a stake; thence S 89°59'59\" W 1,320.00 feet to a pipe", 1, "S 89°59'59\" W")]
    return [lvec(i, {"text": t}, {"result.count": float(n), "result.calls.0.direction": d}, src="Hand-parsed call forms (Brown's Boundary Control, ch. 5)", ver="7th edition (2014)")
            for i, (t, n, d) in enumerate(cases, 1)]


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "core/vectors")
    selected = set(sys.argv[2:])
    files = {
        "survey.cogo.direction-parse": direction_parse(),
        "survey.cogo.azimuth-bearing": azimuth_bearing(),
        "survey.cogo.deflection-angle": deflection_angle(),
        "survey.cogo.radial-sideshots": radial_sideshots(),
        "survey.cogo.inverse": inverse(), "survey.cogo.forward": forward(), "survey.cogo.traverse-closure": traverse(),
        "survey.cogo.bowditch": named_traverse("compass"),
        "survey.cogo.transit": named_traverse("transit"),
        "survey.cogo.crandall": named_traverse("crandall"),
        "survey.cogo.area-by-coordinates": area(), "survey.curves.circular-curve": circular(), "survey.curves.vertical-curve": vertical(),
        "survey.earthwork.average-end-area": aea(), "survey.earthwork.prismoidal": prismoidal(), "survey.earthwork.shrink-swell": swell(),
        "survey.reduction.combined-factor": combined(),
        "survey.reduction.elevation-factor": named_factor("elevation-factor"),
        "survey.reduction.grid-to-ground": named_factor("grid-to-ground"),
        "survey.reduction.ground-to-grid": named_factor("ground-to-grid"),
        "survey.reduction.distance-offset": named_offset("distance-offset"),
        "survey.reduction.angle-offset": named_offset("angle-offset"),
        "survey.reduction.slope": slope(), "survey.reduction.curvature-refraction": curvature(),
        "survey.reduction.stadia": stadia(), "survey.reduction.inaccessible-height": inaccessible(),
        "survey.cogo.offset-shot": offset_shot(), "survey.earthwork.grade": grade(),
        "survey.reduction.level-run": level_run(),
        "survey.reduction.level-adjust": level_adjust(),
        "survey.earthwork.rise-run": rise_run(),
        "survey.curves.degree-of-curve": degree_of_curve(),
        "survey.curves.curve-stationing": curve_stationing(),
        "survey.curves.spiral-curve-spiral": spiral_curve_spiral(),
        "survey.curves.vertical-curve-turning-point": vertical_curve_parts("turning-point"),
        "survey.curves.vertical-curve-elevations": vertical_curve_parts("elevations"),
        "survey.earthwork.haul-loads": haul_loads(),
        "survey.earthwork.four-point-average": four_point_average(),
        "survey.reduction.two-face-mean": two_face_mean(),
        "survey.cogo.intersection": intersection(), "survey.cogo.resection": resection(),
        "survey.cogo.bearing-bearing": named_intersection("bearing-bearing"),
        "survey.cogo.bearing-distance": named_intersection("bearing-distance"),
        "survey.cogo.distance-distance": named_intersection("distance-distance"),
        "survey.cogo.angular-closure": angular_closure(), "survey.cogo.station-offset": station_offset(), "survey.earthwork.slope-stake": slope_stake(),
        "survey.cogo.perpendicular-foot": named_station_offset("perpendicular-foot"),
        "survey.cogo.point-from-station-offset": named_station_offset("point-from-station-offset"),
        "survey.earthwork.section-area": section_area(), "survey.earthwork.borrow-pit": borrow_pit(),
        "survey.curves.curve-layout": curve_layout(), "survey.curves.spiral": spiral(), "survey.curves.unequal-vertical-curve": unequal_vertical(),
        "survey.curves.sight-distance": sight_distance(), "survey.earthwork.profile-grades": profile_grades(),
        "survey.earthwork.stockpile": stockpile(), "survey.earthwork.solid-volume": solid_volume(),
        "survey.land.legacy-units": legacy_units(), "survey.land.deed-plot": deed_plot(), "survey.land.plss-parse": plss(),
        "survey.land.basis-rotation": rotation(), "survey.land.deed-parse": deed_parse(),
    }
    for tool, vs in files.items():
        if selected and tool not in selected:
            continue
        (out / f"{tool}.jsonl").write_text("".join(json.dumps(v, ensure_ascii=False, separators=(",", ":")) + "\n" for v in vs))


if __name__ == "__main__":
    main()
