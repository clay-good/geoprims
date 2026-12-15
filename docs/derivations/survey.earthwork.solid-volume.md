<!-- Derivation note (trust/correctness-program layer A). -->
# Cone, frustum, and prism volumes (`survey.earthwork.solid-volume`)

## Method

A pile or pit close to a simple shape can be measured with a tape and a level and its volume worked from the solid's formula. The tool covers a cone (a conveyor pile), a frustum (a flat-topped pile or tank), and a prism (a trench or berm of even section). For a cone, the height can instead come from the base radius and an angle of repose that the user enters with its source. No table of repose angles is given.

## Equations

- Cone: V = π × r² × h ÷ 3.
- Frustum: V = π × h × (R² + R × r + r²) ÷ 3.
- Prism: V = A × h.
- Cone from an angle of repose θ: h = r × tan θ.

## Symbols and units

r cone base radius or frustum top radius, R frustum base radius, h height, A prism cross-section area, θ angle of repose. Lengths share the unit of the first length given. The volume is reported in cubic feet when that unit is the international foot, in cubic US survey feet when it is the US survey foot, and in cubic meters otherwise, and also in cubic yards. A prism's area converts exactly into the square of that length unit.

## Domain

The shape is cone, frustum, or prism. Every dimension the shape needs must be given and positive. A cone takes a height or an angle of repose, not both and not neither. The angle must lie strictly between 0° and 90°, and it must come with a source, or the input is refused at `/repose_source`. Mixing international and US survey feet is refused with `UNIT_MISMATCH`.

## Approximations

The formulas are exact for the ideal shape. Real piles sag, have uneven tops, or lean against walls, so the answer is an estimate. The angle of repose depends on the material and how it was dumped, and the entered value sets the height.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: survey.earthwork.solid-volume primary example
- sourceEdition: 2026
- sourceLocator: the tool's primary example (πr²h/3 for a cone); the outputs are the core's own result for the example, not numbers taken from a published table
- independent: no
- inputs: cone, radius 20 ft, height 12 ft
- outputs: volume 5,026.55 ft³; 186.17 yd³; height used 12 ft
- tolerance: 1e-9 ft³
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the solid_volume function evaluates the same formulas in Python with math.pi and math.tan. It writes a cone, a frustum in meters, a prism, a cone from a 34° angle of repose with its source, a cone angle with no source (refused), and a frustum with no top radius (refused).
- `core/vectors/survey.earthwork.solid-volume.jsonl`: those six vectors (v001 to v006).

## Invariants

No dedicated invariant test exists yet. The vectors cover each shape once, the angle-of-repose height, and both refusals.
