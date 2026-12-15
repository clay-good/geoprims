#!/usr/bin/env python3
"""Golden vectors for the cubic US survey foot (ftUS3), added 2026-12-14.

The survey volume tools report a volume worked in US survey feet in cubic US
survey feet, so the volume converter offers that unit too. This sweeps every
ordered pair with ftUS3 on one side, computed from the definition
ftUS = 1200/3937 m in exact rational arithmetic and rounded to binary64 once,
the way `gen_units.py` computes its own.

It runs last in the units chain (after gen_units_special.py). Published
vectors are frozen, so this APPENDS, and it skips any pair already covered.

    python3 tools/vectors/gen_units_survey_volume.py
"""
import json
import sys
from fractions import Fraction as F
from pathlib import Path

from gen_units import LINEAR, REL_EXACT, SRC, SWEEP_VALUES, VER

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / "core/vectors")

NEW = {"ftUS3": F(1200, 3937) ** 3}


def main():
    path = ROOT / "units.volume.convert.jsonl"
    existing = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    covered = {(v["input"]["value"].split(" ", 1)[1], v["input"]["to"]) for v in existing}
    table = {**LINEAR["volume"], **NEW}
    units = sorted(table)
    pairs = [(a, b) for a in units for b in units if a != b and (a in NEW or b in NEW) and (a, b) not in covered]
    start = max(int(v["id"][1:]) for v in existing)
    rows = []
    for k, (a, b) in enumerate(pairs):
        x = SWEEP_VALUES[k % len(SWEEP_VALUES)]
        rows.append({
            "id": f"v{start + k + 1:03d}",
            "input": {"value": f"{x} {a}", "to": b},
            "expect": {"ok": True, "result.converted.value": float(F(x) * F(table[a]) / F(table[b])), "result.converted.unit": b},
            "source": SRC,
            "sourceVersion": VER,
            "tolerance": {"result.converted.value": {"rel": REL_EXACT}},
        })
    with path.open("a") as f:
        for r in rows:
            f.write(json.dumps(r) + "\n")
    print(f"appended {len(rows)} vectors to {path.name} (now {len(existing) + len(rows)})")


if __name__ == "__main__":
    main()
