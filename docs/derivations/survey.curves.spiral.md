<!-- Derivation note (trust/correctness-program layer A). -->
# Spiral-curve-spiral transition (`survey.curves.spiral`)

## Method

A spiraled curve eases from the tangent into a circular arc and back out through two equal clothoid spirals. The spiral angle and the spiral's end point X, Y come from the clothoid series, cut at four terms each. From them the tool finds the throw p, the shift k, the long and short tangents, the total tangent, and the remaining circular arc, then stations the TS, SC, CS, and ST from the PI. With an interval it lists the deflection from the TS at the TS, each full interval station on the entry spiral, and the SC. It also returns the whole alignment in plan on the back tangent's frame: 24 steps along each spiral and the arc in steps of no more than 2°. `survey.curves.spiral-curve-spiral` runs the same code and returns only the stations and lengths.

## Equations

- θs = Ls / (2R).
- At spiral length l, θ = l² / (2R·Ls); X = l·(1 − θ²/10 + θ⁴/216 − θ⁶/9360), Y = l·(θ/3 − θ³/42 + θ⁵/1320 − θ⁷/75600). At l = Ls these give X and Y of the SC.
- p = Y − R·(1 − cos θs), k = X − R·sin θs.
- Long tangent = X − Y·cot θs; short tangent = Y / sin θs.
- Ts = (R + p)·tan(Δ/2) + k.
- Arc = R·(Δ − 2θs).
- TS = PI − Ts, SC = TS + Ls, CS = SC + arc, ST = CS + Ls.
- Deflection from the TS at l = atan2(Y(l), X(l)), zero at the TS.

## Symbols and units

Ls spiral length, R radius of the circular arc, Δ total deflection at the PI, θs spiral angle, p throw, k shift. Lengths share one unit: meters, international feet, or US survey feet. Stations are entered and shown as 12+34.56 for feet and 1+234.567 for meters. Angles are shown in DMS. In the plan, x runs along the back tangent from the TS and y toward the inside of the curve.

## Domain

The spiral length and radius must be positive. Δ must exceed 2θs and stay under 180°, so a circular arc remains. A spiral angle over 30° is refused. The interval, when given, must be positive and give at most 10,000 rows. A PI station that cannot be read, or that lies more than 10⁹ units from zero, is refused. Mixing international and US survey feet is refused with UNIT_MISMATCH.

## Approximations

X and Y come from a four-term series, not the exact Fresnel integrals. The tool states the series is good to far better than 0.001 of the unit up to 30°; the vectors below check it against numerical integration only for spiral angles up to 5.7°. Both spirals are the same length. Deflections are listed for the entry spiral only.

## Worked example

- sourcePublisher: geoprims
- sourceTitle: add-survey-suite specification
- sourceEdition: 2026
- sourceLocator: survey/alignment-curves spiral-curve-spiral scenario; the outputs are the core's own result for the example, not taken from a published table
- independent: no
- inputs: Ls 200 ft, R 1,000 ft, Δ 40°00'00", PI 50+00, interval 50 ft
- outputs: θs 5°43'46.5" (0.1 rad); X 199.800 ft, Y 6.662 ft; p 1.666 ft, k 99.967 ft; long tangent 133.403 ft, short tangent 66.730 ft; Ts 464.543 ft; arc 498.132 ft; TS 45+35.46, SC 47+35.46, CS 52+33.59, ST 54+33.59; deflections 0°00'36.4" at 45+50.00, 0°11'56.1" at 46+00.00, 0°37'35.2" at 46+50.00, 1°17'33.6" at 47+00.00, and 1°54'34.9" at the SC
- tolerance: 1e-6 ft in X, Y, p, k, and Ts
- verifiedBy: golden vector v001, the same curve without the interval
- verifiedOn: 2026-12-14

## Differential tests

- `tools/vectors/gen_survey.py` with its spiral function: integrates the clothoid's Fresnel integrals by Simpson's rule over 20,000 intervals, instead of the core's series, for four curves with spiral angles from 1.4° to 5.7°. X, Y, p, k, and Ts must agree within 1e-6 of the unit.
- `core/vectors/survey.curves.spiral.jsonl`: 6 vectors. v001 is the scenario and v002 to v004 the other three curves. v005 (Ls 200 ft on R 100 ft) and v006 (Δ 10° with θs 5.7°) are both refused because Δ does not exceed 2θs. No vector reaches the 30° refusal.

## Invariants

- `core/crates/gp-survey/tests/spiral_plan.rs` `the_layout_closes_and_meets_both_tangents`: for four curves up to Δ 120°, the plan runs TS, SC, CS, ST in order; each spiral step is Ls/24 long within 0.1% and the arc steps are equal; the ST lies the total tangent from the PI on the ahead tangent at Δ; the SC point equals the reported X and Y.
- `core/crates/gp-survey/tests/survey.rs` `named_curve_operations_match_their_general_tools`: `survey.curves.spiral-curve-spiral` gives the same stations, total tangent, arc, and spiral angle as this tool, and the arc is R·(Δ − 2θs).
