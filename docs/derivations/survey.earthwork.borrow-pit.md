<!-- Derivation note (trust/correctness-program layer A). -->
# Grid (borrow-pit) volume (`survey.earthwork.borrow-pit`)

## Method

A site shot on a square grid gives a depth of cut or fill at each node: existing elevation less the finished grade, or less a matching grid of proposed elevations. The net volume comes from corner weights: each node's depth counts once for every cell that shares it. Cut and fill come cell by cell from the four-point method: a cell all in cut or all in fill is its area times its mean depth, and a cell with both is split in proportion to the depths on each side. The balance line is found where the depth changes sign along each grid edge, by linear interpolation. `survey.earthwork.four-point-average` runs the same code and leads with cut and fill.

## Equations

- Depth at node (i, j): h = existing − finished grade, or existing − proposed. Positive is cut.
- Net V = (a² / 4)·Σ w·h, with w = 1 at the four corners, 2 on the other edge nodes, and 4 inside.
- For a cell with corner depths h₁ to h₄, let P = Σ of the positive depths and F = Σ of the absolute negative depths.
  - F = 0: cut += a²·P / 4.
  - P = 0: fill += a²·F / 4.
  - Both: cut += a²·P² / (4(P + F)), fill += a²·F² / (4(P + F)).
- Balance point on an edge from depth h to depth h′ of opposite sign: at fraction t = h / (h − h′) of the edge from the first node.
- Net cubic yards = net volume in yd³.

## Symbols and units

a cell size, h depth. Grid elevations are plain numbers in the cell size's unit. International feet give volumes in cubic feet and US survey feet in cubic US survey feet, converted exactly through cubic meters; meters give cubic meters. The net is also given in cubic yards. Balance points are given as x east from the first column and y south from the first row, in the cell size's unit. Rows run north to south and values west to east.

## Domain

At least 2 and at most 500 rows, each with at least 2 values and all the same length. Every value must be a number. The cell size must be positive. Give one finished grade or a proposed grid, not both and not neither; a proposed grid must match the existing one's shape. Mixing international and US survey feet between the cell size and the finished grade is refused with UNIT_MISMATCH.

## Approximations

The ground and the design are taken as straight between grid nodes, so breaks inside a cell are missed. The four-point split of a transition cell is the textbook approximation, not an exact surface intersection. In every cell, the split cut less the split fill equals the cell's mean depth times its area, so cut − fill equals the corner-weights net up to rounding. Volumes are bank measure.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/earthwork-and-grade corner-weights scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: existing rows 102.0, 101.5, 101.0 / 101.2, 100.6, 100.2 / 100.4, 99.8, 99.2; cell size 25 ft; finished grade 100 ft
- outputs: net 1,625 ft³ (60.19 yd³); cut 1,714.41 ft³; fill 89.41 ft³; balance points at (x 25, y 43.75), (x 50, y 30), and (x 16.667, y 50) ft
- tolerance: 1e-11 relative
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its borrow_pit function: a separate Python evaluation of the corner weights and the four-point split for four grids, one proposed grid, and one refusal.
- `core/vectors/survey.earthwork.borrow-pit.jsonl`: 6 vectors. v001 is the scenario, v002 is all cut, v003 is a 3 × 4 grid with both cut and fill, v004 is all fill, v005 uses a proposed grid instead of a grade (net only), and v006 has rows of unequal length and is refused.

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `named_earthwork_operations_match_their_general_tools`: `survey.earthwork.four-point-average` gives the same cut, fill, and balance points as this tool; its net is cut − fill; and that net matches this tool's corner-weights net within 1e-6.
