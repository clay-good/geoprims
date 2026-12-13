<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# South African heights by SAGEOID2010 (`geodesy.height.sageoid2010`)

## Method

A GNSS receiver measures height above the GRS 80 ellipsoid. South African maps and benchmarks use heights on the Land Levelling Datum (LLD), which sit tens of meters away from the ellipsoid. SAGEOID2010, also called SAGEOID10, is the surface the Chief Directorate: National Geospatial Information (CD:NGI) published to bridge them. Chandler and Merry (PositionIT, June 2010) built it as a hybrid model. They started from a gravimetric geoid, from land gravity, altimetry, a DEM and EGM2008. They then added a correction surface, fitted to GPS/levelling at South African benchmarks, so the model lands on the LLD rather than on a pure geoid.

The model is a grid of geoid heights `N` every 2.5′, from 16°E to 33°E and from 35°S to 22°S. The tool reads it through `gp_geo::vgrid`:

1. **Interpolate.** The four nodes around the point, weighted bilinearly by where the point sits in the cell. This is what PROJ's vgridshift does with the same file.
2. **Subtract or add.** `H = h − N` from a GNSS height, or `h = H + N` from an LLD height.

## Equations

- `x = (λ − 16°)/(2.5′)`, `y = (φ + 35°)/(2.5′)`, `c = ⌊x⌋`, `r = ⌊y⌋`, `t = x − c`, `u = y − r`.
- `N = (1 − t)(1 − u)N₀₀ + t(1 − u)N₀₁ + (1 − t)u·N₁₀ + tu·N₁₁`.
- `H = h − N`, and `h = H + N`.

## Symbols and units

Latitude and longitude in degrees; `h` the ellipsoidal height, `H` the Land Levelling Datum height, and `N` the geoid height, all in meters.

## Domain

- Inside the grid, 16°E to 33°E and 35°S to 22°S, edges included; outside it the answer is `OUT_OF_DOMAIN`.
- The grid is fetched on first use: `ASSET_UNAVAILABLE` without it, `ASSET_INTEGRITY` for a damaged copy.
- The authors say the model is valid only inside South Africa's borders. The grid covers a larger rectangle, with parts of Namibia, Botswana, Zimbabwe, Mozambique, eSwatini and Lesotho. The tool answers there, because it has no border to test against, and its limitations say the model does not stand behind those answers.

## Approximations

The model's own accuracy, which Chandler and Merry estimate at 7 cm. Two checks give that figure. In cross-validation, 8 of 79 benchmarks were held out ten times, for an RMS of 7 cm. At 39 benchmarks measured after the model was built, the standard deviation was 7 cm, the mean 0.4 cm, and the worst 28 cm, near Port Shepstone. The model was made for heights on TrigNet's ITRF2005 frame. A height on another frame brings that frame's height offset into the answer, and this tool does not move it. The grid is stored as the float32 values of the file, about 1e-6 m. For scale, EGM96 (the generic height tool's geoid) differs from SAGEOID2010 by −0.97 to +0.84 m at 500 random points across the grid.

## Worked example

- sourcePublisher: PROJ (OSGeo)
- sourceTitle: PROJ vgridshift applying za_cdngi_sageoid2010.tif
- sourceEdition: PROJ 9.9.0; the CD:NGI grid as PROJ-data distributes it, sha256 3e13e63b…59a1e
- sourceLocator: 25°45′S 28°11′E, h 1400 m
- independent: no
- inputs: lat −25.75, lon 28.19, height 1400 m, from ellipsoidal
- outputs: H 1375.053087 m (N 24.946913 m)
- tolerance: 0.00001 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-13

Chandler and Merry print no worked point, so no issuer example is reproduced here. That leaves the issuer-check half of add-international-grids task 6 open for this tool.

## Differential tests

- `tools/vectors/gen_sageoid2010.py` builds 28 of the 29 vectors in `core/vectors/geodesy.height.sageoid2010.jsonl` from PROJ 9.9.0's vgridshift applying `za_cdngi_sageoid2010.tif`, the same grid the asset is packed from. Twenty places run from Musina to Cape Agulhas and from Springbok to Richards Bay, plus the primary example and a grid node, all ellipsoidal to LLD; six of them run the other way. All agree within 0.00001 m. The last vector is the refusal at Harare, north of the grid.
- Measured on 2026-12-13, not in CI: 5,000 seeded random points over the whole grid, run through the Wasm build, agree with the same PROJ command within 5e-9 m, the rounding of PROJ's printed output.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `sageoid2010_heights_round_trip_and_stay_in_the_grids_range`: at five places `H = h − N` holds to 1e-9 m; the reverse returns the starting height and the same `N`; `N` stays within the grid's own range, 3.81 to 37.98 m; the corners answer, and a step past each edge is refused.
- `core/crates/gp-geo/src/vgrid.rs` `bilinear_inside_none_outside`: the reader interpolates bilinearly and refuses points off the grid.
- `tools/data/sageoid2010-assets.test.mjs`: the committed package has the pinned digest and the extent Chandler and Merry give.
