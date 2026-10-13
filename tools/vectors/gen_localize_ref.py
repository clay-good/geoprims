#!/usr/bin/env python3
"""More golden vectors for survey.gnss.localization from NumPy least squares
on the full design matrix (numpy.linalg.lstsq), where the tool solves the
normal equations in closed form on centroid-reduced coordinates. These hold
every output: scale, rotation, the four coefficients, both shifts, the RMS, and
each point's residuals.

Sites of 3 to 12 control points over 150 m to 8 km, similarity and affine,
scales from 0.9996 to 1.0004 and one feet-to-meters mix-up, rotations all the
way round the circle, with a few millimeters to a few centimeters of noise.

It also supersedes the three first vectors that pinned a warning second in the
list, behind EXPERIMENTAL_TOOL, which a stable tool does not carry.

Keeps every other line byte for byte and replaces only its own rows.

Usage: python3 tools/vectors/gen_localize_ref.py   (with numpy installed)
"""
import json
import math
import random
from pathlib import Path

import numpy as np

SRC = f"NumPy {np.__version__} numpy.linalg.lstsq on the full design matrix (tools/vectors/gen_localize_ref.py)"
OUT = Path(__file__).resolve().parents[2] / "core/vectors/survey.gnss.localization.jsonl"
REASON = "Promotion to stable removed EXPERIMENTAL_TOOL from the tool's warnings, which moved this warning from index 1 to index 0; this vector pinned the old index. The answer is unchanged."
TAG = "gen_localize_ref.py"

lines = [json.loads(line) for line in OUT.read_text().splitlines()]
raw = OUT.read_text().splitlines()
keep = [(r, t) for r, t in zip(lines, raw) if TAG not in r["source"] and TAG not in r.get("note", "")]
out_lines, moved = [], []
for r, t in keep:
    pinned = "meta.warnings.1.code" in r["expect"]
    if pinned:
        moved.append(r)
    out_lines.append([r, t, pinned])
n = len(out_lines)
new_rows = []
for r in moved:
    new = json.loads(json.dumps(r))
    new.pop("supersededBy", None), new.pop("reason", None)
    new["id"] = f"v{n + len(new_rows) + 1:03d}"
    new["expect"]["meta.warnings.*.code"] = new["expect"].pop("meta.warnings.1.code")
    new["note"] = f"Re-pins {r['id']} by warning code alone ({TAG})"
    r["supersededBy"], r["reason"] = new["id"], REASON
    new_rows.append(new)
for item in out_lines:
    if item[2]:
        item[1] = json.dumps(item[0], ensure_ascii=False, separators=(",", ":"))


def solve(pairs, affine):
    """pairs: (local e, local n, grid e, grid n) in meters. Returns a, b, c, d, tE, tN."""
    mean = np.mean(np.array(pairs), axis=0)
    rows, y = [], []
    for le, ln, ge, gn in pairs:
        le, ln = le - mean[0], ln - mean[1]
        rows += [[le, ln, 0, 0, 1, 0], [0, 0, le, ln, 0, 1]] if affine else [[le, -ln, 1, 0], [ln, le, 0, 1]]
        y += [ge - mean[2], gn - mean[3]]
    x, *_ = np.linalg.lstsq(np.array(rows, float), np.array(y, float), rcond=None)
    a, b, c, d = (x[0], x[1], x[2], x[3]) if affine else (x[0], -x[1], x[1], x[0])
    te = mean[2] - a * mean[0] - b * mean[1] + (x[4] if affine else x[2])
    tn = mean[3] - c * mean[0] - d * mean[1] + (x[5] if affine else x[3])
    return float(a), float(b), float(c), float(d), float(te), float(tn)


