#!/usr/bin/env python3
"""The history of the upstream tests: how many pass, by time and commit.

tools/upstream.py adds a line for each run to upstream-runs.tsv, on the machine where it runs (in the main checkout; not in git).
tools/upstream_log.py brings these together with the baselines in the history of git and writes docs/upstream-history.tsv, sorted by time.
  --remote HOST   also take HOST:src/derust/upstream-runs.tsv (default: simbox; '' for none)

Columns: time (of the run, of a baseline that of its commit), commit (that was tested; `+`: with changes that are in no commit), commit_time, branch, source (`run` or
`baseline`), system, suite, options (`shim`: once more with a stand-in for the library, until 2026-12-25; `helpers`: with the C fns of rust_test_helpers, which made 37 more tests pass with the same compiler;
`tests-VERSION`: from which version of rustc the tests are; without it: the checkout of its 1.103 development version of 2026-12-22;
`rulesN`: how the runner judges, see RULES in tools/upstream.py; without it: the first rules), files, tests, relevant, pass, percent (of the relevant), wrong_accept (invalid programs that are accepted), wrong_run (wrong results),
wrong_crash, gap (needs a feature that is missing), weak (rejected with another message than wanted), filter (`-`: the whole suite). `-`: not known.
For a chart: the rows with suite `ui`, filter `-`, source `baseline` (the main line of development) or all."""
import argparse, ast, os, re, subprocess, sys
sys.dont_write_bytecode = True
from upstream import LOG, ROOT
git = lambda *c: subprocess.run(['git', '-C', ROOT, *c], capture_output=True, text=True, check=True).stdout
p = argparse.ArgumentParser(formatter_class=argparse.RawDescriptionHelpFormatter, description=__doc__); p.add_argument('--remote', default='simbox'); a = p.parse_args()
out, rows = os.path.join(ROOT, 'docs/upstream-history.tsv'), {}

def take(text, where):
    lines = [l.split('\t') for l in text.splitlines() if l]
    if not lines: return
    if lines[0] != LOG: sys.exit(f'{where}: unknown columns')
    for l in lines[1:]:
        if len(l) != len(LOG): print(f'{where}: skipped: {l}', file=sys.stderr); continue
        r = (re.sub(r'(\d\d)(\d\d)$', r'\1:\2', l[0]), *l[1:])
        if r[7] != 'shim' and (old := (*r[:7], 'shim', *r[8:])) in rows: del rows[old] # corrected in the log
        rows[r] = 1

if os.path.exists(out): take(open(out).read(), out) # keeps runs whose log is gone
for c in git('log', 'HEAD', '--format=%h %cI', '--abbrev=12', '--', 'tests/upstream').splitlines():
    sha, when = c.split(' ')
    for f in git('diff-tree', '--root', '-m', '--no-commit-id', '--name-only', '--diff-filter=d', '-r', sha, '--', 'tests/upstream').split():
        if f.endswith(('bugs.txt', 'triage.txt')): continue
        head = git('show', f'{sha}:{f}').split('\n', 2)
        counts = len(head) > 1 and re.search(r'\{.*\}', head[1])
        if not counts: continue # of another kind, as ui-messages.txt
        n = ast.literal_eval(counts.group())
        g = lambda k: n.get(k, 0); tests = sum(n.values()); rel = tests - g('skip'); ok = g('pass') + g('shim')
        r = [when, sha, when, 'main', 'baseline', '-', os.path.basename(f)[:-4], ','.join([x for x, y in (('shim', '--shim'), ('helpers', ' with helpers')) if y in head[0]] + re.findall(r'\brules\d+|\btests-[\w.]+\w', head[0])) or '-', '-', tests, rel, ok, f'{100 * ok / max(1, rel):.2f}', g('wrong-accept'), g('wrong-run'), g('wrong-crash'), g('gap'), g('weak'), '-']
        rows[tuple(map(str, r))] = 1
near = os.path.join(os.path.dirname(git('rev-parse', '--path-format=absolute', '--git-common-dir').strip()), 'upstream-runs.tsv')
if os.path.exists(near): take(open(near).read(), near)
if a.remote:
    r = subprocess.run(['ssh', a.remote, 'cat src/derust/upstream-runs.tsv'], capture_output=True, text=True)
    take(r.stdout, a.remote) if r.returncode == 0 else print(f'nothing from the remote: {r.stderr.strip()}', file=sys.stderr)
from datetime import datetime
with open(out, 'w') as f: f.write('\n'.join('\t'.join(r) for r in [LOG] + sorted(rows, key=lambda r: (datetime.fromisoformat(r[0]), r))) + '\n')
print(f'{out}: {len(rows)} rows')
