<!-- Derivation note (trust/correctness-program layer A). -->
# Least-squares network adjustment, 2D (`survey.cogo.least-squares-2d`)

## Method

When a horizontal network has more measurements than it needs, no single set of coordinates fits every measurement exactly. Least squares finds the coordinates that make the weighted sum of squared residuals as small as possible, with each measurement weighted by one over its variance. Distances, angles, and direction sets are nonlinear in the coordinates, so the tool linearizes them about the current coordinates, solves the normal equations, moves the points, and repeats until the corrections fall below a micrometer (Gauss-Newton iteration). Each direction set adds one orientation unknown for its station. After the last iteration it reports the reference variance, a two-tailed chi-square test of it, standard errors, 95% error ellipses, and standardized residuals. This follows Ghilani's *Adjustment Computations*, the chapters on trilateration, triangulation, traverses and networks, and error ellipses.

## Equations

- Distance IJ: √((Eⱼ − Eᵢ)² + (Nⱼ − Nᵢ)²) = observed + v.
- Angle at I from backsight B to foresight F: Az(IF) − Az(IB) = observed + v, with Az = atan2(ΔE, ΔN).
- Direction from I to J: Az(IJ) − ωᵢ = observed + v, with ωᵢ the orientation unknown of the set at I.
- Each iteration solves (AᵀWA) dx = AᵀW k, with A the partial derivatives, k observed minus computed, and W = diag(1/σ²).
- Reference variance S0² = vᵀWv / r, with r = observations − unknowns.
- Chi-square test passes when χ²(0.025, r) ≤ vᵀWv ≤ χ²(0.975, r).
- Standard errors Sₙ = S0 √Qₙₙ, Sₑ = S0 √Qₑₑ, with Q = (AᵀWA)⁻¹.
- Ellipse orientation t from tan 2t = 2Qₑₙ / (Qₙₙ − Qₑₑ), clockwise from north; semi-axes S0 √(Qᵤᵤ), S0 √(Qᵥᵥ) along and across t, times √(2 F(0.05; 2, r)) for 95%.
- Standardized residual v / (S0 √Qᵥᵥ), with Qᵥᵥ = W⁻¹ − A Q Aᵀ.

## Symbols and units

E, N easting and northing; σ the standard deviation entered with each measurement, in the length unit for distances and in arcseconds for angles and directions. Coordinates and lengths come back in the unit of the control coordinates: meters, international feet, or US survey feet. Angles and directions are read as DMS, decimal degrees, or gons.

## Domain

At least one control point, at least one point to adjust, and enough measurements to fix every unknown. Up to 200 points to adjust and 2,000 measurements. The approximate coordinates must be close enough to the truth for the iteration to converge; a network that does not fix a point, or does not converge, is refused with the reason. With no redundancy (r = 0) the coordinates are still solved, but there is no test, the residuals are zero, and the ellipses use the stated standard deviations, with a `NO_REDUNDANCY` warning.

## Approximations

This is a plane adjustment: distances must already be horizontal and reduced to the grid, and there are no heights, GNSS vectors, or geodetic coordinates. Standard errors are scaled by the a posteriori S0, as Ghilani's ADJUST prints them. Where the chi-square test passes, Ghilani recommends the a priori value of 1 instead, which divides the standard errors and ellipses by S0. The test is at 95% (two-tailed); the book's examples sometimes test at 99%, which can pass a reference variance this tool fails. The 95% ellipse uses the F distribution with r degrees of freedom, so it is large when r is small: with r = 1 it is 19.97 times the standard ellipse.

## Worked example

- sourcePublisher: Wiley
- sourceTitle: Adjustment Computations: Spatial Data Analysis (Ghilani and Wolf)
- sourceEdition: 4th edition, 2006
- sourceLocator: Section 14.5 (trilaterated quadrilateral) with sections 19.3.1 and 19.3.2 (its error ellipses); also Examples 14.2, 15.1, 16.1, and 16.2
- independent: yes
- inputs: control Badger (E 2,410,000.000, N 390,000.000) and Bucky (E 2,411,820.000, N 386,881.222) ft; Wisconsin and Campus from the book's approximations; distances Badger–Wisconsin 5,870.302, Badger–Campus 7,297.588, Wisconsin–Campus 3,616.434, Wisconsin–Bucky 5,742.878, Campus–Bucky 5,123.760 ft, unweighted
- outputs: Wisconsin E 2,415,776.904, N 391,043.294 (Sx 0.1488, Sy 0.2206); Campus E 2,416,892.696, N 387,603.255 (Sx 0.1038, Sy 0.2705); S0 0.135905; ellipse orientation 150°53' (Wisconsin) and 7°37' (Campus). The core gives every printed digit, and 150°52.7' and 7°37.3'
- tolerance: 0.001 ft in coordinates, 0.0001 ft in standard errors, 0.01° in orientation
- verifiedBy: golden vectors v007 to v011 and the `least_squares_invariants` test
- verifiedOn: 2026-12-14

The other four examples also match to the digits the book prints: Example 14.2 (U at 6,861.317, 3,727.819 ft; S0² 0.00954), Example 15.1 (U at 6,860.73, 3,727.48 ft; Sx 0.38, Sy 0.18 ft), Example 16.1 (U at N 1,099.99, E 1,173.09 ft; S0 1.82), and Example 16.2 (three points to 0.01 ft, reference variance 2.20 on 13 degrees of freedom, χ² 28.6, and the 18.5" residual on angle Q–T–R). Two differences are the book's, not the tool's. Example 15.1 prints residuals and S0 = 8.8" from its first linearized iteration; the converged solution, checked again with a separate NumPy Gauss-Newton solve, gives 8.7". Example 16.2's azimuth QR is entered here as an angle from a fixed point due north of Q, which is the same observation equation. Its χ² of 28.6 passes the book's 99% test but not this tool's 95% test (upper bound 24.736), and vector v011 pins that.

## Differential tests

- `tools/vectors/gen_lsq.py`: six networks solved by a separate weighted least-squares solver with central-difference Jacobians in NumPy, with chi-square quantiles from SciPy.
- `core/vectors/survey.cogo.least-squares-2d.jsonl`: those six (v001 to v006, with v004 the chi-square failure) and the five Ghilani examples (v007 to v011).

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `least_squares_invariants`: moving the whole survey moves the answer by the same amount and leaves the standard errors and ellipses alone; multiplying every standard deviation by k keeps the coordinates and standard errors and divides the reference variance by k²; the semi-major axis is never shorter than the semi-minor.
- `core/crates/gp-survey/tests/survey.rs` `a_perfect_fit_has_no_standardized_residuals_rather_than_infinite_ones`: a perfect fit gives finite standardized residuals.
