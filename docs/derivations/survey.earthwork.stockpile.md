<!-- Derivation note (trust/correctness-program layer A). -->
# Stockpile volume (TIN) (`survey.earthwork.stockpile`)

## Method

A shot stockpile has a toe outline and points on its surface. The tool fits a floor plane to the toe points by least squares, triangulates the toe and surface points together with a Delaunay triangulation (Bowyer–Watson), and keeps the triangles whose centroid falls inside the toe outline. Each kept triangle is a prism standing on the floor plane, and its volume is its plan area times the mean height of its three corners above the plane. The volume is the sum over the kept triangles.

## Equations

- Floor plane z = a + b × x + c × y, fitted by least squares to the toe points.
- Height of a point above the floor h = z − (a + b × x + c × y).
- Triangle plan area Aₜ = |(x₂ − x₁)(y₃ − y₁) − (x₃ − x₁)(y₂ − y₁)| ÷ 2.
- Volume V = Σ Aₜ × (h₁ + h₂ + h₃) ÷ 3, over triangles whose centroid is inside the outline.
- Base area = Σ Aₜ over the same triangles.
- Highest point above the base = the largest h among the surface shots.

## Symbols and units

x easting, y northing, z elevation. All coordinates share one length unit. The volume and base area are reported in cubic and square feet when that unit is the international foot, in cubic and square US survey feet when it is the US survey foot, and in cubic and square meters otherwise; the volume is also given in cubic yards.

## Domain

At least 3 toe points (up to 10,000) and at least 1 surface shot (up to 20,000). Toe points on one line fix no floor plane and are refused. Two points at the same easting and northing (within 10⁻⁹) are refused. The input is refused if no triangle falls inside the outline. Mixing international and US survey feet is refused with `UNIT_MISMATCH`.

## Approximations

The floor is one flat plane through the toe, so a pile in a hollow or on a mound gets the wrong floor. The surface is planar between shots, and missed ridges and breaks change the answer. Triangles outside the outline are dropped. Density and moisture are not part of the result.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: survey.earthwork.stockpile primary example
- sourceEdition: 2026
- sourceLocator: the tool's primary example, a square pyramid whose volume is base area × height ÷ 3; the outputs are the core's own result for the example
- independent: no
- inputs: toe at (0, 0), (50, 0), (50, 50), (0, 50) ft, all at elevation 100 ft; one surface shot at (25, 25) ft, elevation 110 ft
- outputs: volume 8,333.33 ft³; 308.64 yd³; base area 2,500 ft²; 4 triangles; highest point 10 ft above the base
- tolerance: 1e-9 ft³
- verifiedBy: golden vector v001
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py`: the stockpile function uses a closed form instead of a TIN. A single interior apex over a convex toe forces a fan of triangles, so the volume is exactly the toe area (shoelace formula) times the apex height above the toe plane, divided by 3. It writes four such piles: a centered and an off-center apex on a square, a triangle, and a sloped planar toe. It adds two refusals: a toe on one line and a surface shot on a toe corner.
- `core/vectors/survey.earthwork.stockpile.jsonl`: those six vectors (v001 to v006).

## Invariants

- `core/crates/gp-survey/tests/survey.rs` `tin_stockpile_approaches_an_analytic_cone`: a cone of radius 30 and height 12, shot with a 24-sided toe and over 500 surface points, comes within 1% of the cone volume on the toe polygon's area; the TIN has more than 900 triangles, and the preview lists every triangle with vertex indexes in range.
