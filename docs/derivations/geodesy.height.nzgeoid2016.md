<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# New Zealand heights by NZGeoid2016 (`geodesy.height.nzgeoid2016`)

## Method

A GNSS receiver measures height above the GRS 80 ellipsoid. New Zealand's official heights are on NZVD2016, the New Zealand Vertical Datum 2016. Its reference surface is NZGeoid2016, a quasigeoid published by Land Information New Zealand (LINZ). LINZ computed it from a global gravity model (EIGEN-6C4), gravity observations and a digital elevation model. It used no GNSS or levelling, so NZVD2016 heights are normal heights defined by the model itself, not fitted to old benchmarks.

The model is a grid of heights `N` every arc-minute. The tool reads it through `gp_geo::vgrid`, in the same way as the other national height tools (`core/crates/gp-grids/src/height.rs`):

1. **Interpolate.** The four nodes around the point, weighted bilinearly by where the point sits in the cell. This is what PROJ's vgridshift does with the same file.
2. **Subtract or add.** `H = h − N` from a GNSS height, or `h = H + N` from an NZVD2016 height.

## Equations

- `x = (λ − 160°)/(1′)`, `y = (φ + 60°)/(1′)`, `c = ⌊x⌋`, `r = ⌊y⌋`, `t = x − c`, `u = y − r`.
- `N = (1 − t)(1 − u)N₀₀ + t(1 − u)N₀₁ + (1 − t)u·N₁₀ + tu·N₁₁`.
- `H = h − N`, and `h = H + N`.

## Symbols and units

Latitude and longitude in degrees. `h` is the ellipsoidal height on NZGD2000, `H` the NZVD2016 height, and `N` the quasigeoid height above the ellipsoid, all in meters.

## Domain

- Inside the grid as PROJ-data distributes it, 160°E to 180° and 60°S to 25°S; outside it the answer is `OUT_OF_DOMAIN`.
- LINZ states the model's coverage as 160°E to 170°W, the same as NZGD2000, but the PROJ-data file stops at 180°. The Chatham Islands, inside LINZ's coverage, therefore get no answer here.
- Longitudes are read into [−180°, 180°), so the east edge, 180°, arrives as −180°. A point that misses the grid is tried again a turn east and a turn west, so −180° and 180° give the same answer, as they do in PROJ.
- The grid is fetched on first use, a 10 MB file, whole rather than tiled: `ASSET_UNAVAILABLE` without it, `ASSET_INTEGRITY` for a damaged copy.

## Approximations

The model's own accuracy: LINZ states better than 3 cm in urban areas, based on control marks that have both GNSS and levelling. It states no figure for elsewhere or offshore. The model is for heights on NZGD2000. A height on another frame brings that frame's height offset into the answer, and this tool does not move it. Heights on the 13 local vertical datums that came before NZVD2016 need LINZ's relationship grids, which are not here. The grid is stored as the float32 values of the file, about 1e-6 m. For scale, EGM96 (the generic height tool's geoid) differs from NZGeoid2016 by −0.30 to +3.31 m at 500 random points across the grid, which is mostly ocean.

## Worked example

- sourcePublisher: PROJ (OSGeo)
- sourceTitle: PROJ vgridshift applying nz_linz_nzgeoid2016.tif
- sourceEdition: PROJ 9.9.0; the LINZ grid as PROJ-data distributes it, sha256 b986261d…d1f027
- sourceLocator: 41°17.4′S 174°46.8′E, h 120 m
- independent: no
- inputs: lat −41.29, lon 174.78, height 120 m, from ellipsoidal
- outputs: H 106.968075 m
- tolerance: 0.00001 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-13

LINZ's page prints no worked point, so the issuer-check half of add-international-grids task 6 is still open for this tool.

## Differential tests

- `tools/vectors/gen_nzgeoid2016.py` builds 29 of the 30 vectors in `core/vectors/geodesy.height.nzgeoid2016.jsonl` from PROJ 9.9.0's vgridshift applying `nz_linz_nzgeoid2016.tif`, the same grid the asset is packed from. Twenty places run from Cape Reinga to Stewart Island, Aoraki summit included, plus the primary example, a grid node, and the east edge written as −180°, all ellipsoidal to NZVD2016; six of them run the other way. All agree within 0.00001 m. The last vector is the refusal at Waitangi in the Chatham Islands.
- Measured on 2026-12-13, not in CI: 5,000 seeded random points over the whole grid, run through the Wasm build, agree with the same PROJ command within 5e-9 m, the rounding of PROJ's printed output.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `nzgeoid2016_heights_round_trip_and_stay_in_the_grids_range`: at five places `H = h − N` holds to 1e-9 m; the reverse returns the starting height and the same `N`; `N` stays within the grid's own range, −46.63 to 54.32 m; the corners answer; 180° and −180° give the same answer; a step past each edge is refused, and so are the Chatham Islands.
- `core/crates/gp-geo/src/vgrid.rs` `bilinear_inside_none_outside`: the reader interpolates bilinearly and refuses points off the grid.
- `tools/data/nzgeoid2016-assets.test.mjs`: the committed package has the pinned digest and the extent PROJ-data gives.
