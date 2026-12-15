<!-- Derivation note (trust/correctness-program layer A). -->
# Profile grade analysis (`survey.earthwork.profile-grades`)

## Method

A profile is a list of distance and elevation pairs, taken as straight between points. The tool finds the grade of each segment as rise over run in percent, the steepest grade either way with its sign, the average grade over the whole profile, and the total climb and descent. With a grade limit, it flags every segment steeper than the limit, up or down, and counts them.

## Equations

- Segment grade gᵢ = (eᵢ₊₁ − eᵢ) / (dᵢ₊₁ − dᵢ) × 100.
- Steepest grade = the gᵢ with the largest |gᵢ|, keeping its sign; on a tie, the first one.
- Average grade = (e_last − e_first) / (d_last − d_first) × 100.
- Climb = Σ of the positive rises; descent = Σ of the drops, as a positive number.
- A segment is over the limit when |gᵢ| > limit.

## Symbols and units

d distance along the profile, e elevation. Distances and elevations share one length unit; climb and descent come back in it. Grades and the limit are in percent.

## Domain

At least 2 and at most 100,000 points. Each distance must be greater than the one before. The limit, when given, is from 0 to 1,000%. Mixing international and US survey feet is refused with UNIT_MISMATCH. The flagged count appears only when a limit is given.

## Approximations

Exact for the points given, subject to floating-point evaluation. Grades between points are taken as uniform. Distances are read as horizontal stations, not slope lengths.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/earthwork-and-grade grade-threshold scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: points (0 ft, 400 ft), (100 ft, 406 ft), (200 ft, 417 ft), (300 ft, 414 ft); limit 8%
- outputs: grades 6%, 11%, and −3%; the 11% segment flagged, 1 in all; steepest 11%; average 4.67%; climb 17 ft; descent 3 ft
- tolerance: 1e-9
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its profile_grades function: the same formulas evaluated in Python for four profiles in feet and meters, one two-point profile, and one refusal.
- `core/vectors/survey.earthwork.profile-grades.jsonl`: 6 vectors. v001 is the scenario, v002 has its steepest grade downhill (−11.67%), v003 has no limit and so no flagged count, v004 has a 25% pitch against a 12% limit, v005 is a single segment, and v006 repeats a distance and is refused.

## Invariants

No dedicated invariant test exists yet. The vectors cover a downhill steepest grade keeping its sign, the flagged count, and an average grade that differs from the mean of the segment grades.
