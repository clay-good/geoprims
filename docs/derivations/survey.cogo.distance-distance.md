<!-- Derivation note (trust/correctness-program layer A). -->
# Distance-distance intersection (`survey.cogo.distance-distance`)

## Method

The operation runs the circle-circle branch of the shared `survey.cogo.intersection` engine. Each known point is the center of a circle with the entered distance as its radius. The baseline locates the common chord, and the perpendicular half-chord gives the point on each side. Results are labeled left and right of the directed baseline from the first point to the second.

## Equations

For center separation d and radii r1 and r2, the chord foot is x = (r1² − r2² + d²)/(2d) from the first center. The half-chord is h = √(r1² − x²). Adding and subtracting h along the baseline's left normal gives the 2 solutions; h = 0 gives one tangent point.

## Symbols and units

The centers, d, x, h, r1, and r2 use one common linear unit. Left and right are viewed while facing from the first known point toward the second.

## Domain

The centers must be distinct plane coordinates, and both distances must be positive. The circles must touch or overlap without one lying wholly inside the other. International feet and US survey feet cannot be mixed.

## Approximations

None on the plane. Near-tangent circles magnify distance errors. Two intersections are geometrically valid, so field evidence must resolve the left-right ambiguity.

## Worked example

- sourcePublisher: Wiley
- sourceTitle: Adjustment Computations: Spatial Data Analysis (Ghilani and Wolf)
- sourceEdition: 4th edition, 2006
- sourceLocator: Example 14.2, step 1, pages 240 and 241, read in the book: the starting coordinates of U from two measured distances, by the cosine law
- independent: yes
- inputs: A (x 865.40, y 4,527.15 ft) at 6,049.00 ft; B (x 2,432.55, y 2,047.25 ft) at 4,736.83 ft
- outputs: U at x 6,861.325, y 3,727.596 ft, left of the baseline from A to B. The core gives 6,861.323, 3,727.585 ft. The book rounds the azimuth AU to 97°35'44" before computing U, and one second at 6,049 ft is 0.03 ft, so its point sits 0.011 ft from the exact intersection
- tolerance: 0.015 ft
- verifiedBy: golden vector v024
- verifiedOn: 2026-12-14

The primary example on the page, tangent circles on a 100 ft baseline (one point at easting 60 ft), is golden vector v001.

## Differential tests

- `core/vectors/survey.cogo.distance-distance.jsonl` contains 20 successful circle-circle cases evaluated independently in Python, plus separated-center, coincident-center, and mixed-foot refusal cases.

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `named_intersections_match_the_general_tool` requires exact parity with the circle-circle branch of `survey.cogo.intersection`.
- `core/crates/gp-survey/tests/survey.rs` `intersection_invariants` proves by inverse calculation that every answer is at both entered distances.
