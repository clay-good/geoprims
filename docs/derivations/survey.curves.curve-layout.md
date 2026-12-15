<!-- Derivation note (trust/correctness-program layer A). -->
# Circular curve layout table (`survey.curves.curve-layout`)

## Method

A simple circular curve is staked from the PC by deflection angles and chords. The tool finds the tangent and arc length from the radius and deflection, stations the PC and PT from the PI, and lists the PC, every full interval station on the curve, and the PT. For each row it gives the deflection from the PC (half the central angle to that point), the long chord from the PC, and the chord from the previous row. When the PI coordinates and the back tangent direction are given, each row also gets coordinates: the PC is set back along the back tangent from the PI, and each point lies at its long chord from the PC, on the back tangent turned by the deflection.

## Equations

- T = R·tan(Δ/2), L = R·Δ (Δ in radians).
- PC = PI − T, PT = PC + L.
- Rows: the PC, each multiple of the interval strictly between the PC and the PT, and the PT.
- Deflection from the PC at station s: δ = (s − PC) / (2R).
- Chord from the PC: 2R·sin δ. Chord from the previous row at s′: 2R·sin((s − s′) / (2R)).
- PC coordinates: N_PC = N_PI − T·cos α, E_PC = E_PI − T·sin α, with α the back tangent azimuth.
- Point: N = N_PC + 2R·sin δ·cos(α ± δ), E = E_PC + 2R·sin δ·sin(α ± δ), plus for a right turn and minus for a left turn.

## Symbols and units

R radius, Δ deflection at the PI, T tangent, L arc length, α back tangent azimuth (direction of travel into the PI). Lengths and coordinates share one unit: meters, international feet, or US survey feet. Stations are entered and shown as 12+34.56 for feet and 1+234.567 for meters. Deflections are shown in DMS.

## Domain

The radius and the interval must be positive. The deflection must lie strictly between 0° and 180°. More than 10,000 rows is refused. Coordinates need all three of the PI northing, the PI easting, and the back tangent direction; giving only some of them is refused. A PI station that cannot be read, or that lies more than 10⁹ units from zero, is refused. Mixing international and US survey feet is refused with UNIT_MISMATCH. The turn defaults to right.

## Approximations

Exact for one circular arc with arc-definition stationing, subject to floating-point evaluation. Spirals, compound and reverse curves, and the vertical alignment are not modeled. Coordinates are plane grid values.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/alignment-curves layout-table scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: R 500 ft, Δ 30°00'00", PI 12+34.56, interval 50 ft
- outputs: T 133.975 ft, L 261.799 ft, PC 11+00.59, PT 13+62.38; rows at 11+00.59 (0°00'00.0"), 11+50.00 (2°49'52.5", chord from the PC 49.394 ft), 12+00.00 (5°41'45.7"), 12+50.00 (8°33'39.0"), 13+00.00 (11°25'32.2"), 13+50.00 (14°17'25.5"), and 13+62.38 (15°00'00.0", chord from the PC 258.819 ft, last chord 12.384 ft)
- tolerance: 1e-9 ft
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its curve_layout function: lists the stations the same way and computes T and L by the same formulas, but puts each stake by rotating about the curve's center instead of by deflections and chords.
- `core/vectors/survey.curves.curve-layout.jsonl`: 6 vectors. v001 is the layout-table scenario, v002 and v003 give coordinates for a right and a left turn by the center rotation, v004 is metric stationing, v005 checks T and L for a 12°30' curve, and v006 gives only a PI northing and is refused.

## Invariants

No dedicated invariant test exists yet. The vectors cover the last deflection equal to Δ/2, right and left turns as mirror images about the back tangent, and metric stationing.
