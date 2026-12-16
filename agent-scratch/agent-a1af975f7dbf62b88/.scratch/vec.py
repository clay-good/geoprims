import json


def supersede(tool, vid, new, reason):
    p = f'core/vectors/{tool}.jsonl'
    s = open(p).read()
    lines = s.split('\n')
    out = []
    hit = 0
    for l in lines:
        if l and json.loads(l)['id'] == vid:
            assert l.endswith('}')
            extra = json.dumps({"supersededBy": new, "reason": reason}, ensure_ascii=False, separators=(',', ':'))
            l = l[:-1] + ',' + extra[1:]
            hit += 1
        out.append(l)
    assert hit == 1, (tool, vid)
    open(p, 'w').write('\n'.join(out))


def append(tool, rec):
    p = f'core/vectors/{tool}.jsonl'
    s = open(p).read()
    ids = [json.loads(l)['id'] for l in s.splitlines() if l]
    assert rec['id'] not in ids
    if not s.endswith('\n'):
        s += '\n'
    s += json.dumps(rec, ensure_ascii=False, separators=(',', ':')) + '\n'
    open(p, 'w').write(s)
