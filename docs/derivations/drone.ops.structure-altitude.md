<!-- Derivation note (trust/correctness-program layer A). -->
# Part 107 altitude near a structure (`drone.ops.structure-altitude`)

## Method

14 CFR 107.51(b) limits a small unmanned aircraft to 400 ft above ground level, unless it is flown within a 400 ft radius of a structure and no higher than 400 ft above the structure's immediate uppermost limit. The operation applies that sentence to a structure's height and the aircraft's horizontal distance from it. It shares one calculation path, and the same dated regulatory reference, with `drone.ops.part107-altitude`.

## Equations

- Within 400 ft of the structure: maximum altitude above ground = structure height + 400 ft
- Beyond 400 ft: maximum altitude above ground = 400 ft
- Maximum MSL altitude = ground elevation + maximum altitude above ground
- Maximum ellipsoid height = maximum MSL altitude + geoid height N, as entered or EGM96 at the site (the same grid and cubic interpolation as `geodesy.geoid.geoid-height`)

## Symbols and units

Structure height above the ground at its base; horizontal distance from the structure; ground elevation above mean sea level; geoid height N (ellipsoid minus MSL), or the site's latitude and longitude for EGM96. Lengths in feet or meters; the limit is reported in feet.

## Domain

A structure height and distance of zero or more. Exactly 400 ft from the structure counts as within the radius.

## Approximations

None in the arithmetic. The ground under the aircraft is taken to be at the entered elevation, and the rule is read as written; airspace authorizations and waivers can set other limits.

## Worked example

- sourcePublisher: Federal Aviation Administration (eCFR), and GeographicLib (C. F. F. Karney)
- sourceTitle: 14 CFR Part 107, § 107.51 Operating limitations for small unmanned aircraft; GeoidEval with the egm96-15 grid
- sourceEdition: eCFR, section last amended 2016-12-30, read 2026-09-23; GeographicLib 2.7 GeoidEval, egm96-15 (2009-08-29)
- sourceLocator: § 107.51(b): "cannot be higher than 400 feet above ground level" unless within a 400-foot radius of a structure; GeoidEval output at 39.7392° N, 104.9903° W
- independent: yes
- inputs: a 300 ft mast 1,000 ft away, ground at 5,280 ft MSL in Denver (39.7392, −104.9903)
- outputs: beyond the radius, the 400 ft the regulation prints; 5,680 ft MSL; with GeoidEval's N = −16.9928 m, 5,624.25 ft above the ellipsoid
- tolerance: 0.5 ft on the AGL and MSL limits (the rule prints whole feet); 0.0002 ft on the HAE limit (GeoidEval prints N to 0.1 mm)
- verifiedBy: the `denver-hae` example, run by the core on every build, and the `hae_from_the_site_geoid` test, which checks the same site's HAE limit against GeoidEval's N
- verifiedOn: 2026-12-14

The regulation prints no worked structure case, and the FAA guidance checked for the general tool has none with numbers (see `drone.ops.part107-altitude`). Inside the radius, the vectors apply the two printed conditions in Python; the 1,150 ft tower at 250 ft (1,550 ft above ground) is this note's own arithmetic on the rule.

## Differential tests

- `tools/vectors/gen_drone.py`: 16 random structures in feet and meters, with and without a ground elevation, by a separate Python statement of the rule (`structure_altitude_vectors`).
- `tools/vectors/gen_drone_heights.py`: HAE limits at five sites with N from GeographicLib GeoidEval, an entered N, and a site with only a longitude (v023 to v029).
- `core/vectors/drone.ops.structure-altitude.jsonl`: those vectors, the 400 ft and 401 ft edge, and two refusal cases.
- The integration suite requires the whole result to equal `drone.ops.part107-altitude` for the same inputs.

## Invariants

- `core/crates/gp-drone/tests/power_ops.rs` `structure_altitude_invariants`: over 6 heights × 7 distances × 3 ground elevations, the whole result equals the general tool's; the limit is never below 400 ft above ground, rises foot for foot with the structure's height inside the radius, and ignores it outside; the MSL limit is the AGL limit plus the ground elevation; one value alone is refused.
- `core/crates/gp-drone/tests/power_ops.rs` `hae_from_the_site_geoid`: the HAE limit adds GeoidEval's N at a Denver site, and an entered N takes its place.
- `core/crates/gp-drone/tests/drone.rs` `focused_mission_and_ops_operations_match_their_general_tools`: parity with the general tool on the primary example and the radius edge.
