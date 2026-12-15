<!-- Derivation note (trust/correctness-program layer A). The promotion gate checks these sections. -->
# Stream network and Strahler order (`raster.hydrology.streams`)

## Method

A channel, on a DEM, is a cell with enough ground draining through it. That is the whole model: pick a threshold in cells or in area, and the cells whose D8 accumulation reaches it are the network. Everything else here follows from that choice, which is why the threshold is an input and not a default.

The channel cells form a graph: each one sends its water to the neighbour of steepest descent, and the pointer counts where that neighbour is also a channel cell. **Strahler order** (1957) is then read off the graph from the top down. A channel cell with no channel cell draining into it is order 1, a headwater. Where channels meet, two of the same order make the next order up, and a tributary of lower order leaves the order it joins alone. The cells are ordered in topological sweep, so every tributary is ordered before the cell it joins.

A **link** is what a reader means by "a stream": the stretch between one junction and the next. It begins at a source or a junction, follows the pointers down, and ends at the next junction or where the network leaves the window. Its length adds the cell size along a side step and √2 times it along a diagonal. Its outlet area is the accumulation at its last cell times the area of a cell: the ground draining through the bottom of that stretch.

The links come back with their cell centres as vertices, measured east and south of the grid's north-west cell. Give the north-west cell's latitude and longitude and every vertex carries a place as well, which is what makes the network drawable on a map.

## Equations

- Channel: `acc(i) ≥ threshold`, with the threshold in cells, or an area divided by the cell area.
- Strahler: `order(i) = 1` with no channel tributary; `max` of the tributaries' orders, plus 1 when two or more share that maximum.
- Link length = `Σ s` over side steps and `Σ √2·s` over diagonal steps, with s the cell size.
- Outlet area of a link = `acc(last cell) × s²`.
- A vertex of a cell: `east = (column + ½)·s`, `south = (row + ½)·s` from the north-west cell's corner.

## Symbols and units

Elevations and cell size in meters (any length unit is accepted); the threshold in cells or in square meters; lengths in meters; areas in square meters; latitudes and longitudes in degrees.

## Domain

- 2 to 300 rows and columns and at most 25,000 cells, else `LIMIT_EXCEEDED`; cell size more than zero. A full window measured through `dist/wasm` on this machine takes 9.6 ms at the 95th percentile, accumulation included.
- The threshold is required, as cells or as an area, and never both; it is at least one cell.
- The north-west corner comes as both latitude and longitude, or neither.
- When no cell reaches the threshold the network is empty, which is an answer rather than an error: `EMPTY_NETWORK` says so and the result gives the most that drains through any cell, so the reader can pick a threshold that finds something.
- An interior pit ends a channel in the middle of the grid; `PITS_PRESENT` says how many, and the fill tool comes first.

## Approximations

The threshold is the model of what a channel is, and nothing here picks it: a different threshold is a different network, as the vectors at four thresholds on the same grid show. Links are the cells themselves, so a length is a walked path of cell centres and reads longer than a smooth channel, most of all where the D8 path staircases across a slope. The window is all the tool knows, so a stream that enters from outside begins at the edge with whatever accumulation the window gives it, which is a lower bound. The placement of vertices in latitude and longitude uses fixed degree lengths (111,132 m of latitude; 111,320 m times the cosine of the grid's latitude for longitude), which is the contour tool's convention and good to a part in a thousand over a window this size.

## Worked example

- sourcePublisher: John Lindsay (WhiteboxTools), on Copernicus DEM GLO-30 (ESA and the European Commission)
- sourceTitle: WhiteboxTools ExtractStreams and StreamLinkIdentifier on a Copernicus GLO-30 crop
- sourceEdition: WhiteboxTools 2.4.0; Copernicus_DSM_COG_10_N39_00_W106_00_DEM
- sourceLocator: core/crates/gp-raster/tests/data/hydrology_streams_glo30.json, a 150 by 150 crop warped to 30 m UTM 13N cells, at a threshold of 400 cells
- independent: yes
- inputs: the 150 by 150 crop, cell size 30 m, threshold 400 cells
- outputs: 472 channel cells and 23 links, the same as ExtractStreams and StreamLinkIdentifier; highest Strahler order 3, where StrahlerStreamOrder reports 4 only at outlet cells, by the defect the differential test documents
- tolerance: exact on cells, links, and orders away from outlets
- verifiedBy: `core/crates/gp-raster/tests/hydrology_oracles.rs` `streams_match_whitebox_on_glo30`, at four thresholds on every build
- verifiedOn: 2026-12-14

Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved. The specification's own Order rule scenario is golden vectors v001 to v004 and `core/crates/gp-raster/tests/hydrology.rs` `stream_order_rule`.

## Differential tests

- `tools/vectors/gen_streams.py` builds the 20 vectors in `core/vectors/raster.hydrology.streams.jsonl` from a second implementation written in Python. Its ordering works differently from the core's: it passes over the network repeatedly, ordering whatever has all its tributaries already ordered, rather than sweeping once in topological order, so the two agree only if both are right. The cases are the spec's order rule at four thresholds, a threshold no cell reaches, a valley at three thresholds, an outward-draining cone at two, a valley with a no-data hole, six seeded random terrains, and three refusals. Six of them pin every link's order, cell count and outlet area.
- `core/crates/gp-raster/tests/hydrology_oracles.rs` `streams_match_whitebox_on_glo30` runs a 150 by 150 crop of Copernicus DEM GLO-30 (tile N39 W106, 30 m cells in UTM 13N west of Georgetown, Colorado) from `tools/vectors/gen_hydrology_oracles.py`, conditioned by the Python Priority-Flood above, through WhiteboxTools 2.4.0 ExtractStreams, StrahlerStreamOrder and StreamLinkIdentifier at thresholds of 25, 60, 150 and 400 cells. WhiteboxTools is given the D8 pointer this tool's rule chooses, so only the stream rules are compared; the flow-direction note covers ties. Across the four networks (3,027, 1,516, 817 and 472 channel cells; 566, 216, 83 and 23 links; up to fifth order) the channel cells, the links found, the links of each order and every cell's order agree, with one exception. Run 2026-12-13 on WhiteboxTools built from the source `verify/Dockerfile` pins.
- The exception is a WhiteboxTools defect. Its StrahlerStreamOrder adds one to a channel cell with no lower neighbour each time a walk from a source reaches it, so a lone first-order channel ends as second order where it leaves the window, and a fifth-order trunk as sixth. Those outlet cells (21 over the four networks) are the only place the test lets the two differ, and only with WhiteboxTools higher; 13 of them actually differ, in every one of the four networks. Links that are only such a cell are counted apart and match in number (11 over the four networks).
- The GLO-30 crop carries its attribution in the fixture: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved.

## Invariants

- `core/crates/gp-raster/tests/hydrology.rs` `stream_order_rule`: the spec's two headwaters join into a second-order link; the links' lengths add up to the network length; every link carries a positive outlet area and at least one cell; and the vertices are exactly the cells the links run through.
- `core/crates/gp-raster/tests/hydrology.rs` `stream_threshold_and_placement`: a threshold past the window's own maximum gives an empty network with `EMPTY_NETWORK` and the maximum stated; raising the threshold never adds channel cells; the threshold as an area gives the same network as the same threshold in cells; both thresholds at once, neither, and half a corner are refused; and with the north-west corner given, a vertex sits south and east of it.
