<!-- Derivation note (trust/correctness-program layer A). -->
# Prismoidal volume (`survey.earthwork.prismoidal`)

## Method

Between two cross-sections, the prismoidal formula weights a section measured halfway between them four times as much as each end. The tool also gives the average end area volume less the prismoidal volume. If the middle area equals the mean of the end areas, the two methods agree, and the tool warns that the middle looks averaged rather than measured.

## Equations

- V = (L / 6)·(A1 + 4·Am + A2).
- Average end area volume = L·(A1 + A2) / 2.
- Difference = L·(A1 + A2) / 2 − V.
- PRISMOIDAL_MIDDLE_AREA_AVERAGED when |Am − (A1 + A2)/2| ≤ 1e-9 × (A1 + A2)/2.

## Symbols and units

A1 and A2 end areas, Am the measured middle area, L the distance between the end sections. Areas and the length may be in any area and length units; the tool converts them to square meters and meters first, so mixed units are allowed. The volume and the difference come back in cubic yards, and the volume also in cubic feet.

## Domain

No area can be negative and the length must be positive; each is refused with `INVALID_INPUT` naming the field (vector v007 holds the middle area's refusal).

## Approximations

The tool's stated accuracy is exact for prismoids, subject to floating-point evaluation. The ground is assumed to change smoothly between the sections. Each area is taken as all cut or all fill.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/earthwork-and-grade prismoidal scenario, which states 14,866.7 ft³; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: A1 120 ft², A2 180 ft², Am 148 ft², L 100 ft
- outputs: V = 100/6 × (120 + 592 + 180) = 14,866.7 ft³ = 550.62 yd³; average end area 15,000 ft³; difference 4.94 yd³; no warning
- tolerance: 1e-11 relative
- verifiedBy: golden vector v001 and the `earthwork_scenarios` integration test
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its prismoidal function: the same formula evaluated in Python for five cases, and one case with an averaged middle area.
- `core/vectors/survey.earthwork.prismoidal.jsonl`: 7 vectors. v001 is the scenario, v002 to v005 are four more cases (one with a zero end area), and v006 has Am equal to the mean of the ends and must carry PRISMOIDAL_MIDDLE_AREA_AVERAGED. v007 is a negative middle area, refused.

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `earthwork_scenarios`: the scenario's volume displays as 14,866.7 ft³.

No other invariant test exists yet. The vectors cover the formula, a zero end area, and the averaged-middle warning.
