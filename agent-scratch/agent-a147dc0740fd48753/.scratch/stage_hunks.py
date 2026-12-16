"""Stage selected hunks of one file: stage_hunks.py FILE MATCH...
Stages each hunk (of `git diff FILE`, index vs worktree) whose text contains any MATCH."""
import subprocess
import sys

f, matches = sys.argv[1], sys.argv[2:]
diff = subprocess.run(['git', 'diff', '--', f], capture_output=True, text=True, check=True).stdout
head, *hunks = diff.split('\n@@')
hunks = ['@@' + h for h in hunks]
picked = [h for h in hunks if any(m in h for m in matches)]
assert picked, 'no hunk matched'
patch = head + '\n' + '\n'.join(picked)
if not patch.endswith('\n'):
    patch += '\n'
subprocess.run(['git', 'apply', '--cached', '-'], input=patch, text=True, check=True)
print(f'staged {len(picked)} of {len(hunks)} hunks in {f}')
