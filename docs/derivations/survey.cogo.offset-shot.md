<!-- Derivation note (trust/correctness-program layer A). -->
# Total-station offset shot (`survey.cogo.offset-shot`)

## Method

When the prism cannot sit on the point, the surveyor shoots beside it and records how the point relates to the shot. This tool takes either of two methods. A distance offset moves the prism position along the line of sight (out or in) and square to it (right or left). An angle offset, for a tree or pole, puts the center one radius beyond the measured distance, on the direction turned to the center. The tool then inverts from the station to the new point for its distance, azimuth, and bearing. The focused operations `survey.reduction.distance-offset` and `survey.reduction.angle-offset` run the same code path with only their own inputs.

## Equations

For station (N₀, E₀) and horizontal distance d:

- Distance offset, with azimuth α to the prism, offset out o, and offset right r: N = N₀ + (d + o)·cos α − r·sin α, E = E₀ + (d + o)·sin α + r·cos α.
- Angle offset, with azimuth α꜀ turned to the center and radius ρ: N = N₀ + (d + ρ)·cos α꜀, E = E₀ + (d + ρ)·sin α꜀.
- Reported distance = hypot(N − N₀, E − E₀); azimuth = atan2(E − E₀, N − N₀), wrapped to 0° to 360°; bearing is that azimuth as a quadrant bearing.

## Symbols and units

Coordinates, the distance, the offsets, and the radius share one length unit: meters, international feet, or US survey feet. Directions are north azimuths, entered as azimuths or quadrant bearings. Right is positive as seen from the instrument and left negative. Out is positive beyond the prism and in negative. The azimuth comes back in degrees.

## Domain

The distance must be positive. An angle offset needs both the direction to the center and the radius, and the radius cannot be negative. Distance offsets and an angle offset cannot be mixed in one shot. Mixing international and US survey feet is refused with UNIT_MISMATCH. With no offsets and no angle offset, the point is the prism itself. In an angle offset the direction to the prism is read but does not move the result.

## Approximations

Exact plane geometry, subject to floating-point evaluation. The distance must already be horizontal and on the grid. Distance offsets are assumed square to the line of sight or along it. An angle offset assumes a round object and a prism held at the distance of its near face.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/instrument-reductions tree-center scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: station N 5,000.000 ft, E 5,000.000 ft; direction to the prism N 30°00'00" E; distance 150.00 ft; direction to the center N 30°17'00" E; radius 0.75 ft
- outputs: N 5,130.179 ft, E 5,076.020 ft; distance 150.75 ft; bearing N 30°17'00.0" E
- tolerance: 1e-9 ft
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its offset_shot function: a separate Python evaluation of the same rotation into grid axes, for the tree-center scenario and four distance offsets in meters (right, left, out, and right with in), plus one refusal.
- `core/vectors/survey.cogo.offset-shot.jsonl`: 6 vectors. v001 is the tree-center scenario, v002 to v005 are the distance offsets, and v006 is an angle offset without a radius, refused.
- The focused operations have their own vectors from the named_offset function in `tools/vectors/gen_survey.py`, and the integration test below ties them to this tool.

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `named_offset_shots_match_the_general_tool`: `survey.reduction.distance-offset` and `survey.reduction.angle-offset` give the same result, display, and warnings as this tool for three shots, one in US survey feet; looking north, a right offset moves the point east; an angle offset puts the center a radius beyond the measured distance on the turned direction.
