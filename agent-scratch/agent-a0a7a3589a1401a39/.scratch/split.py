src = open('.scratch/fixed.py').read()
# Only the two tool.rs substitutions (Precision::Fixed) from fixed.py.
head = src.split("sub('core")[0]
parts = src.split("sub('core/crates/gp-base/src/tool.rs'")
exec(head)
for part in parts[1:3]:
    body = "sub('core/crates/gp-base/src/tool.rs'" + part.split("\nsub(")[0]
    exec(body)
p = 'core/crates/gp-base/src/tool.rs'
s = open(p).read()
s = s.replace('Precision::Fixed(p) if u != unit =>', 'Precision::Fixed(p) if u.as_str() != unit =>')
open(p, 'w').write(s)
