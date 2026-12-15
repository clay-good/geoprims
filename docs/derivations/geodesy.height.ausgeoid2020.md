<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Australian heights by AUSGeoid2020 (`geodesy.height.ausgeoid2020`)

## Method

A GNSS receiver measures height above the GRS 80 ellipsoid. Australia's official heights are on AHD, the Australian Height Datum. Geoscience Australia (GA) publishes AUSGeoid2020, the separation between the GDA2020 ellipsoid and AHD, as a grid every arc-minute. It is a combined model: a gravimetric quasigeoid plus a geometric part fitted to marks with both GNSS and AHD heights, which absorbs AHD's offset from the quasigeoid (about −0.5 m in the south-west to +0.5 m in the north-east, GA says). EPSG registers it as operation 8451.

AHD is defined on land, so the grid has values only on and near land; offshore nodes are no-data. The grid is served in 10° tiles (`tools/data/height-tiles-assets.mjs`), and a square with no value at all has no tile. The tool reads the tile holding the point through `gp_geo::vgrid`, as the other national height tools read their grids (`core/crates/gp-grids/src/height.rs`):

1. **Pick the tile.** The 10° square holding the point, named for its south-west corner. Each tile carries every node around its square and one more on each side, so a point on an edge reads the same four nodes from either tile.
2. **Interpolate.** The four nodes around the point, weighted bilinearly by where the point sits in the cell. A node with no value is left out and the other weights are scaled to sum to one, as PROJ's vgridshift does; with no node left there is no answer.
3. **Subtract or add.** `H = h − N` from a GNSS height, or `h = H + N` from an AHD height.

## Equations

- Tile: `S = 10°·⌊φ/10°⌋`, `W = 10°·⌊λ/10°⌋`.
- `x = (λ − λ₀)/(1′)`, `y = (φ − φ₀)/(1′)` from the tile's south-west node `(φ₀, λ₀)`, `c = ⌊x⌋`, `r = ⌊y⌋`, `t = x − c`, `u = y − r`.
- Weights `w₀₀ = (1 − t)(1 − u)`, `w₀₁ = t(1 − u)`, `w₁₀ = (1 − t)u`, `w₁₁ = tu`.
- `N = Σ wᵢⱼNᵢⱼ / Σ wᵢⱼ` over the nodes with a value; with all four, the denominator is 1 and this is plain bilinear.
- `H = h − N`, and `h = H + N`.

## Symbols and units

Latitude and longitude in degrees. `h` is the ellipsoidal height on GDA2020, `H` the AHD height, and `N` the ellipsoid to AHD separation, all in meters.

## Domain

- The grid covers 93°E to 173°59′E and 60°59′S to 8°S. Nineteen 10° tiles hold values, Christmas Island and the Cocos (Keeling) Islands included.
- Offshore, past the grid, or in a square with no tile, the answer is `OUT_OF_DOMAIN`. Within an arc-minute of the shore the answer comes from the nodes on land, reweighted.
- Each tile is fetched on first use, about 1.4 MB: `ASSET_UNAVAILABLE` without it, `ASSET_INTEGRITY` for a damaged copy. A point outside every tile is refused without fetching anything.

## Approximations

EPSG records the transformation's accuracy as 15 cm; GA publishes a separate grid of the model's uncertainty at each place, which is not shown here. The model is for GDA2020 heights. A GDA94 height should go through `geodesy.datum.gda2020` first, which moves it by about 0.1 m (−0.0977 m at Alice Springs). Near the shore the reweighting is PROJ's, not something GA documents. The grid is stored as the float32 values of the file, about 1e-6 m. For scale, EGM96 (the generic height tool's geoid) differs from AUSGeoid2020 by −3.67 to +0.69 m at every second node with a value, the largest gap at Christmas Island.

## Worked example

- sourcePublisher: PROJ (OSGeo)
- sourceTitle: PROJ vgridshift applying au_ga_AUSGeoid2020_20180201.tif
- sourceEdition: PROJ 9.9.0; the GA grid as PROJ-data distributes it, sha256 1eb8bc33…98af
- sourceLocator: Parliament House, Canberra, 35.3081°S 149.1245°E, h 600 m
- independent: no
- inputs: lat −35.3081, lon 149.1245, height 600 m, from ellipsoidal
- outputs: H 580.696642 m
- tolerance: 0.00001 m
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

GA's page prints no worked point. As an issuer check on the data itself, 19 nodes were read on 2026-12-14 straight from GA's own NTv2 file, `AUSGeoid2020_20180201.gsb` on GA's download server (header updated 2022-09-08), by byte range: the 17 with a value, from Sydney to the Cocos Islands, equal PROJ-data's float32 values exactly, and the two offshore ones carry GA's no-data value, −999. So the converted grid PROJ and this tool read is GA's, node for node where checked.

## Differential tests

- `tools/vectors/gen_ausgeoid2020.py` builds 31 of the 33 vectors in `core/vectors/geodesy.height.ausgeoid2020.jsonl` from PROJ 9.9.0's vgridshift applying `au_ga_AUSGeoid2020_20180201.tif`, the same grid the tiles are packed from: Parliament House, twenty places from Perth to Brisbane and Hobart to Thursday Island, Christmas Island and the Cocos Islands, Kosciuszko's summit included, three tile corners and edges, and a point beside an offshore no-data node, where PROJ reweights the other three, all ellipsoidal to AHD; six of them run the other way. All agree within 0.00001 m. The last two vectors are refusals: the Tasman Sea, where PROJ refuses too, and Wellington, past the east edge.
- Measured on 2026-12-14, not in CI: 30,000 seeded random points over the whole grid, run through the Wasm build against the same PROJ command printing nine decimals. PROJ answers 5,209 of them and the tool answers the same 5,209, within 5.0e-10 m, the rounding of PROJ's output, near the shore included; both refuse the other 24,791.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `ausgeoid2020_heights_round_trip_and_its_tiles_agree`: the tool's tile list, the committed tiles and the registry's pinned files are the same 19; every tile is under 2 MB; on every tile's south and west edges and corner, each tile holding the point reads the same value; at seven places, the coast and a tile corner among them, `H = h − N` holds to 1e-9 m, the reverse returns the starting height and the same `N`, and `N` stays within the grid's range, −41.417 to 75.140 m; offshore, past each edge, and a square with no tile are refused.
- `core/crates/gp-geo/src/vgrid.rs` `a_no_data_node_is_left_out_and_the_rest_reweighted`: a missing node is left out and the others reweighted; on a missing node, or with all four missing, there is no value.
