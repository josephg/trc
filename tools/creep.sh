#!/bin/bash
# tools/creep.sh [-n RUNS] [--note "WHAT LANDED"] [COMMIT [BASE]] : did compiling get slower for programs that use nothing new? About a minute, once the builds are there.
# Times COMMIT (HEAD) against BASE (main) and against $REF, the last commit before the features, on programs that need none of them: an empty `main`,
# r100, k100, r1m, m1; and n100, n100l, which use them, against BASE alone. PGO builds of tools/leaf.sh, on the machine of tools/host.sh, alone. For each file: milliseconds at -j 1 and -j 8 (minimum), instructions
# at -j 1, and the phases that grew against BASE. Use it at each landing, before the merge.
#   --note adds a line to docs/CREEP.md, the account of what each landing cost against $REF, so that the sum is seen and not only the last tenth.
# COMMIT and BASE compile with the real library (`--std real` is given, as not every BASE has it as its default), $REF with its own, which is smaller: about 1.5 ms and 2 to 3 % of what they differ is that.
# The borrow checker is on, as for everybody who compiles; $REF has none. One line per program, `without borrowck`, tells the instructions with `-C borrowck=no`, and what the checker adds to them.
# Before each run is a pause. With all cores busy the processor of simbox lowers its clock from 4.5 to 4.0 GHz, and a compilation that starts at once pays for the one before:
# without the pause a build differed from itself by up to 7 % at -j 8 (docs/EXPERIMENTS.md, "The clock"). The clock of base and new is printed beside the times: if they differ, the times say little.
# Then the stack that one call of each fn takes that expressions, statements, blocks and types go through: it grows when the compiler puts a large, rare part into such a fn, and every nested
# expression pays for that. For information; `#[inline(never)]` on the part takes it out again.
# Last the instructions for three real crates. `GREW ..` is printed for each program or crate that needs more than 5 % more instructions than with BASE.
# Each commit is built once, so this compares one layout of the code with one other: a difference in time below 5% is not resolved, however many runs agree (tools/stats.py), and is
# marked with a `~`. Instructions are good to 0.5%, but do not say what a change costs in time: most of the time goes to fetching code. For ordinary landings they are what counts.
set -e; cd "$(dirname "$0")/.."
REF=fdc9bf8; n=15; note=
while :; do case $1 in -n) n=$2; shift 2;; --note) note=$2; shift 2;; *) break;; esac; done
case $1 in -*) sed -n '2,10s/^# \{0,1\}//p' "$0"; exit 2;; esac
. tools/host.sh
new=$(git rev-parse --verify "${1:-HEAD}^{commit}") base=$(git rev-parse --verify "${2:-main}^{commit}")
[ $new != $base ] || base=$(git rev-parse --verify "$new^1^{commit}") # main itself: against what it was before
built=$(tools/leaf.sh $REF,$base,$new)
exe=($(sed -n 's/^pgo build \([^ ]*\).*/\1/p' <<< "$built")); [ ${#exe[@]} = 3 ] || { echo "$built" >&2; exit 1; }
r=$(ssh $host "cd ~/src/derust && ./quiet python3 - $n ${exe[*]}" <<'P'
import subprocess, sys, re, os, tempfile, random, time, statistics
PAUSE = .03  # s; 20 ms are enough for the clock to rise again, also after a long load
n, exe = int(sys.argv[1]), sys.argv[2:]
tmp = tempfile.mkdtemp(dir='target/tmp'); out = tmp + '/out'
open(tmp + '/empty.rs', 'w').write('fn main() {}\n')
def without_borrowck(b): # for the account of what the checker costs; older compilers do not know the switch
    known = subprocess.run([b, '-C', 'borrowck=no', tmp + '/empty.rs', '-o', out], capture_output=True).returncode == 0
    return ['-C', 'borrowck=no'] if known else []
def with_real_library(b): # compilers from before it have only their own. The images are made here, before any timing
    args = ['--std', 'real']
    known = subprocess.run([b, *args, tmp + '/empty.rs', '-o', out], capture_output=True).returncode == 0
    return args if known else []
library, off = {b: with_real_library(b) for b in exe}, {b: without_borrowck(b) for b in exe}
clocks = {} # GHz of each run
def run(b, f, j, more=[]):
    time.sleep(PAUSE)
    r = subprocess.run((['taskset', '-c', '2' if j == 1 else '0-7'] + ['perf', 'stat', '-x,', '-e', 'instructions:u,cycles,task-clock']) + [b, *library[b], *more, f, '-o', out, '-j', str(j), '--time'], capture_output=True, text=True, timeout=60)
    if r.returncode: sys.exit(f'{b} {f}: {r.stderr[:300]}')
    d = {k: float(v) for k, v in re.findall(r'(\w+) ([\d.]+)', r.stderr.split('| ')[0])}
    d['total'] = float(re.search(r'total ([\d.]+)', r.stderr)[1])
    count = {name: float(v) for v, name in re.findall(r'^([\d.]+),\w*,(instructions|cycles|task-clock)', r.stderr, re.M)}
    if j == 1: d['instr'] = count['instructions']
    clocks.setdefault((b, f, j), []).append(count['cycles'] / count['task-clock'] / 1e6)
    return d
pc = lambda a, b: f'{100 * a / b - 100:+.1f}%' if b == b else '-'
def timed(new, old): # the same for times: `~` if two layouts alone could make the difference
    return ('' if new != new or old != old or abs(new / old - 1) >= .05 else '~') + pc(new, old)
def bare(f, l, on): # instructions without the borrow checker; the least of three runs
    i = [min(run(b, f, 1, off[b])['instr'] for _ in range(3)) / 1e6 if x['total'] == x['total'] else x['total'] for x, b in zip(l, exe)]
    print(f"  without borrowck{i[0]:14.1f}{i[1]:9.1f}{i[2]:9.1f}{pc(i[2], i[1]):>9}{pc(i[2], i[0]):>9}   it adds {pc(on[1], i[1])}, {pc(on[2], i[2])}")
print(f"{'':10}{'before the features':>20}{'base':>9}{'new':>9}{'to base':>9}{'since':>9}  {'GHz':10}   phases that grew against base, ms")
row = []
for name in ['empty', 'r100', 'k100', 'r1m', 'm1', 'n100', 'n100l']:
    f = tmp + '/empty.rs' if name == 'empty' else f'target/bench/{name}.rs'
    if name[:4] == 'n100':
        gone = [b for b in exe[1:] if subprocess.run([b, f, '-o', out], capture_output=True).returncode]
        if gone: print(f'{name:6} not compiled by the {"base" if gone[0] == exe[1] else "new one"}'); continue
    for j in [1, 8]:
        l = [{} for _ in exe]
        new = name[:4] == 'n100' # needs the features: only against the base, and in no row of the account
        for _ in range(max(5, n // 2) if name in ('r1m', 'm1') else n * 3 if name == 'empty' else n):
            o = list(zip(l, exe))[new:]; random.shuffle(o) # always in turn, one after the same other, k100 -j8 came out 11 to 14 % too good for the last
            for x, b in o:
                for k, v in run(b, f, j).items(): x[k] = min(v, x.get(k, v))
        if new: l[0] = {k: float('nan') for k in l[2]}
        a, b, c = (x['total'] for x in l)
        grew = sorted(((l[2][k] - l[1].get(k, 0), k) for k in l[2] if k not in ('total', 'instr')), reverse=True)
        grew = ', '.join(f'{k} +{d:.2f}' for d, k in grew if d > max(.005 * b, .02))
        ghz = [statistics.median(clocks[x, f, j]) for x in exe[1:]]
        print(f'{name:6} -j{j}{a:20.2f}{b:9.2f}{c:9.2f}{timed(c, b):>9}{timed(c, a):>9}  {ghz[0]:.2f}, {ghz[1]:.2f}{"" if abs(ghz[1] / ghz[0] - 1) < .01 else "!"}   {grew}')
        if j == 1: i = [x['instr'] / 1e6 for x in l]; print(f'  M instr.{i[0]:20.1f}{i[1]:9.1f}{i[2]:9.1f}{pc(i[2], i[1]):>9}{pc(i[2], i[0]):>9}'); ins = pc(i[2], i[0]); bare(f, l, i)
        if j == 1 and i[2] > 1.05 * i[1]: print(f'GREW {name}: {pc(i[2], i[1])} instructions since the last landing')
        if new: continue
        row.append(f'{c:.2f} ({pc(c, a)})')
        if j == 8: row.append(ins)
def frames(exe):
    r = {}
    for a, f in re.findall(r'^([0-9a-f]+) [tT] \S*derust2fx\S*2Fx\d+(\w+?)(?:Kb[01]_\w*)?$', subprocess.run(['nm', exe], capture_output=True, text=True).stdout, re.M):
        if f not in FNS: continue
        t = subprocess.run(['objdump', '-d', '--no-show-raw-insn', f'--start-address=0x{a}', f'--stop-address={int(a, 16) + 160}', exe], capture_output=True, text=True).stdout
        s = re.search(r'sub +\$0x([0-9a-f]+),%rsp', t)
        r[f] = max(r.get(f, 0), (int(s[1], 16) if s else 0) + 8 * len(re.findall(r'push +%r', t[:s.end()] if s else t)))
    return r
FNS = ['binary_since', 'binary1', 'unary', 'postfix', 'primary', 'path_expr', 'call', 'method', 'if_', 'match_', 'let_', 'block1', 'ty_unsized', 'inst', 'norm']
l = [frames(b) for b in exe]
print(f"{'stack, bytes':12}{'before the features':>18}{'base':>9}{'new':>9}   -: part of other fns")
for f in FNS: print(f'{f:12}' + f'{l[0].get(f, "-"):>18}' + ''.join(f'{x.get(f, "-"):>9}' for x in l[1:]))
for x in os.listdir(tmp): os.remove(tmp + '/' + x)
os.rmdir(tmp)
print('n100 and n100l use the features, so nothing before them compiles them: only `to base` counts.')
print('ROW ' + ' | '.join(row))
P
)
grep -v '^ROW ' <<< "$r"
[ -z "$note" ] || echo "| $(git log -1 --format=%cs $new) | $(git rev-parse --short=8 $new) ($host) | $note | $(sed -n 's/^ROW //p' <<< "$r") |" >> docs/CREEP.md
# Real crates, instructions only (tools/realcost.py): what the programs above do not have, macros in expansions above all.
python3 tools/bigtree.py --send $host
tar c tests/bigtree | ssh $host "mkdir -p ~/src/derust/target/realcost && tar x -C ~/src/derust/target/realcost --strip-components 1"
ssh $host "cd ~/src/derust && ./quiet timeout 400 python3 - ${exe[1]} ${exe[2]}" < tools/realcost.py
