<!-- Derivation note (trust/correctness-program layer A). -->
# Height of an inaccessible object (`survey.reduction.inaccessible-height`)

## Method

From a station a known horizontal distance from the object, zenith angles to the top and the base give each point's height above the instrument as the distance times the cotangent of the zenith. Their difference is the object's height. When the distance cannot be measured, a second station farther away in line with the object sees the same top at a larger zenith. The two sights of one top fix the distance from the near station, and the one-station method follows. On long sights, curvature and refraction can be added to each point's height above the instrument.

## Equations

- Top above the instrument = D × cot Z_top (+ c when curvature is applied).
- Height = D × (cot Z_top − cot Z_base). Without a base sight, the height is the top above the instrument.
- Two stations in line: D × cot Z_near = (D + b) × cot Z_far, so D = b × cot Z_far ÷ (cot Z_near − cot Z_far).
- Curvature and refraction c = (1 − k) × D² ÷ (2R), added only when D exceeds the threshold. It is the same for the base and the top, so it cancels in the height.
- Defaults: k = 0.13, R = 6,371,000 m.

## Symbols and units

Z_top and Z_base zenith angles from the near station, Z_far the zenith to the top from the far station, D horizontal distance from the near station, b baseline between the stations, k refraction coefficient, R earth radius. Lengths share the unit of the first length given; c is computed in meters and converted.

## Domain

Zenith angles must lie strictly between 0° and 180°. Give the distance or a baseline, not both and not neither. A baseline needs the far station's zenith, and that zenith must be larger than the near one (a smaller cotangent). The distance used must be positive. k is 0 to 1. Mixing international and US survey feet is refused with `UNIT_MISMATCH`.

## Approximations

The top is taken as plumb over the base. The two-station method assumes both stations and the object lie in one vertical plane. Curvature and refraction use a sphere of one radius and a single coefficient. Angle and distance errors pass straight through, and grow on steep or short sights.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: survey.reduction.inaccessible-height primary example
- sourceEdition: 2026
- sourceLocator: the tool's primary example (one-station trigonometric height); the outputs are the core's own result for the example, not numbers taken from a published table
- independent: no
- inputs: zenith to the top 70°00'00", zenith to the base 92°00'00", horizontal distance 120 m
- outputs: height 47.867 m; top above the instrument 43.676 m; distance used 120 m
- tolerance: 1e-9 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the inaccessible function evaluates the same equations in Python. It writes four one-station cases, one two-station case built forward from a tower 42 m above the instrument with the near station 90 m away and a 35 m baseline (the tool must recover both), and the spec's 600 m tower scenario with curvature applied beyond 150 m.
- `core/vectors/survey.reduction.inaccessible-height.jsonl`: those six vectors (v001 to v006).

## Invariants

No dedicated invariant test exists yet. The vectors cover the two-station case recovering the distance and height it was built from, and curvature and refraction lifting the top above the instrument while leaving the height unchanged.
