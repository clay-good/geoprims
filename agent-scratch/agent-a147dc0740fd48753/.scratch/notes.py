def sub(p, a, b):
    s = open(p).read()
    assert s.count(a) == 1, (p, a)
    open(p, 'w').write(s.replace(a, b))


d = 'docs/derivations/'
sub(d + 'geodesy.datum.nadcon5.md',
    '`core/vectors/geodesy.datum.nadcon5.jsonl`: 35 vectors, of which v001 is this worked example and one pins the refusal outside every grid',
    '`core/vectors/geodesy.datum.nadcon5.jsonl`: 36 vectors, of which v001 is this worked example, one pins the refusal outside every grid, and v036 pins the two citations')
sub(d + 'geodesy.height.convert.md',
    '`core/vectors/geodesy.height.convert.jsonl`: 26 conversions across the globe and six height bands',
    '`core/vectors/geodesy.height.convert.jsonl`: 26 conversions across the globe and six height bands, and two (v027, v028) that pin the result sentence when the geoid or the point is below')
sub(d + 'navigation.rhumb.inverse.md',
    '`core/vectors/navigation.rhumb.inverse.jsonl`: 23 vectors from RhumbSolve and Bowditch',
    '`core/vectors/navigation.rhumb.inverse.jsonl`: 23 vectors from RhumbSolve and Bowditch, and v024, which pins how a sub-meter distance is shown')
sub(d + 'indexing.tile.from-point.md',
    '`core/vectors/indexing.tile.from-point.jsonl`: 24 vectors from the slippy-map formulas in Python, including zoom 0, the antimeridian, and the clamped poles',
    '`core/vectors/indexing.tile.from-point.jsonl`: vectors from the slippy-map formulas in Python, including zoom 0, the antimeridian, and the clamped poles, and v026, a tile size given as the number 512')
