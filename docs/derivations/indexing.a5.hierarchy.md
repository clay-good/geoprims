<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# A5 parent and children (`indexing.a5.hierarchy`)

## Method

A5 1.0.0 stores the resolution marker and Hilbert path in the 64-bit index. Moving to a parent removes the final subdivision bits; moving to immediate children appends every valid next subdivision. Resolution 0 has five resolution 1 children, while later cells have four.

## Equations

From resolution 2 onward, one level multiplies the logical cell count by 4. The hierarchy is logical rather than a geometric partition: child pentagons overlap their parent but do not exactly tile its boundary.

## Symbols and units

Cell, parent, and children are 16-digit hexadecimal A5 indexes; resolution is an integer from 0 to 30.

## Domain

Bounded cells at resolutions 0–29. Resolution 30 has no finer children and is refused with a named input error.

## Approximations

None in the index operations. The hierarchy describes index locality, not exact polygon containment.

## Worked example

- sourcePublisher: A5 project
- sourceTitle: A5 hierarchy API
- sourceEdition: a5-js 1.0.0
- sourceLocator: cellToParent and cellToChildren for 0x6397248000000000, in a5-js, the A5 project's TypeScript implementation and the reference the format is defined by, a separate code base from the a5-rs port the core runs
- independent: yes
- inputs: cell 6397248000000000
- outputs: parent 6397260000000000 and four immediate children
- tolerance: exact indexes
- verifiedBy: golden vectors and the a5-js differential fixture, run by the core on every build
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_a5_vectors.mjs`: golden vectors for the three A5 tools from a5-js 1.0.0, never from the core; the five published under 0.10.1 are kept and superseded where 1.0 moved them.
- `core/crates/gp-indexing/tests/a5_parity.rs`: parent and every immediate child match a5-js 1.0.0 exactly for 120 cases spanning all resolutions where children exist.

## Invariants

- `core/crates/gp-indexing/tests/a5_invariants.rs` `a5_invariants`: resolution 0 cells have five children and later cells four, each child is exactly one resolution finer, and every child's parent is the input cell.
