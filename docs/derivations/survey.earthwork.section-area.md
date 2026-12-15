<!-- Derivation note (trust/correctness-program layer A). -->
# Cross-section cut and fill areas (`survey.earthwork.section-area`)

## Method

At one station, the existing ground and the design template are each a line of offset and elevation pairs, straight between points. Over the span of offsets that both lines cover, the tool takes the difference ground minus template and integrates it interval by interval, breaking at every point of either line. Where the difference changes sign inside an interval, the interval is split at the crossing into two triangles. Positive area is cut and negative area is fill. The crossings, and any break where the two lines meet exactly, are listed as grade points.

## Equations

- d(x) = g(x) − t(x), with g and t the ground and template interpolated linearly in offset.
- Span: from max(first ground offset, first template offset) to min(last ground offset, last template offset).
- Break offsets: every point of either line inside the span, plus its two ends.
- Interval [x₀, x₁] without a sign change: area = (d₀ + d₁)·(x₁ − x₀) / 2, added to cut if positive and to fill if negative.
- Interval with a sign change: crossing x_z = x₀ + (x₁ − x₀)·d₀ / (d₀ − d₁); areas d₀·(x_z − x₀) / 2 and d₁·(x₁ − x_z) / 2, each added to cut or fill by its sign.
- Grade points: each x_z, and each break offset where d = 0.

## Symbols and units

Offsets are from the centerline, left negative. Offsets and elevations share one length unit. Areas come back in square feet for international feet, square US survey feet for US survey feet, and square meters otherwise. The left and right limits of the span are also returned.

## Domain

Each line has 2 to 2,000 points, listed left to right with each offset greater than the last. The two lines must overlap across the section. Mixing international and US survey feet is refused with UNIT_MISMATCH.

## Approximations

Exact for the two lines as entered, subject to floating-point evaluation. Area outside the span both lines cover is not counted. The tool does not find catch points.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/earthwork-and-grade mixed-section scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: ground (−40 ft, 106 ft) to (40 ft, 96 ft); template (−40 ft, 100 ft) to (40 ft, 100 ft)
- outputs: cut 144 ft², fill 64 ft²; one grade point at offset 8 ft; span −40 to 40 ft. By hand: d runs from +6 to −4 ft and crosses zero at 8 ft, so cut = 6 × 48 / 2 = 144 and fill = 4 × 32 / 2 = 64
- tolerance: 1e-6 relative in the areas
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its section_area function: integrates the difference numerically with the midpoint rule over 400,000 steps, a different method from the tool's exact splitting, held to 1e-6.
- `core/vectors/survey.earthwork.section-area.jsonl`: 6 vectors. v001 is the scenario, v002 to v004 run three grounds (all cut, mixed, all fill) against a template with side slopes of 1 vertical on 2 horizontal, v005 has identical lines and no area, and v006 has lines that do not overlap and is refused.

## Invariants

No dedicated invariant test exists yet. The vectors cover all-cut, all-fill, and mixed sections, the grade point of a mixed section, and zero area for identical lines.
