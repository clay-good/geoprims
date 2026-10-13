<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Site localization (`survey.gnss.localization`)

## Method

A site localization ties local site coordinates to a grid through control points known in both. The tool fits a transform by least squares: a similarity (one scale, one rotation, and a shift: four parameters) or an affine transform (six parameters, which also allows a different scale along each axis and a shear). Both sets of coordinates are first reduced to their centroids, which makes the shift drop out and keeps large grid values from costing precision. The fit's residual at each control point, and their root mean square, show how well the control agrees. The fitted scale is compared with the combined factor you expect, or with 1, to catch a feet-and-meters mix-up.

## Equations

With e, n the local coordinates and E, N the grid ones, each less its mean over the control points:

- Similarity: E = a·e − c·n, N = c·e + a·n, with a = Σ(e·E + n·N) ÷ Σ(e² + n²) and c = Σ(e·N − n·E) ÷ Σ(e² + n²). Scale = √(a² + c²); rotation = atan2(c, a).
- Affine: E = a·e + b·n and N = c·e + d·n, each pair solved from its own two normal equations in Σe², Σn², and Σe·n. Scale = √|a·d − b·c|; rotation = atan2(c, a).
- Shifts: tE = mean E − a·mean e − b·mean n; tN = mean N − c·mean e − d·mean n (for a similarity b = −c and d = a).
- Residual at a point: the grid value given less the grid value from the fit. RMS = √(Σ(dN² + dE²) ÷ points).
- Scale check: SCALE_SUSPECT when the scale is more than 100 ppm from the expected combined factor, or, with none given, more than 1% from 1.

## Symbols and units

Local and grid northings and eastings in any length unit, compared in meters. Scale is grid distance over local distance; scale offset in parts per million. Rotation in degrees, counterclockwise positive, of the local axes onto the grid. Shifts, residuals, and RMS in meters by default.

## Domain

A similarity fit needs 2 control points and an affine fit 3 (fewer is INVALID_INPUT); up to 500. Local points that coincide, or that lie on one line for an affine fit, are DEGENERATE_GEOMETRY. The expected combined factor, if given, must be positive.

## Approximations

None in the arithmetic: this is the exact least-squares solution, with every point weighted the same. The transform is flat and horizontal. It does not model heights, a geoid, or the way grid scale changes across a large site, and it is only as good as the control and holds within its extent. With the fewest points a fit needs the residuals are zero and check nothing (NO_REDUNDANCY).

## Worked example

- sourcePublisher: NumPy
- sourceTitle: NumPy 1.26.4, numpy.linalg.lstsq
- sourceEdition: NumPy 1.26.4, run 2026-10-10
- sourceLocator: tools/vectors/gen_localize_ref.py, first case: four control points, two equations each, solved as one 8 × 4 system
- independent: yes
- inputs: CP1 local 5264.8369 N, 5140.0766 E, grid 468397.4233 N, 961000.3515 E; CP2 5160.5606, 5102.8475 and 468292.2126, 960965.8605; CP3 5157.0891, 5069.4504 and 468287.8670, 960932.5650; CP4 5131.0355, 5205.2663 and 468265.3765, 961069.0147 (meters); expected factor 0.99997
- outputs: scale 0.999982251 (−17.7 ppm); rotation 1.498239°; shifts 463,000.0893 m N and 955,999.7750 m E; RMS 0.0015 m; residual at CP1 −0.0007 m N, 0.0015 m E
- tolerance: 1e-9 for the scale and coefficients; 1e-7° for the rotation; 1e-6 m for residuals and RMS; 1e-4 m for the shifts
- verifiedBy: golden vector v011, run by the core on every build
- verifiedOn: 2026-10-10

NumPy solves the whole system at once by singular value decomposition, with no normal equations, where the tool uses closed sums. 13 more sites follow, v012 through v024: 3 to 12 points, similarity and affine, rotations all the way round the circle, and one site at a scale of 0.3048, the feet-and-meters mix-up.

## Differential tests

- `tools/vectors/gen_localize_ref.py`: scale, rotation, the four coefficients, both shifts, the RMS, and every residual for 14 sites, from numpy.linalg.lstsq
- `tools/vectors/gen_localize.py`: scale, rotation, and RMS for six sites by the same NumPy routine, with the no-redundancy and scale-suspect scenarios and an affine fit refused for two points
- `core/vectors/survey.gnss.localization.jsonl`: those vectors, run through the core on every build

## Invariants

- `core/crates/gp-survey/tests/invariants.rs` `localization_invariants`: for four known transforms of five points, exact data returns the scale, rotation, and shifts that built it with no residual, and the affine fit finds the same similarity; with the grid values disturbed by up to 2 cm the residuals sum to zero in each axis, each is the grid value less the fitted one, the RMS is the one reported, and the affine fit is never worse than the similarity
