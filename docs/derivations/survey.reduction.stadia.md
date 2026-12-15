<!-- Derivation note (trust/correctness-program layer A). -->
# Stadia reduction (`survey.reduction.stadia`)

## Method

A stadia sight reads the rod at the upper and lower crosshairs. The rod interval between them, times the instrument's multiplying constant, gives the distance along the sight. On an inclined sight that distance is split into a horizontal and a vertical part using the zenith angle. Adding the instrument height and subtracting the middle-hair reading turns the vertical part into an elevation difference between the instrument station and the ground at the rod.

## Equations

- Horizontal distance H = K × s × sin² Z + C × sin Z.
- Vertical difference V = K × s × sin Z × cos Z + C × cos Z.
- Elevation difference = HI + V − r.
- A vertical angle α is taken as Z = 90° − α.
- Defaults: K = 100, C = 0.

## Symbols and units

s rod interval (upper hair minus lower hair), Z zenith angle, α vertical angle (up positive), K stadia multiplying constant (unitless), C additive constant, HI instrument height, r middle-hair rod reading. All lengths are worked in the rod interval's unit: meters, international feet, or US survey feet.

## Domain

The rod interval must be positive. Give a zenith angle (0° to 180°) or a vertical angle (−90° to 90°), not both and not neither. K is 1 to 1,000. Mixing international and US survey feet is refused with `UNIT_MISMATCH`. The elevation difference is returned only when the instrument height or the rod reading is given; a missing one of the two counts as zero.

## Approximations

The equations are exact for a plumb rod and an instrument whose constants are K and C. The method itself is rough: distances are good to about 1 part in 300 to 1 in 1,000, set mostly by how well the interval is read. No curvature or refraction correction is applied.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: survey.reduction.stadia primary example
- sourceEdition: 2026
- sourceLocator: the tool's primary example (stadia formulas with K = 100, C = 0); the outputs are the core's own result for the example, not numbers taken from a published table
- independent: no
- inputs: interval 1.234 m, zenith 88°30'00", HI 1.50 m, middle-hair reading 1.60 m
- outputs: horizontal distance 123.3154 m; vertical difference 3.2291 m; elevation difference 3.1291 m
- tolerance: 1e-9 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the stadia function evaluates the same equations in Python with math.sin and math.cos. It writes five zenith-angle sights in meters and feet, one with no instrument height or rod reading, and one sight given by a vertical angle of 3° with K = 100 and C = 0.3 m.
- `core/vectors/survey.reduction.stadia.jsonl`: those six vectors (v001 to v006).

## Invariants

No dedicated invariant test exists yet. The vectors cover a level sight (Z = 90°, V = 0, H = K × s), sights above and below the horizon (V changes sign), a vertical angle in place of a zenith, and a nonzero additive constant.
