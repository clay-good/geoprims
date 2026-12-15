<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# A5 cell from latitude and longitude (`indexing.a5.lon-lat-to-cell`)

## Method

A5 1.0.0 converts longitude and latitude to its authalic sphere, selects a dodecahedron face and quintant, projects into the face, and encodes the pentagonal cell through its Hilbert subdivision. The Rust core pins `a5` 1.0.0, the same release as the `a5-js` reference.

## Equations

The tool delegates the DSEA projection, pentagonal containment search, Hilbert encoding, center, and equal-area calculation to A5 1.0.0. Cell area is the authalic surface area divided by `12` at resolution 0 and by `60 × 4^(r − 1)` at resolutions 1–30.

## Symbols and units

`lat`, `lon`: degrees; `r`: requested resolution 0–30; cell: 64-bit hexadecimal A5 index; area: square kilometers.

## Domain

Every finite longitude and latitude on Earth and all 31 A5 resolutions. At resolution 30, cells in quintants 42–59 fall back to resolution 29 as A5 1.0.0 specifies.

## Approximations

A5 uses an authalic sphere. The cell index and equal area follow that model rather than an ellipsoidal cadastral surface.

## Worked example

- sourcePublisher: A5 project
- sourceTitle: A5 index encoding example
- sourceEdition: a5-js 1.0.0
- sourceLocator: lonLatToCell([-0.1276, 51.5074], 10), in a5-js, the A5 project's TypeScript implementation and the reference the format is defined by, a separate code base from the a5-rs port the core runs
- independent: yes
- inputs: longitude -0.1276°, latitude 51.5074°, resolution 10
- outputs: 6397248000000000 (63611a8000000000 under 0.10.1), golden vector v027
- tolerance: exact index
- verifiedBy: golden vectors and the a5-js differential fixture, run by the core on every build
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_a5_vectors.mjs`: golden vectors for the three A5 tools from a5-js 1.0.0, never from the core; the five published under 0.10.1 are kept and superseded where 1.0 moved them.
- `core/crates/gp-indexing/tests/a5_parity.rs`: 120 fixed and seeded points across resolutions 0–30, the antimeridian, and both poles against a5-js 1.0.0; every index is identical and centers agree within 1e-10°.

## Invariants

- `core/crates/gp-indexing/tests/a5_invariants.rs` `a5_invariants`: over 63 points at every resolution, each center indexes back to its cell, the boundary tool reads the same center and area, every cell at one resolution has the same area, a quarter of the one above from resolution 2 on, and a requested resolution 30 returns 30 or falls back to 29.
