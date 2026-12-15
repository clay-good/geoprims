<!-- Derivation note (trust/correctness-program layer A). -->
# Basis-of-bearing rotation (`survey.land.basis-rotation`)

## Method

Old deed and plat bearings often sit on a different north than a new survey, such as record north versus State Plane grid north. One line whose bearing is known on both bases fixes the rotation between them. The tool turns both bearings of that line into north azimuths, takes their difference, and adds it to the azimuth of every record bearing in the list.

## Equations

- Rotation ρ = wrap(α_new − α_record) into [0°, 360°), then less 360° if above 180°, so −180° < ρ ≤ 180°.
- Each rotated azimuth = α + ρ, written back as a quadrant bearing to 0.1".
- Quadrant bearing to azimuth: N θ E = θ; S θ E = 180° − θ; S θ W = 180° + θ; N θ W = 360° − θ.

## Symbols and units

α a north azimuth in degrees, θ a quadrant angle (0° to 90°), ρ the rotation in degrees, clockwise positive. Directions may be quadrant bearings or azimuths, in DMS, decimal degrees, or gons.

## Domain

Both bearings of the common line are required and must parse; a quadrant angle above 90° or an azimuth above 360° is refused. Every bearing in the list must parse, and a bad one is refused at its row. Up to 500 bearings.

## Approximations

The arithmetic is exact. One common line sets the rotation for every bearing, so an error in either of its bearings moves them all. Distances and scale are not changed. Whether all record bearings share one basis, and which bearing controls, is for the surveyor and the record.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-practitioner-essentials specification
- sourceEdition: 2026
- sourceLocator: survey/land-descriptions, requirement "Basis-of-bearing rotation"; the outputs are the core's own result for the tool's primary example, and they agree with the scenario's rotation of +0°02'30"
- independent: no
- inputs: record bearing N 10°00'00" E, new bearing N 10°02'30" E; bearings to rotate S 80°00'00" E and N 45°30'00" W
- outputs: rotation +0.041667° (+0°02'30.0"); S 79°57'30.0" E; N 45°27'30.0" W
- tolerance: 1e-9°
- verifiedBy: golden vector v001 (the rotation) and the `rotate_deed_to_grid` integration test (the rotated bearings)
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the rotation function writes five common lines with the rotation worked by hand in exact fractions of a degree: +2'30", +1° across the south-east quadrant, −2° across the east-west line from N 89 W to S 89 W, −30" across north, and +15' in the south-west quadrant.
- `core/vectors/survey.land.basis-rotation.jsonl`: those five vectors (v001 to v005).

## Invariants

- `core/crates/gp-survey/tests/land.rs` `rotate_deed_to_grid`: the primary example rotates by 2.5 ÷ 60 degrees within 10⁻¹², prints +0°02'30.0", and turns S 80°00'00" E and N 45°30'00" W into S 79°57'30.0" E and N 45°27'30.0" W.
