<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# NAD83(CSRS) between epochs by NRCan's velocity grid (`geodesy.datum.nad83csrs-epoch`)

## Method

NAD83(CSRS) is Canada's realization of NAD83, fixed to the North American plate. The plate does not carry everything rigidly: the ground still moves within it, mostly as it rebounds from the ice sheets, rising about a centimetre a year around Hudson Bay. So a NAD83(CSRS) coordinate is only complete with its epoch, and the versions of the frame are tied to reference epochs: 1997.0 for v2 and v3, 2002.0 for v4, and 2010.0 for v6, v7 and v8. NRCan publishes the motion as north, east and up velocities in millimetres a year at the nodes of a 0.25° grid, the Canadian velocity grid v7.

EPSG method 1114 carries a position between epochs with it:

1. **Read the velocities** at the position given, bilinearly between the four nodes around it, as PROJ's `deformation` step reads the same file.
2. **Turn them into rates.** The north and east velocities become rates of latitude and longitude through the GRS 80 radii of curvature at the point's height; the up velocity is a rate of height as it stands.
3. **Multiply by the years** between the epochs and add.

The same formula runs in either direction, with the sign of the years; EPSG notes that iteration is possible going back but not needed in practice, and the round trip below returns to well under a millimetre.

## Equations

- `ρ = a(1 − e²)/(1 − e² sin²φ)^(3/2)`, `ν = a/(1 − e² sin²φ)^(1/2)`, on GRS 80.
- `V_φ = V_N/(ρ + h)`, `V_λ = V_E/((ν + h) cos φ)`, `V_h = V_U`, with the velocities in metres a year.
- `φ(t₂) = φ(t₁) + (t₂ − t₁) V_φ`, `λ(t₂) = λ(t₁) + (t₂ − t₁) V_λ`, `h(t₂) = h(t₁) + (t₂ − t₁) V_h`.
- Ground move: `north = Δφ·M`, `east = Δλ·N cos φ`, `shift = √(north² + east²)`.

## Symbols and units

Latitude and longitude in degrees, height in metres above GRS 80, epochs in decimal years, velocities in millimetres a year as the grid holds them, rates in radians a year, and the move in metres.

## Domain

- The grid covers 142°W to 40°W and 41°N to 85°N, with a value at every node; outside it the answer is `OUT_OF_DOMAIN`.
- Epochs from 1990 to 2050. The velocities are NRCan's 2013 estimate, and extrapolating far from the realization epochs is the user's choice; the answer names both epochs.
- The asset `nad83v70vg` holds the three velocity components as three files packed losslessly from PROJ-data's `ca_nrc_NAD83v70VG.tif`, digests pinned in `tools/data/nad83v70vg-assets.mjs`.

## Approximations

- **Interpolation.** The grid is read bilinearly, as PROJ does. EPSG says NRCan's own tools interpolate biquadratically; read with NGS's qterp 3 × 3 window instead, the velocities differ by up to 0.97 mm a year north, 0.62 east and 0.96 up at 200,000 random points, measured, which over the 13 years from 1997.0 to 2010.0 is about a centimetre. NRCan's exact biquadratic scheme was not confirmed, so the bilinear reading PROJ uses is the one held.
- **Linear motion.** The velocities are read once, at the starting point. Over decades the point moves centimetres, a tiny fraction of a 25 km cell, so reading them again at the end changes nothing measurable.
- **Geographic offsets against Cartesian.** EPSG adds rates of latitude and longitude; PROJ turns the east, north and up velocities into a Cartesian displacement. For displacements of centimetres the two agree within 7e-8 m horizontally and 3e-8 m vertically at 5,000 random points, measured.

## Worked example

- sourcePublisher: IOGP, EPSG Geodetic Parameter Dataset
- sourceTitle: EPSG coordinate operation method 1114, Geographic3D offset using NEU velocity grid (NTv2_Vel)
- sourceEdition: Revised 2025-08-19
- sourceLocator: The method's example: a point in Manitoba from NAD83(CSRS)v6 at 2010.0 to v3 at 1997.0, with the velocities, the rates and the result printed, and the reverse
- independent: yes
- inputs: lat 49°53'09.2927"N, lon 99°54'41.0572"W, height 373.795 m, from 2010.0 to 1997.0
- outputs: 49°53'09.2931"N 99°54'41.0588"W, 373.819 m
- tolerance: 0.00005 arcseconds and 0.0005 m, the precision printed
- verifiedBy: golden vector v001 and `core/crates/gp-geo/tests/csrs.rs` `epsgs_worked_example_from_its_printed_velocities`
- verifiedOn: 2026-12-13

The example prints velocities of −1.00, 2.46 and −1.85 mm a year north, east and up. The v7 grid as PROJ-data publishes it cannot give 2.46 at that point: no node within half a degree has an east velocity above 2.437, and the grid read there gives −0.99, 2.42 and −1.84. So the test checks the example's rates and result from its printed velocities, and the vector checks the tool's own answer against the printed result, which it matches because the gap is half a millimetre over 13 years.

## Differential tests

- `tools/vectors/gen_nad83csrs_epoch.py` builds 28 of the 29 vectors in `core/vectors/geodesy.datum.nad83csrs-epoch.jsonl` from PROJ 9.9.0 applying the same grid file by the pipeline PROJ builds for EPSG 10525 (`cart`, `deformation` with `dt` the years between, `cart` inverse): twenty places from Victoria to St. John's and Churchill to Resolute carried from 1997.0 to 2010.0, six from 2010.0 back to 2002.0, a same-epoch case and a point south of the grid, every latitude and longitude within 1e-9 degrees and every height within 0.1 mm. The other is EPSG's example.
- `core/crates/gp-geo/tests/csrs.rs` `the_grid_reads_its_own_nodes_and_stays_between_them`: the nodes around the example point read back as the file holds them, and the interpolated velocities sit inside their range.

## Invariants

- `core/crates/gp-grids/tests/grids.rs` `nad83csrs_epochs_round_trip_scale_with_time_and_stop_at_the_grid`: at six places across Canada, twice the years give twice the move; the move is the grid's horizontal speed times the years, to the factor h/R between the point's height and the ellipsoid; no place moves faster than 45 mm a year horizontally or 30 mm a year vertically (the grid's fastest is 43.6 and 27.7 at 5,000 random points); 2010.0 back to 1997.0 returns the start to a micrometre; Churchill rises 8 to 10.5 mm a year; and the grid's corners answer while a step past each edge is `OUT_OF_DOMAIN`.
