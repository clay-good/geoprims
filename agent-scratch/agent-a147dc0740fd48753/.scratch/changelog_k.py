"""Write data/changelog.json with only the last K of this branch's five new entries,
from the full copy saved at .scratch/changelog.full.json (HEAD + all five)."""
import subprocess
import sys

k = int(sys.argv[1])
full = open('.scratch/changelog.full.json').read()
base = subprocess.run(['git', 'show', 'origin/main:data/changelog.json'], capture_output=True, text=True, check=True).stdout
anchor = '  "entries": [\n'
# The full file = anchor + (block of new entries) + the HEAD entries that already sit in HEAD's file.
head_rest = base.split(anchor, 1)[1]
full_rest = full.split(anchor, 1)[1]
assert full_rest.endswith(head_rest)
block = full_rest[: len(full_rest) - len(head_rest)]
entries = block.split('\n    },\n')
entries = [e + '\n    },\n' for e in entries if e.strip()]
assert len(entries) == 5, len(entries)
keep = entries[len(entries) - k:] if k else []
open('data/changelog.json', 'w').write(base.split(anchor, 1)[0] + anchor + ''.join(keep) + head_rest)
