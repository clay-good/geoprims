<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# NTF to RGF93 by IGN's grid (`geodesy.datum.rgf93`)

## Method

Old French coordinates are on NTF, the datum of the Lambert I to IV zones and Lambert II étendu, drawn on the Clarke 1880 (IGN) ellipsoid. Modern ones are on RGF93, France's realization of ETRS89 on GRS 80, which Lambert-93 is drawn on. IGN's official step between them is not one set of parameters but a geocentric translation that varies across France: tX, tY and tZ at the nodes of a 0.1° grid, gr3df97a. IGN describes the method in its note NT/G 88, and IOGP Guidance Note 7-2 section 4.3.1.1 gives its steps. The grid's nodes are RGF93 positions, and its translations go from NTF to RGF93.

From NTF to RGF93:

1. **To geocentric coordinates** on Clarke 1880 (IGN). NTF has no ellipsoidal heights, so the height is taken as 0 unless one is given.
2. **Find roughly where the point is going.** Add IGN's mean translation for all of France, −168 m, −60 m and +320 m (EPSG transformation 1651), and convert to a latitude and longitude on GRS 80.
3. **Read the grid there**, bilinearly between the four 0.1° nodes around that approximate RGF93 position.
4. **Add the translation** to the NTF geocentric coordinates, and convert back to a latitude and longitude on GRS 80 by Vermeille's closed form.

From RGF93 to NTF the grid is read at the RGF93 point itself, the translation is taken away, and the result goes back on Clarke 1880 (IGN).

## Equations

- `R_N = a / √(1 − e² sin²φ)`, `X = (R_N + h) cos φ cos λ`, `Y = (R_N + h) cos φ sin λ`, `Z = (R_N(1 − e²) + h) sin φ`.
- Forward: `(φ', λ') = geographic_GRS80(X_NTF − 168, Y_NTF − 60, Z_NTF + 320)`, then `t = bilinear(grid, φ', λ')` and `X_RGF93 = X_NTF + tX`, likewise Y and Z.
- Reverse: `t = bilinear(grid, φ_RGF93, λ_RGF93)` and `X_NTF = X_RGF93 − tX`, likewise Y and Z.
- Clarke 1880 (IGN): `a = 6378249.2 m`, `1/f = 293.466021293627`. GRS 80: `a = 6378137 m`, `1/f = 298.257222101`.
- Ground move: `north = Δφ·M`, `east = Δλ·N cos φ`, `shift = √(north² + east²)`, `azimuth = atan2(east, north)`.

## Symbols and units

Latitude and longitude in degrees east of Greenwich, height in metres above the ellipsoid of the datum the coordinates are on, the translation in metres along the geocentric axes, the move in metres and its direction in degrees from true north.

## Domain

- The grid covers 41°N to 52°N and 5.5°W to 10°E, mainland France and Corsica, with a value at every node. Outside it the answer is `OUT_OF_DOMAIN`, and the forward is refused when the approximate RGF93 position falls outside.
- The asset `gr3df97a` holds the three translations as three files packed losslessly from PROJ-data's `fr_ign_gr3df97a.tif`, digests pinned in `tools/data/gr3df97a-assets.mjs`.

## Approximations

- IGN's forward makes one pass from its mean translation, where PROJ's `xyzgridshift` iterates until the RGF93 point stops moving. At 5,000 random points across the grid the two agree within 0.42 mm, measured; the reverse computes the same thing in both and agrees within 0.07 µm.
- The NTF height is assumed. Going to RGF93 the height out is therefore not a real height, and IOGP says to drop it. Going to NTF the latitude and longitude barely depend on it: the reverse reads the grid at the RGF93 point whatever the height.
- EPSG records the transformation (EPSG 9327) at 1 m. That is what the grid is worth against the old network, not an error in the arithmetic.

## Worked example

- sourcePublisher: IOGP, EPSG Geodetic Parameter Dataset
- sourceTitle: EPSG coordinate operation method 1087, Geocentric translation by grid interpolation (IGN)
- sourceEdition: Revised 2025-08-19
- sourceLocator: The method's example, with every intermediate printed: IGN's approximate RGF93 position, the four grid nodes, the interpolated translation, the geocentric coordinates on both sides, and the same point in reverse
- independent: yes
- inputs: NTF lat 48°50'40.2441"N, lon 2°25'32.4187"E, height 0 m
- outputs: RGF93 48°50'40.0050"N 2°25'29.8960"E
- tolerance: 0.00005 arcseconds, the precision printed
- verifiedBy: golden vectors v001 and v002 and `core/crates/gp-geo/tests/ntf.rs` `epsgs_worked_example_with_every_intermediate`
- verifiedOn: 2026-12-13

The example's Z line prints +320.189 for the translation, the value of the first node, but its sum uses 320.170, which is what the interpolation gives; the test holds the interpolated value. Its approximate longitude, 2.42495203°, comes out 5.4e-9° (0.4 mm) from this tool's, a hair more than the printed rounding, and moves the translation by under a micrometre.

## Differential tests

- `tools/vectors/gen_rgf93.py` builds 26 of the 29 vectors in `core/vectors/geodesy.datum.rgf93.jsonl` from PROJ 9.9.0 applying the same grid file by the pipeline PROJ picks for EPSG 9327 (`cart`, `xyzgridshift` with `grid_ref=output_crs`, `cart` inverse): twenty places from Brest to Strasbourg and Dunkirk to Ajaccio within 1e-8 degrees going to RGF93, and six of them in reverse within 1e-9 degrees. The other three are the EPSG example each way and a point south of the grid.
- `core/crates/gp-geo/tests/ntf.rs` `epsgs_worked_example_with_every_intermediate`: the four grid nodes the example prints, the approximate RGF93 position, the interpolated translation, the NTF geocentric coordinates and their sum, and the RGF93 result, then the reverse with its own geocentric coordinates, all reproduce.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `rgf93_round_trips_and_stops_at_the_grids_edge`: at thirty points across France the translations stay inside the range of the grid's nodes and the move stays between 30 and 85 m (31.8 to 81.7 m at 5,000 random points); NTF to RGF93 and back returns within a millimetre; the grid's four corners answer and a step past each edge is `OUT_OF_DOMAIN`; and leaving the height out is the same as giving 0.
