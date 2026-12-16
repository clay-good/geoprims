import json

NAV = ["navigation.geodesic.inverse", "navigation.geodesic.haversine", "navigation.geodesic.intersection",
       "navigation.geodesic.midpoint", "navigation.geodesic.spherical-inverse", "navigation.geodesic.vertex",
       "navigation.geodesic.waypoints", "navigation.rhumb.direct", "navigation.rhumb.inverse",
       "navigation.route.closest-point", "navigation.route.course-intersection", "navigation.route.cross-track",
       "navigation.route.intercept", "navigation.route.range-rings"]

entries = [
    {"date": "2026-09-23", "kind": "fixed", "tools": ["geodesy.datum.nadcon5"], "vectors": [],
     "summary": "NADCON5 (version 1.0.1) cited NOAA Technical Memorandum NOS NGS 84 as the NADCON5 report. That memo is Dru Smith's Biquadratic Interpolation (2022). The tool now cites the NADCON 5.0 report, NOAA Technical Report NOS NGS 63 (Smith and Bilich, 2017, revised 2020), and cites TM 84 separately for the interpolation between grid nodes, which the tool does use. Results are unchanged."},
    {"date": "2026-09-23", "kind": "fixed",
     "tools": ["geodesy.spcs.spcs83-forward", "geodesy.spcs.zone-lookup", "geodesy.magnetic.declination"], "vectors": [],
     "summary": "Identifiers no longer show digit grouping: the EPSG code in SPCS83 forward and zone lookup reads 32129, not 32,129, and the decimal year in magnetic declination reads 2026.71, not 2,026.71 (all version 1.0.1). SPCS83 forward in US survey feet also gave the deprecated-unit warning (LEGACY_UNIT) twice, once for easting and once for northing; every tool now gives it once per result. Values are unchanged."},
    {"date": "2026-09-23", "kind": "fixed", "tools": NAV, "vectors": [],
     "summary": "Short distances lost their meaning: a 0.859 m geodesic showed as 0.001 km. Distances in the navigation tools (version 1.0.1) still show to the meter in kilometers, but a short one now keeps three significant digits, down to the millimeter, so it shows as 0.000859 km. Differences such as the rhumb line's extra distance keep fixed decimals. Values are unchanged."},
    {"date": "2026-09-23", "kind": "fixed", "tools": ["geodesy.geoid.geoid-height", "geodesy.height.convert"], "vectors": [],
     "summary": "Where the geoid is below the ellipsoid, the sentence said the geoid was a negative height above it (\"-17.21 m above the ellipsoid\"). It now says \"17.21 m below the ellipsoid\", and a point under the ground given reads as below the ground. The height converter's second example, a drone reporting 120 m above the ellipsoid over 250 m terrain, put the drone underground; it is replaced by a drone at 180 m above the ellipsoid over 40 m terrain, 117.539 m above the ground. Both tools are version 1.0.1; values are unchanged."},
    {"date": "2026-09-23", "kind": "fixed", "tools": ["indexing.tile.from-point"], "vectors": [],
     "summary": "Tile from point (version 1.0.1) rejected a tile size given as the number 512 (\"Tile size must be a string\"). Every tool now accepts a numeric option such as 512 as a number or as text."},
]
p = 'data/changelog.json'
d = json.load(open(p))
d['entries'] = entries + d['entries']
s = json.dumps(d, indent=2, ensure_ascii=False) + '\n'
open(p, 'w').write(s)
