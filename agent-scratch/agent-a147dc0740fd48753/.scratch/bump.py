import glob
import re

TOOLS = """geodesy.datum.nadcon5 geodesy.geoid.geoid-height geodesy.height.convert
geodesy.magnetic.declination geodesy.spcs.spcs83-forward geodesy.spcs.zone-lookup
indexing.tile.from-point
navigation.geodesic.haversine navigation.geodesic.intersection navigation.geodesic.inverse
navigation.geodesic.midpoint navigation.geodesic.spherical-inverse navigation.geodesic.vertex
navigation.geodesic.waypoints navigation.rhumb.direct navigation.rhumb.inverse
navigation.route.closest-point navigation.route.course-intersection navigation.route.cross-track
navigation.route.intercept navigation.route.range-rings""".split()

files = glob.glob('core/crates/*/src/**/*.rs', recursive=True)
for tool in TOOLS:
    hits = 0
    for f in files:
        s = open(f).read()
        pat = f'\n    id: "{tool}",\n'
        n = s.count(pat)
        if not n:
            continue
        assert n == 1, (tool, f)
        i = s.index(pat)
        # The ToolDef body runs to the next "};" at column 0.
        end = s.index('\n};', i)
        body = s[i:end]
        m = re.search(r'\n    version: "(\d+)\.(\d+)\.(\d+)",', body)
        if m:
            new = f'\n    version: "{m[1]}.{m[2]}.{int(m[3]) + 1}",'
            body = body.replace(m[0], new)
        else:
            body = body.replace(pat, pat + '    version: "1.0.1",\n', 1)
        s = s[:i] + body + s[end:]
        open(f, 'w').write(s)
        hits += 1
    assert hits == 1, (tool, hits)
    print('bumped', tool)
