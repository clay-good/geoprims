<!-- Derivation note (trust/correctness-program layer A). -->
# Swell, shrink, and truck loads (`survey.earthwork.shrink-swell`)

## Method

Soil in place (bank measure) takes up more room once it is dug (loose measure), and less once it is placed and compacted. The tool scales the bank volume by the swell and shrink percents you enter, and divides the loose volume by one truck's loose capacity to count loads, rounding up to a whole truck. It shares its loose volume and load count with `survey.earthwork.haul-loads`.

## Equations

- Loose volume = B × (1 + swell ÷ 100).
- Compacted volume = B × (1 − shrink ÷ 100).
- Loads = ⌈(loose ÷ capacity) × (1 − 10⁻¹²)⌉. The small factor keeps an exact multiple, like 1,200 ÷ 12, from rounding up to an extra truck.

## Symbols and units

B bank volume, swell and shrink in percent, capacity the loose volume one truck carries. Volumes in any volume unit; the example uses cubic yards.

## Domain

Swell is 0 to 200% and shrink 0 to 90%. The bank volume cannot be negative. The truck capacity, when given, must be positive. The compacted volume is returned only when a shrink is given, and the load count only when a truck capacity is given.

## Approximations

The factors are the user's, and both apply to the same bank volume. Real swell and shrink vary with soil, moisture, and compaction effort. Loads count volume only; a heavy load may reach the weight limit first.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/earthwork-and-grade, requirement "Shrink and swell"; the outputs are the core's own result for the tool's primary example, and they agree with the scenario's 1,250 loose yd³ and 105 loads
- independent: no
- inputs: bank volume 1,000 yd³, swell 25%, truck capacity 12 yd³
- outputs: loose volume 1,250 yd³; 105 loads
- tolerance: 1e-9 yd³
- verifiedBy: golden vector v001 and the `earthwork_scenarios` integration test
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the swell function evaluates the same equations in Python with math.ceil and asserts each load count against a hand value. It writes the spec scenario and four more cases, three with a shrink, including an exact multiple (960 yd³ at 25% in 12 yd³ trucks is 100 loads).
- `core/vectors/survey.earthwork.shrink-swell.jsonl`: those five vectors (v001 to v005).

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `earthwork_scenarios`: 1,000 bank yd³ at 25% in 12 yd³ trucks is 105 loads, and 960 bank yd³ is exactly 100 loads, not 101.
- `core/crates/gp-survey/tests/survey.rs` `named_earthwork_operations_match_their_general_tools`: `survey.earthwork.haul-loads` returns the same loads and loose volume as this tool for the same input.
