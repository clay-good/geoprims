<!-- Derivation note (trust/correctness-program layer A). -->
# Three-point resection (`survey.cogo.resection`)

## Method

A total station set up on an unknown point turns the angles between three known control points, A, B, and C. Tienstra's method finds the station as a weighted mean of the three control points. Each weight comes from the triangle's interior angle at that point and the station's angle opposite it. Every station on the circle through A, B, and C sees the same angles, so the answer breaks down near that circle (the danger circle). The tool computes the circle and reports how far the station is from it.

## Equations

- Station angles, clockwise: γ = ∠APB = angle A to B; α = ∠BPC = angle B to C; β = ∠CPA = (720° − γ − α) mod 360°.
- Triangle interior angles A′, B′, C′ at A, B, and C, each from the two azimuths out of that corner, between 0 and 180°.
- K₁ = 1 / (cot A′ − cot α), K₂ = 1 / (cot B′ − cot β), K₃ = 1 / (cot C′ − cot γ).
- P = (K₁·A + K₂·B + K₃·C) / (K₁ + K₂ + K₃), for northing and easting alike.
- Danger circle: the circumcircle of A, B, and C, center O and radius R.
- Danger ratio = |PO − R| / R.

## Symbols and units

A, B, C the control points as northing and easting; P the occupied station. Coordinates share one length unit: meters, international feet, or US survey feet. Angles are entered in degrees or DMS and are turned clockwise at the station. The danger ratio has no unit.

## Domain

Exactly three control points, entered in the order the angles were turned. Each angle must lie strictly between 0° and 360°. Three control points on a line are refused, since they fix no circle. Angles that put the station on the danger circle, where K₁ + K₂ + K₃ is zero or not finite, are refused. A danger ratio under 0.05 adds the RESECTION_UNSTABLE warning. Mixing international and US survey feet is refused with UNIT_MISMATCH.

## Approximations

Exact plane geometry, subject to floating-point evaluation. With two angles and three points there is no redundancy, so the tool has no check on a blunder and gives no error estimate. Coordinates must be on a plane grid.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/cogo-and-traverse, requirement "Intersections and resection"; the angles were computed from a station placed at N 500, E 1,350 ft, and the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: A (N 1,000, E 1,000 ft), B (N 1,500, E 1,400 ft), C (N 1,100, E 1,800 ft); angle A to B 37.85442542467041°; angle B to C 34.00749241973227°
- outputs: N 500.000 ft, E 1,350.000 ft; danger ratio 0.4697, no warning
- tolerance: 1e-8 relative
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its resection function: places four stations first (south of the triangle, inside it, and two far off it), computes the angles each would turn, and requires the tool to give the station back. This checks Tienstra's formula by a round trip, not by the same formula.
- `core/vectors/survey.cogo.resection.jsonl`: 5 vectors. v001 to v004 are those round trips, and v005 is a station 1% outside the danger circle, which must carry RESECTION_UNSTABLE.

## Invariants

No dedicated invariant test exists yet. The vectors cover the round trip from a known station for stations inside and outside the control triangle, and the warning near the danger circle.
