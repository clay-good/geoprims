<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Canadian heights by CGG2013a (`geodesy.height.cgg2013a`)

## Method

A GNSS receiver measures height above the GRS 80 ellipsoid. Canada's official heights since 2013 are on CGVD2013, the Canadian Geodetic Vertical Datum of 2013. Its reference surface is a geoid, and Natural Resources Canada (NRCan) publishes it as CGG2013a, the Canadian Gravimetric Geoid 2013a. The grid used here is the one for NAD83(CSRS) ellipsoidal heights, CGG2013an83, which EPSG registers as operation 9247.

The model is a grid of geoid heights `N` every two arc-minutes. It is served in 20° tiles (`tools/data/height-tiles-assets.mjs`), and the tool reads the tile holding the point through `gp_geo::vgrid`, as the other national height tools read their grids (`core/crates/gp-grids/src/height.rs`):

1. **Pick the tile.** The 20° square holding the point, named for its south-west corner. Each tile carries every node around its square and one more on each side, so a point on an edge reads the same four nodes from either tile.
2. **Interpolate.** The four nodes around the point, weighted bilinearly by where the point sits in the cell. This is what PROJ's vgridshift does with the same file.
3. **Subtract or add.** `H = h − N` from a GNSS height, or `h = H + N` from a CGVD2013 height.

## Equations

- Tile: `S = 20°·⌊φ/20°⌋`, `W = 20°·⌊λ/20°⌋`.
- `x = (λ − λ₀)/(2′)`, `y = (φ − φ₀)/(2′)` from the tile's south-west node `(φ₀, λ₀)`, `c = ⌊x⌋`, `r = ⌊y⌋`, `t = x − c`, `u = y − r`.
- `N = (1 − t)(1 − u)N₀₀ + t(1 − u)N₀₁ + (1 − t)u·N₁₀ + tu·N₁₁`.
- `H = h − N`, and `h = H + N`.

## Symbols and units

Latitude and longitude in degrees. `h` is the ellipsoidal height on NAD83(CSRS), `H` the CGVD2013 height, and `N` the geoid height above the ellipsoid, all in meters.

## Domain

- The grid covers 10°N to 90°N and 170°W to 10°W, with its nodes half a cell in from whole degrees (the first at 10°1′N, 169°59′W).
- Only the 24 tiles that meet EPSG's area of use for the grid (Canada onshore and offshore, 38.21°N to 86.46°N and 141.01°W to 40.73°W) are served: 20°N to 90°N and 160°W to 40°W. Outside them the answer is `OUT_OF_DOMAIN`, although PROJ would answer from the full grid, for example in Mexico.
- Each tile is fetched on first use, about 1.4 MB: `ASSET_UNAVAILABLE` without it, `ASSET_INTEGRITY` for a damaged copy. A point outside every tile is refused without fetching anything.

## Approximations

EPSG records the transformation's accuracy as 3 cm. The model is for NAD83(CSRS) heights at epoch 2010. NRCan's velocity grid v7 moves the ground vertically by −0.7 to +2.9 cm a year (measured over the committed `nad83v70vg` grid), so a height at another epoch carries that motion. A height on ITRF needs NRCan's other CGG2013a grid (CGG2013ai08), which is not here. CGVD28 heights, the older datum, differ from CGVD2013 by −2.26 to +2.82 m across NRCan's conversion grid `ca_nrc_HT2_2010v70_CGG2013a.tif`, and that conversion is not here. The grid stores millimetres as 32-bit integers; the packer reads them into float32 metres, as PROJ reads them, which keeps them to about 4e-6 m. For scale, EGM96 (the generic height tool's geoid) differs from CGG2013a by −5.66 to +4.45 m at every third node of the area served, the extremes in the St. Elias Mountains and on Ellesmere Island.

## Worked example

- sourcePublisher: PROJ (OSGeo)
- sourceTitle: PROJ vgridshift applying ca_nrc_CGG2013an83.tif
- sourceEdition: PROJ 9.9.0; the NRCan grid as PROJ-data distributes it, sha256 a129e9e9…2968cb
- sourceLocator: Parliament Hill, Ottawa, 45.4236°N 75.7009°W, h 100 m
- independent: no
- inputs: lat 45.4236, lon −75.7009, height 100 m, from ellipsoidal
- outputs: H 132.580082 m
- tolerance: 0.00001 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

NRCan's GPS·H page publishes sample batch files with inputs only and no results, and its download of the grid needs an account, so there is no issuer point; the issuer-check half of add-international-grids task 6 is still open for this tool.

## Differential tests

- `tools/vectors/gen_cgg2013a.py` builds 30 of the 32 vectors in `core/vectors/geodesy.height.cgg2013a.jsonl` from PROJ 9.9.0's vgridshift applying `ca_nrc_CGG2013an83.tif`, the same grid the tiles are packed from: Parliament Hill, twenty places from Victoria to St. John's and Alert, Mount Logan's summit included, a corner where four tiles meet, a tile edge, and a grid node, all ellipsoidal to CGVD2013; six of them run the other way. All agree within 0.00001 m. The last two vectors are refusals: Mexico City, south of the tiles served, and London.
- Measured on 2026-12-14, not in CI: 5,000 seeded random points over the tiles served, 20°N to 89.98°N and 160°W to 40°W, run through the Wasm build, agree with the same PROJ command printing nine decimals within 5.0e-10 m, the rounding of PROJ's output.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `cgg2013a_heights_round_trip_and_its_tiles_agree`: the tool's tile list, the committed tiles and the registry's pinned files are the same 24; every tile is under 2 MB; on every tile's south and west edges and corner, each tile holding the point reads the same value; at six places `H = h − N` holds to 1e-9 m, the reverse returns the starting height and the same `N`, and `N` stays within the grid's range, −69.013 to 68.611 m; the served corners answer and a step past each side is refused.
- `core/crates/gp-geo/src/vgrid.rs` `bilinear_inside_none_outside`: the reader interpolates bilinearly and refuses points off the grid.
