<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Leveling network adjustment (`survey.reduction.level-network`)

## Method

Weighted least squares on observation equations, one equation per leveling run.

- Each unknown benchmark is an unknown. Fixed benchmarks move to the right-hand side.
- The normal equations are solved by Cholesky factorization.
- Standard errors come from the inverse of the normal matrix, scaled by the reference variance. With a standard deviation on every run and no redundancy, the scale is the a-priori variance of 1.
- With a standard deviation on every run, a two-tailed chi-square test at 95% checks the weighted residual sum.

## Equations

- H_to − H_from = Δh + v, with weight w = 1/σ², else 1/length (km), else 1/setups, else 1.
- N = AᵀPA, t = AᵀPl, and N x = t, solved by Cholesky.
- v = A x − l, and σ0² = vᵀPv / r, where r = runs − unknown benchmarks.
- Standard error of a benchmark: √(σ0² Q_xx), where Q_xx = N⁻¹.
- Standardized residual: v / (σ0 √Q_vv), where Q_vv = 1/w − a Q_xx aᵀ.
- Test: χ²(0.025, r) ≤ vᵀPv ≤ χ²(0.975, r).

## Symbols and units

- H: elevation, entered in any length unit and reported in m.
- Δh: observed rise, to minus from.
- σ: standard deviation of a run.
- Length: in km; setups is a count.
- Results: elevations to 0.1 mm in display, with standard errors and residuals in mm. The reference variance has no unit when standard deviations are given.

## Domain

- At least one fixed benchmark, and at most 500 unknown benchmarks and 2,000 runs.
- Every unknown benchmark must connect to a fixed one through the runs, or the result is `NO_SOLUTION`.
- A net where every benchmark is fixed is refused with `INVALID_INPUT`.

## Approximations

The height differences are adjusted as given: no rod, curvature and refraction, or orthometric corrections. Weights by length or setups are relative only, so the test needs a standard deviation on every run.

## Worked example

- sourcePublisher: Wiley
- sourceTitle: Adjustment Computations: Spatial Data Analysis (Ghilani and Wolf)
- sourceEdition: 4th edition, 2006
- sourceLocator: Example 12.1, pages 213 to 216, read in the book
- independent: yes
- inputs: A fixed at 437.596 m; A to B 10.509 ± 0.006, B to C 5.360 ± 0.004, C to D −8.523 ± 0.005, D to A −7.348 ± 0.003, B to D −3.167 ± 0.004, A to C 15.881 ± 0.012 m
- outputs: B 448.1087, C 453.4685, D 444.9436 m; residuals 3.7, −0.2, −1.9, 0.4, 1.9, −8.5 mm, every printed digit. The book's S0 of 0.6575 is computed from residuals rounded to 0.1 mm; from the exact residuals, as here and in a separate NumPy solve, it is 0.6512
- tolerance: the printed 0.1 mm
- verifiedBy: golden vector v021
- verifiedOn: 2026-12-14

A second check holds the tool to another one in this repository: one run between two fixed benchmarks, weighted by length, gives the same elevations as `survey.reduction.level-adjust`'s proportional adjustment (`level_network_invariants`).

## Differential tests

- `tools/vectors/gen_level_network.py`: NumPy's `lstsq` on the weighted design matrix, separate from the core's Cholesky. It covers 18 random networks with loops, weighted by length, setups, or standard deviation, with one or two fixed benchmarks. Elevations agree to the displayed 0.1 mm, and the reference variance within 1e-6 relative.
- `core/vectors/survey.reduction.level-network.jsonl`: those vectors plus the disconnected-network and all-fixed refusals, run through the core on every build.
- `tools/diff/adjustment.test.mjs` runs the tool against an independent weighted least squares in numpy: 60 seeded networks of 3 to 9 marks, over all three weighting modes, agree on every adjusted elevation to the tenth of a millimetre the tool prints and on the reference variance to 2.2e-16 relative, which is double precision. The textbook this tool was specified from is not open, so this is what stands in for it: a second implementation of the same mathematics, written from the equations rather than from this code.

## Invariants

- `core/crates/gp-survey/tests/levelnet.rs` `level_network_invariants`:
  - a single run weighted by length equals the proportional level-adjust result;
  - an open run has 0 degrees of freedom;
  - the chi-square test passes on clean data and fails with `ADJUSTMENT_TEST_FAILED` on a 10 cm blunder.
