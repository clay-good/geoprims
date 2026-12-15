<!-- Derivation note (trust/correctness-program layer A). -->
# Deed parser (metes and bounds) (`survey.land.deed-parse`)

## Method

A metes-and-bounds description is a point of beginning followed by calls, each starting with "thence". The tool splits the text into those calls and reads each one for a bearing and a distance, or for curve data, and for a monument. It returns a table for the user to confirm and edit before anything is plotted. Nothing is computed from the calls here.

## Equations

The parser applies these rules:

- The text is cut at every "thence", in any case. The text before the first is the point of beginning. Empty calls and calls starting "to the point of beginning" or "to the place of beginning" are dropped.
- A call containing "curve" or "arc " is a curve. It reads left or right; tangent or non-tangent; the length after "radius"; the length after "arc"; the angle after "delta" or "angle"; and the bearing and length after "chord".
- Any other call is a line. Its bearing is the first of: "due north", "due east", "due south", or "due west"; a compact form like N45-30-15E; or N or S (or North, South), angle words, then E or W (or East, West) within ten words. Degrees, minutes, and seconds may be written as symbols or words. Its distance is the first run of number-and-unit pairs after the bearing.
- Lengths are converted to US survey feet: chain 66, link 0.66, rod (pole, perch) 16.5, furlong 660, foot 1, inch 1/12, meter 3937/1200. Varas and arpents need a jurisdiction: Texas vara 33⅓ in, California or Florida vara 33.372 in, Louisiana arpent 191.994 ft, Missouri arpent 192.5 ft.
- A monument is the text after the last " to " when it names a pin, pipe, rod, rebar, stake, stone, monument, nail, hub, post, corner, tree, or mark. It is kept as text.
- Bearings are written back to whole seconds and distances to 10⁻⁶ ftUS.

## Symbols and units

Distances, radii, arc lengths, and chords in US survey feet; bearings as quadrant bearings; delta as an angle in DMS.

## Domain

Up to 20,000 characters. The input is refused if it has no "thence". A call using varas or arpents with no jurisdiction, or with a jurisdiction that does not define that unit, is refused. A line call with no bearing or no distance is kept as kind non-metric with `NON_METRIC_CALL`. A curve with neither a chord bearing and chord nor a tangent curve with radius, delta or arc, and a turn direction is flagged `CURVE_CALL_INCOMPLETE`.

## Approximations

This is a reader, not an interpreter. Feet are taken as US survey feet. Azimuths and odd wording are not read as bearings, and only the first bearing and distance in a line call are used. Calls to a creek, an adjoiner, or a monument without a bearing and distance cannot be plotted. Which call controls when calls conflict is a legal question, not part of the parse.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: survey.land.deed-parse primary example
- sourceEdition: 2026
- sourceLocator: the tool's primary example, a constructed four-call lot using the call forms in Brown's Boundary Control, chapter 5; the outputs are the core's own result for the example
- independent: no
- inputs: Beginning at an iron pin at the northeast corner of Lot 7; thence S 00°15'00" E 150.00 feet to an iron pin; thence South 89 degrees 45 minutes West 100.00 feet; thence N 0-15-00 W 150.00 feet; thence along the centerline of Mill Creek to the point of beginning.
- outputs: 4 calls; S 0°15'00" E 150 ftUS to monument "an iron pin"; S 89°45'00" W 100 ftUS; N 0°15'00" W 150 ftUS; a non-metric call along Mill Creek with `NON_METRIC_CALL`; point of beginning "Beginning at an iron pin at the northeast corner of Lot 7"
- tolerance: exact text
- verifiedBy: no golden vector holds this example; the `catalog_examples_vectors` test requires it to run, and the `parse_and_confirm` integration test checks the same first three calls and the Mill Creek call in a longer deed
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the deed_parse function writes five deeds parsed by hand from the call forms in Brown's Boundary Control, chapter 5, and checks the call count and the first call's bearing: symbol and dash bearings, word bearings with chains and links and "due south", a compact dash bearing with a natural-boundary call, three short calls, and a call ending at a monument.
- `core/vectors/survey.land.deed-parse.jsonl`: those five vectors (v001 to v005).

## Invariants

- `core/crates/gp-survey/tests/land.rs` `parse_and_confirm`: a seven-call deed gives seven rows with the expected bearings, distances (3 chains 2 links is 199.32 ftUS), monument, a complete non-tangent curve by chord, "due north", a non-metric call with its warning, the point of beginning, and the notice.
- `core/crates/gp-survey/tests/land.rs` `incomplete_curve_flagged`: a curve with only a turn and a length is flagged `CURVE_CALL_INCOMPLETE` with its warning.
