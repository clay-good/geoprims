<!-- Derivation note (trust/correctness-program layer A). -->
# Elevation profile along a path (`raster.terrain.profile`)

## Method

The operation reads a north-up grid of elevations the way the contour tool does (a meter grid with its cell size, or a geographic grid with its step in degrees and its north-west point) and a path of two or more points. It cuts each edge of the path into equal steps no longer than the grid's resolution, reads the ground at every step, and adds up the climb, the drop, and the steepest grade between neighboring samples. On a geographic grid the edges are WGS 84 geodesics, stepped by Karney's inverse and direct solutions; on a meter grid, whose path is given as rows and columns, they are straight lines. On request it adds the Earth's bulge to each sample, so a straight line drawn on the profile is a sight line on the curved Earth.

## Equations

- Resolution r = the shorter of the north-south and east-west grid steps in meters; on a geographic grid both are taken from the WGS 84 meridian and prime-vertical radii at the grid row farthest from the equator, where the east-west step is narrowest
- Steps per edge n = ⌈L_edge / spacing⌉, spacing ≤ r (default r); samples at L_edge × j / n for j = 1 … n, the edge's start being the previous edge's end
- Bilinear elevation at fractional grid position (i + a, j + b): z = (1 − a)(1 − b) z(i, j) + (1 − a) b z(i, j + 1) + a (1 − b) z(i + 1, j) + a b z(i + 1, j + 1); a grid point with zero weight is not read
- Nearest elevation: z(⌊i + a + ½⌋, ⌊j + b + ½⌋)
- Climb = Σ max(0, z_k+1 − z_k), drop = Σ max(0, z_k − z_k+1), over neighboring samples that both hold data
- Grade_k = |z_k+1 − z_k| / (s_k+1 − s_k) × 100%; the steepest is the largest
- Bulge at distance s on a path of length L: s (L − s) / (2 Re), Re = R / (1 − k); largest at the middle, L² / (8 Re)

## Symbols and units

Elevations z in meters; distances s and lengths L in meters (reported in kilometers); grid positions i, j in rows and columns counted from the north-west point; R = 6,371,000 m; k the refraction coefficient, dimensionless (0.13 by default).

## Domain

A grid of at least 2 by 2 and at most 300 by 300 points; 2 to 1,000 path points, each inside the grid's outer row and column of points, none repeating the one before; a spacing above zero and no coarser than the resolution; at most 20,000 samples. A path in latitude and longitude needs a geographic grid. A path point outside the grid, or a geodesic edge that bows out of it, is OUT_OF_DOMAIN; too many samples is LIMIT_EXCEEDED; anything else malformed is INVALID_INPUT. A sample whose grid points include no data has no elevation, is counted, raises PROFILE_NO_DATA, and is left out of the totals.

## Approximations

The ground between grid points is the bilinear blend of the four around it, so any feature narrower than a cell is smoothed away. Climb and drop depend on the spacing: finer sampling over rough ground finds more of both. The bulge is the planner's parabola rather than the exact circle, which differs from it by a part in (L / Re)², below a millimeter on a 100 km path. On a geographic grid the cells are equal steps of latitude and longitude, so the default spacing is set where the east-west step is shortest and is finer than a cell elsewhere.

## Worked example

- sourcePublisher: Charles Karney and the GDAL/OGR contributors
- sourceTitle: GeographicLib for Python and gdallocationinfo
- sourceEdition: GeographicLib 2.1; GDAL 3.13.3
- sourceLocator: Geodesic.WGS84.InverseLine and Position for the samples; gdallocationinfo -geoloc -r bilinear on the grid written as a Float64 GeoTIFF whose pixel centers are the grid points
- independent: yes
- inputs: a 5 by 6 one-arc-second grid at 40° N, 105° W, and a path from 39.99995, -105.0001 to 39.99905, -104.9990
- outputs: 7 samples over 0.1371 km, golden vector v001
- tolerance: 1e-6 m in elevation, 1e-9 km in distance
- verifiedBy: golden vectors, run by the core on every build
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_profile.py`: 24 grids from 3 by 3 to 25 by 25, half geographic (a third of those across the antimeridian), with bilinear and nearest reading, the bulge, and no-data cells, sampled by GeographicLib for Python and read by gdallocationinfo, never by the core.
- `core/vectors/raster.terrain.profile.jsonl`: those vectors and two refusals.

## Invariants

- `core/crates/gp-raster/tests/profile.rs` `profile_invariants`: climb less drop is the last elevation less the first; reversing the path swaps climb and drop and keeps the length and steepest grade; adding a constant to the grid moves the lowest and highest by it and leaves climb, drop, and grade; every sample on a plane lies on the plane; the bulge leaves both ends and raises the middle by L² / (8 Re).
- `core/crates/gp-raster/tests/profile.rs` `sampling_density_scenario`: a 10 km profile on a 30 m grid returns 335 samples, 334 intervals of 30 m or less, and a one-arc-second grid at 40° N samples no coarser than its 23.7 m east-west step.
