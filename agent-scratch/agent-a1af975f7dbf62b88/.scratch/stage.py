"""Write data/changelog.json with only the first-N-from-the-end new entries,
and data/sources-ledger.json with only the named ledger changes, for a
staged, per-commit version of the final files."""
import json
import subprocess
import sys

n_new_entries = int(sys.argv[1])  # how many of the 6 new entries (counted from the oldest) to include
ledger_parts = set(sys.argv[2].split(',')) if len(sys.argv) > 2 and sys.argv[2] else set()

final = open('.scratch/changelog.final.json').read()
base = subprocess.run(['git', 'show', 'origin/main:data/changelog.json'], capture_output=True, text=True, check=True).stdout
anchor = '  "entries": [\n'
fi = final.index(anchor) + len(anchor)
bi = base.index(anchor) + len(anchor)
added = final[fi:len(final) - (len(base) - bi)]
assert final[len(final) - (len(base) - bi):] == base[bi:]
# split added block into entries: each starts with '    {\n' at top level
blocks = []
cur = ''
for line in added.splitlines(keepends=True):
    if line == '    {\n' and cur:
        blocks.append(cur)
        cur = ''
    cur += line
blocks.append(cur)
assert len(blocks) == 6, len(blocks)
keep = blocks[len(blocks) - n_new_entries:] if n_new_entries else []
open('data/changelog.json', 'w').write(base[:bi] + ''.join(keep) + base[bi:])
json.load(open('data/changelog.json'))

lf = json.load(open('.scratch/ledger.final.json'))
lb_text = subprocess.run(['git', 'show', 'origin/main:data/sources-ledger.json'], capture_output=True, text=True, check=True).stdout
text = open('.scratch/ledger.final.json').read()
fin = {r['id']: r for r in lf['sources']}
base_ids = {r['id'] for r in json.loads(lb_text)['sources']}
out = lb_text
if 'vlos' in ledger_parts:
    out = None
if not ledger_parts:
    out = lb_text
else:
    # rebuild from final text, undoing parts not wanted
    out = text
    if 'vlos' not in ledger_parts:
        start = out.index('    {\n      "id": "lba-flight-geography",')
        end = out.index('    {\n      "id": "leishman",')
        out = out[:start] + out[end:]
        bl = json.loads(lb_text)['sources']
        be = next(r for r in bl if r['id'] == 'easa-guidelines')
        fe = fin['easa-guidelines']
        for k in ('lastVerified', 'verificationNote'):
            out = out.replace(json.dumps(fe[k], ensure_ascii=False), json.dumps(be[k], ensure_ascii=False), 1)
    if 'pix4d' not in ledger_parts:
        bl = json.loads(lb_text)['sources']
        bp = next(r for r in bl if r['id'] == 'pix4d-overlap')
        fp = fin['pix4d-overlap']
        old = '"verificationNote": ' + json.dumps(fp['verificationNote'], ensure_ascii=False)
        assert out.count(old) == 1
        out = out.replace(old, '"verificationNote": ' + json.dumps(bp['verificationNote'], ensure_ascii=False))
        i = out.index('"id": "pix4d-overlap"')
        j = out.index('"lastVerified": "2026-09-23"', i)
        out = out[:j] + '"lastVerified": "' + bp['lastVerified'] + '"' + out[j + len('"lastVerified": "2026-09-23"'):]
open('data/sources-ledger.json', 'w').write(out)
json.load(open('data/sources-ledger.json'))