rng = random.Random(20261010)
# points, site extent m, scale, rotation deg, grid origin (E, N), noise m, affine, expected factor or None, shear for affine truth
CASES = [(4, 400, 0.99997, 1.5, (956000, 463000), 0.002, False, 0.99997, 0), (6, 1200, 1.00004, -12.25, (310000, 5210000), 0.004, False, None, 0),
         (3, 150, 0.99992, 88.0, (500000, 4000000), 0.003, False, 0.9999, 0), (8, 3000, 0.9996, -179.0, (250000, 1200000), 0.008, False, 0.9996, 0),
         (5, 800, 1.0004, 180.0, (700000, 6800000), 0.005, False, None, 0), (12, 8000, 0.99985, 33.3, (420000, 3650000), 0.02, False, 0.99985, 0),
         (4, 500, 0.3048, 2.0, (1000, 2000), 0.002, False, 0.99997, 0), (10, 2500, 1.0, 0.0, (0, 0), 0.01, False, None, 0),
         (4, 400, 1.00012, 12.0, (300000, 200000), 0.006, True, 1.0001, 2e-5), (6, 1500, 0.99995, -45.0, (610000, 4480000), 0.004, True, None, -8e-5),
         (7, 2000, 1.0002, 150.0, (180000, 720000), 0.01, True, 1.0002, 1e-4), (5, 600, 0.9998, -91.5, (850000, 150000), 0.003, True, None, 0),
         (9, 5000, 1.0, 5.0, (2000000, 500000), 0.015, True, 1.0, 3e-5), (4, 300, 0.99999, 270.5, (30000, 40000), 0.002, False, None, 0)]
for npts, extent, scale, rot, origin, noise, affine, expected, shear in CASES:
    th = math.radians(rot)
    pairs = []
    for _ in range(npts):
        le, ln = 5000 + rng.uniform(0, extent), 5000 + rng.uniform(0, extent)
        ge = scale * (math.cos(th) * le - math.sin(th) * ln) + shear * ln + origin[0] + rng.gauss(0, noise)
        gn = scale * (math.sin(th) * le + math.cos(th) * ln) + shear * le + origin[1] + rng.gauss(0, noise)
        pairs.append(tuple(round(v, 4) for v in (le, ln, ge, gn)))
    a, b, c, d, te, tn = solve(pairs, affine)
    fit_scale = math.sqrt(abs(a * d - b * c)) if affine else math.hypot(a, c)
    res = [(gn - (c * le + d * ln + tn), ge - (a * le + b * ln + te)) for le, ln, ge, gn in pairs]
    inp = {"pairs": [{"name": f"CP{i + 1}", "local_n": f"{ln:.4f} m", "local_e": f"{le:.4f} m", "grid_n": f"{gn:.4f} m", "grid_e": f"{ge:.4f} m"} for i, (le, ln, ge, gn) in enumerate(pairs)]}
    if affine:
        inp["model"] = "affine"
    if expected is not None:
        inp["expected_scale"] = expected
    exp = {"ok": True, "result.scale": fit_scale, "result.scale_ppm": (fit_scale - 1) * 1e6, "result.rotation.value": math.degrees(math.atan2(c, a)),
           "result.rms.value": math.sqrt(sum(dn * dn + de * de for dn, de in res) / npts), "result.shift_n.value": tn, "result.shift_e.value": te,
           "result.a": a, "result.b": b, "result.c": c, "result.d": d, "result.model_used": "affine" if affine else "similarity"}
    tol = {"result.scale": {"abs": 1e-9}, "result.scale_ppm": {"abs": 1e-3}, "result.rotation.value": {"abs": 1e-7}, "result.rms.value": {"abs": 1e-6},
           "result.shift_n.value": {"abs": 1e-4}, "result.shift_e.value": {"abs": 1e-4}, **{f"result.{k}": {"abs": 1e-9} for k in "abcd"}}
    for i, (dn, de) in enumerate(res):
        exp[f"result.residuals.{i}.dn.value"], exp[f"result.residuals.{i}.de.value"] = dn, de
        tol[f"result.residuals.{i}.dn.value"] = tol[f"result.residuals.{i}.de.value"] = {"abs": 1e-6}
    off = (fit_scale / expected - 1) * 1e6 if expected else (fit_scale - 1) * 1e6
    suspect = abs(off) > 100 if expected else abs(fit_scale - 1) > 0.01
    assert expected is None or abs(abs(off) - 100) > 5, off
    if suspect:
        exp["meta.warnings.*.code"] = "SCALE_SUSPECT"
    new_rows.append({"id": f"v{n + len(new_rows) + 1:03d}", "input": inp, "expect": exp, "source": SRC, "sourceVersion": f"NumPy {np.__version__}", "tolerance": tol})
OUT.write_text("".join(t + "\n" for _, t, _ in out_lines) + "".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in new_rows))
print(f"{OUT.name}: {n + len(new_rows)} vectors")
