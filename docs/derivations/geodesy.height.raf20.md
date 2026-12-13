<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# French IGN69 altitudes by RAF20 (`geodesy.height.raf20`)

## Method

A GNSS receiver measures height above the GRS 80 ellipsoid. In mainland France, maps, plans and benchmarks give altitudes on NGF-IGN69 instead. These are normal heights from the national levelling, and an altitude reads 42 to 56 m less than the GNSS height at the same point. RAF20 is the surface IGN publishes to bridge the two. Its ISG entry, written by its author F. L'Écu, describes it as a hybrid quasi-geoid. It starts from the gravimetric quasi-geoid QGF16, adapts it to GNSS/levelling points, and gives the height of the IGN69 reference surface above GRS 80 on RGF93 v2b. It replaces RAF18b.

The surface is a grid of heights `N` every 1.5′ of latitude and 2′ of longitude, from 5.5°W to 8.5°E and 42°N to 51.5°N. The tool reads it through `gp_geo::vgrid`, in the same way as the other national height tools (`core/crates/gp-grids/src/height.rs`):

1. **Interpolate.** The four nodes around the point, weighted bilinearly by where the point sits in the cell. This is what PROJ's vgridshift does with the same file.
2. **Subtract or add.** `H = h − N` from a GNSS height, or `h = H + N` from an IGN69 altitude.

## Equations

- `x = (λ + 5.5°)/Δλ`, `y = (φ − 42°)/0.025°`, with `Δλ` the file's 0.0333333333333°; `c = ⌊x⌋`, `r = ⌊y⌋`, `t = x − c`, `u = y − r`.
- `N = (1 − t)(1 − u)N₀₀ + t(1 − u)N₀₁ + (1 − t)u·N₁₀ + tu·N₁₁`.
- `H = h − N`, and `h = H + N`.

## Symbols and units

Latitude and longitude in degrees. `h` is the ellipsoidal height on RGF93 v2b, `H` the NGF-IGN69 altitude, and `N` the height of the IGN69 surface above the ellipsoid, all in meters.

## Domain

- Inside the grid, 5.5°W to 8.5°E and 42°N to 51.5°N; outside it the answer is `OUT_OF_DOMAIN`.
- The file gives its longitude spacing as 1/30° to thirteen digits, which puts its east edge at 8.499999999986°E. A point at exactly 8.5°E is refused, as PROJ's vgridshift refuses it on the same file.
- Corsica, east of 8.5°E for the most part, uses its own grid (RAC09) and its own altitudes (IGN78), which are not here.
- The rectangle also covers sea and parts of neighbouring countries. The tool answers there, but the surface was fitted to French levelling, so those answers are not IGN69 altitudes, and the limitations say so.
- The grid is fetched on first use: `ASSET_UNAVAILABLE` without it, `ASSET_INTEGRITY` for a damaged copy.

## Approximations

The surface's own accuracy: IGN reports a standard deviation of 1 cm against about 6,800 independent GNSS/levelling points. The surface is for heights on RGF93 v2b. A height on another frame brings that frame's height offset into the answer, and this tool does not move it. The grid is stored as the float32 values of the file, about 1e-6 m. For scale, EGM96 (the generic height tool's geoid) differs from RAF20 by −1.56 to +1.56 m at 500 random points across the grid. That spread includes sea, the Alps and the area outside France.

## Worked example

- sourcePublisher: PROJ (OSGeo)
- sourceTitle: PROJ vgridshift applying fr_ign_RAF20.tif
- sourceEdition: PROJ 9.9.0; the IGN grid as PROJ-data distributes it, sha256 dc0cc2a3…f25605
- sourceLocator: 48°51′N 2°21′E, h 150 m
- independent: no
- inputs: lat 48.85, lon 2.35, height 150 m, from ellipsoidal
- outputs: H 106.2045 m
- tolerance: 0.00001 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-13

No IGN worked point was found to reproduce, so the issuer-check half of add-international-grids task 6 is still open for this tool.

## Differential tests

- `tools/vectors/gen_raf20.py` builds 28 of the 29 vectors in `core/vectors/geodesy.height.raf20.jsonl` from PROJ 9.9.0's vgridshift applying `fr_ign_RAF20.tif`, the same grid the asset is packed from. Twenty places run from Brest to Strasbourg and from Dunkirk to the Pic du Midi, plus the primary example and a grid node, all ellipsoidal to IGN69; six of them run the other way. All agree within 0.00001 m. The last vector is the refusal in central Corsica.
- Measured on 2026-12-13, not in CI: 5,000 seeded random points over the whole grid, run through the Wasm build, agree with the same PROJ command within 5e-9 m, the rounding of PROJ's printed output.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `raf20_heights_round_trip_and_stay_in_the_grids_range`: at five places `H = h − N` holds to 1e-9 m; the reverse returns the starting height and the same `N`; `N` stays within the grid's own range, 42.07 to 56.43 m; the corners answer, and a step past each edge is refused, exactly 8.5°E included.
- `core/crates/gp-geo/src/vgrid.rs` `bilinear_inside_none_outside`: the reader interpolates bilinearly and refuses points off the grid.
- `tools/data/raf20-assets.test.mjs`: the committed package has the pinned digest and the extent the ISG entry gives.
