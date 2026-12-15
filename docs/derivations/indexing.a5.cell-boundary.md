<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# A5 cell boundary (`indexing.a5.cell-boundary`)

## Method

A5 1.0.0 decodes the 64-bit index, reconstructs its pentagon on the dodecahedron face, splits each face edge before projection, and maps the vertices back through the inverse equal-area and authalic projections. The ring is counterclockwise and closed.

## Equations

Automatic edge segmentation uses `max(1, 2^(6 − r))` segments per edge. Area is the authalic Earth area divided by the number of cells at resolution `r`; it is not estimated from the segmented ring.

## Symbols and units

Cell: 16-digit hexadecimal A5 index; boundary longitude and latitude: degrees; area: square kilometers.

## Domain

Every bounded A5 cell at resolutions 0–30. The abstract world cell `0` is deliberately rejected because it has no boundary.

## Approximations

The returned polyline samples curved spherical edges. Low-resolution cells receive more samples; the exact equal-area value comes from A5 itself.

## Worked example

- sourcePublisher: A5 project
- sourceTitle: A5 index encoding example
- sourceEdition: a5-js 1.0.0
- sourceLocator: cellToBoundary(0x6397248000000000), in a5-js, the A5 project's TypeScript implementation and the reference the format is defined by, a separate code base from the a5-rs port the core runs
- independent: yes
- inputs: cell 6397248000000000
- outputs: 6-point closed boundary centered near 51.51184292° N, 0.15971840° W
- tolerance: 1e-9° per vertex
- verifiedBy: golden vectors and the a5-js differential fixture, run by the core on every build
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_a5_vectors.mjs`: golden vectors for the three A5 tools from a5-js 1.0.0, never from the core; the five published under 0.10.1 are kept and superseded where 1.0 moved them.
- `core/crates/gp-indexing/tests/a5_parity.rs`: every vertex of 120 boundaries matches a5-js 1.0.0 within 1e-9°, including low-resolution densification, poles, and the antimeridian.

## Invariants

- `core/crates/gp-indexing/tests/a5_invariants.rs` `a5_invariants`: every ring is closed and has at least six points, the center and area match the indexing tool's, and the area is positive and the same for every cell at a resolution.
