<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Terrain-following waypoint heights (`drone.mission.terrain-following`)

## Method

A terrain-following flight holds one height over the ground instead of one height over the takeoff point. The ground comes from a digital elevation model (DEM): you read the ground elevation at each waypoint from it, and the tool adds the height you want over the ground and a clearance margin. Every height it returns is typed: above sea level (the DEM's own vertical datum), above the takeoff point, or above the WGS 84 ellipsoid, and each waypoint row names its reference in the words the export tool takes (`msl`, `takeoff`, `hae`), so the list can go straight to `drone.mission.export`. Ellipsoid heights add the EGM96 geoid height N at each waypoint, read from the same 15′ grid with the same 12-point cubic interpolation as `geodesy.geoid.geoid-height` (shared code in `gp_geo::geoid`). The result names the DEM and the vertical accuracy you give for it.

The spec's surface-model rule applies before anything is computed: the tool refuses to run until you acknowledge that a DEM counts trees, buildings, and towers unevenly or not at all, and a clearance margin (15 m unless you set one) is added to every waypoint. GLO-30, the model the spec names, is a surface model: it includes buildings and vegetation, unevenly (Copernicus DEM Product Handbook).

## Equations

- Above sea level: H_i = g_i + a + c.
- Above takeoff: H_i − e_0.
- Above the ellipsoid: h_i = H_i + N(φ_i, λ_i).
- Highest and lowest: the largest and smallest of the waypoint heights in the chosen reference.

## Symbols and units

g_i ground elevation at waypoint i from the DEM (m above sea level, any length unit accepted); a height over the ground; c clearance margin (default 15 m); e_0 takeoff elevation above sea level; N EGM96 geoid height at the waypoint's latitude φ_i and longitude λ_i (degrees); H_i and h_i the returned heights in meters. The DEM name is text and its vertical accuracy a length, both reported back as given.

## Domain

1 to 10,000 waypoints, latitudes from −90° to 90°, longitudes normalized to [−180°, 180°) with a notice, ground elevations from −500 m to 9,000 m, a height over the ground from 0 to 1,000 m, a margin from 0 to 500 m, and a DEM accuracy from 0 to 1,000 m. Heights above takeoff need the takeoff elevation, held to the same −500 m to 9,000 m as the ground. A missing acknowledgment, DEM name, or accuracy is an input error.

## Approximations

None in the arithmetic. The tool does not read a DEM: the ground at each waypoint is what you enter, so the result carries the DEM's own error and its datum (EGM2008 heights for GLO-30). The ground between waypoints is not checked, so a ridge between two waypoints is missed; add waypoints where the ground rises. The ellipsoid heights use EGM96, whose 15′ grid is within 0.17 m of the full model, which itself is good to about 0.5 to 1 m; mixing that with a DEM on EGM2008 adds the difference between the two geoids, usually well under a meter.

## Worked example

- sourcePublisher: GeographicLib (C. F. F. Karney)
- sourceTitle: GeoidEval, with the egm96-15 grid
- sourceEdition: GeographicLib 2.7, egm96-15 (2009-08-29)
- sourceLocator: GeoidEval -n egm96-15 at 39.74° N, 105.25° W to 105.235° W
- independent: yes
- inputs: four waypoints along 39.74° N from 105.25° W to 105.235° W with GLO-30 ground at 1,810, 1,862, 1,905, and 1,871 m; 80 m over the ground; the default 15 m margin; heights above the ellipsoid
- outputs: each waypoint's height is its ground + 95 m + GeoidEval's N there (about −15.37 m at the first); the sea-level heights are 1,905, 1,957, 2,000, and 1,966 m, the spec's DEM plus 80 m plus the margin
- tolerance: 1 mm (GeoidEval prints N to 0.1 mm)
- verifiedBy: golden vectors v001 to v003, run by the core on every build
- verifiedOn: 2026-12-14

The ground elevations are inputs, so the independent part of the example is the geoid height; the rest is the spec's own sum.

## Differential tests

- `tools/vectors/gen_drone_heights.py`: a separate Python statement of the sums, with N from GeographicLib GeoidEval, at 17 missions (the spec ridge with the default, zero, and 25 m margins, feet in and out, the Alps, Cape Town, Reykjavik, the antimeridian, the Dead Sea below sea level, Everest above takeoff, a 30-waypoint climb) and 9 refusals (two, added 2026-12-14, a takeoff elevation outside −500 m to 9,000 m), plus the Dead Sea above a takeoff below sea level
- `core/vectors/drone.mission.terrain-following.jsonl`: those 23 vectors, run through the core on every build

## Invariants

- `core/crates/gp-drone/tests/mission.rs` `terrain_following_scenario_and_invariants`: the spec scenario (80 m over a ridge gives each waypoint's DEM ground plus 80 m plus the margin, with the DEM and its accuracy listed); the tool is blocked without the acknowledgment; at margins of 0, 15, and 40 m, heights above takeoff are the sea-level heights less the takeoff elevation, ellipsoid heights are the sea-level heights plus the same N the Part 107 tool uses at that point, N stays within the geoid's −107 to 86 m, and the default margin is 15 m.
