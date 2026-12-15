<!-- Derivation note (trust/correctness-program layer A). -->
# Check waypoints against a geofence (`drone.mission.geofence-check`)

## Method

A geofence a fixed distance around an area is the set of points within that geodesic distance of it. A waypoint is outside the fence when its distance to the area is more than the fence distance, and past a warning fence when it is more than the warning distance. The operation measures each waypoint's geodesic distance to the area and sorts it. It shares one calculation path with `drone.mission.geofence`, which also returns the fence's outline.

## Equations

- d_i = geodesic distance from waypoint i to the nearest point of the area (0 inside it)
- Outside the geofence when d_i > D, by d_i − D
- Past the warning fence when W < d_i ≤ D, by d_i − W

## Symbols and units

D fence distance and W warning distance, in meters or feet, with 0 < W < D. Waypoints and area corners in latitude and longitude on WGS 84.

## Domain

An area of three or more distinct corners (or a line or a point, by the shape setting), a positive fence distance, and at least one waypoint.

## Approximations

Distances are geodesic on the WGS 84 ellipsoid. Only waypoints are tested, not the legs between them.

## Worked example

- sourcePublisher: GEOS (through Shapely) and PROJ (through pyproj)
- sourceTitle: Shapely 2.0.7 with GEOS 3.11.4, on an azimuthal equidistant plane from PROJ 9.3.0
- sourceEdition: run 2026-10-10 for `drone.mission.geofence`
- sourceLocator: tools/vectors/gen_geofence.py: ten irregular and concave fields at latitudes from 55° S to 69° N, each projected at its own centroid, with seven waypoints apiece measured to the field by GEOS
- independent: yes
- inputs: for example a five-sided field near 40.44° N, 80° W with a 50 m fence, and a notched field near London with a 30 m fence and a 20 m warning line
- outputs: how many waypoints are outside, which are flagged, in order, and how far each is past its line, as GEOS measures it on the plane
- tolerance: 2 mm in each distance; exact in the counts and the order
- verifiedBy: golden vectors v023 through v032, the geofence tool's GEOS cases run through this operation on every build
- verifiedOn: 2026-12-14

The add-drone-suite field (a 40 m fence around a field at 41° N, with a waypoint 66.6 m due north of its corner flagged 26.6 m out) is v001, checked by meridian-arc arithmetic.

## Differential tests

- `tools/vectors/gen_geofence.py`: GEOS on a PROJ azimuthal equidistant plane, the geofence tool's ten irregular fields, copied unchanged into this operation's file as v023 to v032.
- `tools/vectors/gen_drone.py`: 19 random fields at six latitudes with waypoints set a known distance due north of a corner along its meridian, from the ellipsoid's meridional radius in Python; counts are exact and distances agree within 1 mm (`geofence_check_vectors`).
- `core/vectors/drone.mission.geofence-check.jsonl`: those vectors and two refusal cases.

## Invariants

- `core/crates/gp-drone/tests/mission.rs` `geofence_check_invariants`: on every vector input, the counts and flagged list equal `drone.mission.geofence`'s; a waypoint at an area corner is never flagged; widening the fence never adds an outside waypoint and never makes one farther out; and outside plus warning counts never exceed the waypoints checked.
