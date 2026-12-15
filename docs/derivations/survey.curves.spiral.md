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

X and Y come from a four-term series, not the exact Fresnel integrals. The series' truncation grows with the eighth power of the spiral angle. Against numerical integration it is under 1e-6 of the unit up to 20° (2e-7 ft at 20° on a 600 ft spiral), 1.5e-6 ft at 25° on 800 ft, and 8.2e-6 ft at 30° on 1,000 ft, far inside the 0.001 of the unit the tool states. Both spirals are the same length. Deflections are listed for the entry spiral only.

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

- `tools/vectors/gen_survey.py` with its spiral function: integrates the clothoid's Fresnel integrals by Simpson's rule over 20,000 intervals, instead of the core's series, for nine curves with spiral angles from 1.4° to 29.998°. X, Y, p, k, and Ts must agree within 1e-6 of the unit up to 20°, and within 2e-5 of the unit at 25° and 30°, where the series' own truncation is measured above.
- `core/vectors/survey.curves.spiral.jsonl`: 13 vectors. v001 is the scenario and v002 to v004 the other three curves. v005 (Ls 200 ft on R 100 ft) and v006 (Δ 10° with θs 5.7°) are both refused because Δ does not exceed 2θs. v007 to v011 (added 2026-12-14) carry the spiral angle to 10°, 15°, 20°, 25°, and 29.998°. v012 (θs 30.01°) and v013 (θs 31.8°) leave room for the arc and are refused at the spiral length for the 30° limit.

## Invariants

- `core/crates/gp-survey/tests/spiral_plan.rs` `the_layout_closes_and_meets_both_tangents`: for four curves up to Δ 120°, the plan runs TS, SC, CS, ST in order; each spiral step is Ls/24 long within 0.1% and the arc steps are equal; the ST lies the total tangent from the PI on the ahead tangent at Δ; the SC point equals the reported X and Y.
- `core/crates/gp-survey/tests/hardening.rs` `spirals_refuse_angles_over_thirty_degrees`: both spiral tools accept θs 29.998° and refuse 30.01° at the spiral length, naming the 30° limit.
- `core/crates/gp-survey/tests/survey.rs` `named_curve_operations_match_their_general_tools`: `survey.curves.spiral-curve-spiral` gives the same stations, total tangent, arc, and spiral angle as this tool, and the arc is R·(Δ − 2θs).
