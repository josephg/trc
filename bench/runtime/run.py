#!/usr/bin/env python3
"""run.py [-n ROUNDS] [-k PLACES] [-c CPU] [-t TARGET] [-o OUT.json] [-p PROG,..] DERUST[=LABEL].. [+VARIANT..]
Builds the programs of this directory with derust and with rustc and times them: rounds are interleaved, one program at a time on one core.
A compiler `a/derust` is a path; options for it may follow after commas: `a/derust,-C,opt=-div=label` (with a `=` in them there must be a label). Variants of rustc: +O0 +O1 +O2 +O3 (as users get
them), +O2c (with overflow checks, as derust has them), and so on; +X:FLAGS=label passes any flags. A directory
holds finished programs, one per source. Default: +O0 +O1c +O2c +O3c +O2 +O3.
-k: each round takes the next of so many builds of ours, with an unused fn of another size in front. Where a loop lies relative to the lines of the
cache changes the cycles of some programs by up to 30% at the same instructions; so compare medians over places (-n 8 -k 8).
All outputs must agree. Prints user time (median, ms), and with `perf` instructions and cycles; then ratios to the last variant named +O2c or +O2.
Linux: `flock target/bench.lock taskset -c 2 bench/runtime/run.py ..`"""
import shlex, subprocess, sys, os, json, re, tempfile, math, shutil, statistics as st
here = os.path.dirname(os.path.abspath(__file__)); a = sys.argv[1:]; opt = dict(n=5, k=1, c=None, t=None, o=None, p=None)
while a and re.fullmatch('-[nkctop]', a[0]): opt[a[0][1]] = a[1]; a = a[2:]
if not a: sys.exit(__doc__)
progs = opt['p'].split(',') if opt['p'] else sorted(f[:-3] for f in os.listdir(here) if f.endswith('.rs'))
T = ['--target', opt['t']] if opt['t'] else []; run = ['wasmtime', 'run'] if opt['t'] and 'wasm' in opt['t'] else []
V = []
for x in a if any(x[0] == '+' for x in a) else a + ['+O0', '+O1c', '+O2c', '+O3c', '+O2', '+O3']:
    cmd, _, lab = x.rpartition('=') if '=' in x and (x[0] != '+' or ':' in x) else x.partition('=')
    if x[0] == '+':
        if ':' in x: flags = shlex.split(cmd.split(':', 1)[1])
        else: flags = ['-Copt-level=' + cmd[2]] + (['-Coverflow-checks=on'] if cmd.endswith('c') else [])
        V.append((lab or cmd[1:], ['rustc', '--edition', '2021', '-Awarnings', '-Cpanic=abort', *flags, *T]))
    else: V.append((lab or 'derust', cmd.split(',') + T))
names = [v[0] for v in V]; D = tempfile.mkdtemp(); perf = bool(shutil.which('perf')); pin = ['taskset', '-c', opt['c']] if opt['c'] else []
R = {}
for p in progs:
    want = None; src = open(f'{here}/{p}.rs').read().split('\n'); at = next(i for i, l in enumerate(src) if not l.startswith(('//!', '#![')))
    for k in range(1, int(opt['k'])): open(f'{D}/{p}{k}.rs', 'w').write('\n'.join(src[:at] + ['#[allow(dead_code)] fn pad_(x: &mut [u8; 16]) { ' + 'x[3] = 7; ' * k + '}'] + src[at:]))
    for lab, cmd in V:
        out = f'{D}/{p}.{lab}'
        if os.path.isdir(cmd[0]): shutil.copy(f'{cmd[0]}/{p}', out); continue
        for k in range(int(opt['k']) if cmd[0] != 'rustc' else 1):
            e = subprocess.run(pin + cmd + [f'{D}/{p}{k}.rs' if k else f'{here}/{p}.rs', '-o', f'{out}{k or ""}'], capture_output=True, text=True, timeout=60)
            if e.returncode: sys.exit(f'{p} {lab}: {e.stderr[:600]}')
    for r in range(int(opt['n'])):
        for lab, c in V:
            k = r % int(opt['k']) if c[0] != 'rustc' and not os.path.isdir(c[0]) else 0
            cmd = pin + (['perf', 'stat', '-x,', '-e', 'instructions:u,cycles:u', '-o', D + '/perf'] if perf and not run else []) + run + [f'{D}/{p}.{lab}{k or ""}']
            f = subprocess.Popen(cmd, stdout=subprocess.PIPE); got = f.stdout.read(); _, s, u = os.wait4(f.pid, 0)
            if s: sys.exit(f'{p} {lab}: exit {s}')
            want = want or got
            if got != want: sys.exit(f'{p} {lab}: wrong result {got} instead of {want}')
            m = R.setdefault(p, {}).setdefault(lab, dict(ms=[], ins=[], cyc=[])); m['ms'].append(u.ru_utime * 1000)
            if perf and not run:
                t = open(D + '/perf').read()
                for k, w in (('ins', 'instructions'), ('cyc', 'cycles')): m[k].append(int(re.search(r'^(\d+),,' + w, t, re.M)[1]))
base = [n for n in names if n in ('O2c', 'O2')][-1:] or names[-1:]; base = base[0]
med = lambda p, v, k: st.median(R[p][v][k])
geo = lambda v: math.exp(sum(map(math.log, v)) / len(v))
for k, title, d in [('ms', 'user time, ms', 1)] + ([('cyc', 'cycles, millions', 1e6), ('ins', 'instructions, millions', 1e6)] if perf and not run else []):
    print(f"\n{title:22}" + ''.join(f'{v[:11]:>12}' for v in names))
    for p in progs: print(f'{p:22}' + ''.join(f'{med(p, v, k) / d:12.0f}' for v in names))
    print(f"{'ratio to ' + base:22}" + ''.join(f'{v[:11]:>12}' for v in names))
    for p in progs: print(f'{p:22}' + ''.join(f'{med(p, v, k) / med(p, base, k):12.2f}' for v in names))
    print(f"{'geometric mean':22}" + ''.join(f'{geo([med(p, v, k) / med(p, base, k) for p in progs]):12.2f}' for v in names))
sp = [(max(m[k]) - min(m[k])) / st.median(m[k]) for p in progs for m in R[p].values() for k in (['cyc'] if perf and not run else ['ms'])]
print(f'\nspread (max - min) / median: median {st.median(sp):.1%}, worst {max(sp):.1%}; {opt["n"]} rounds')
if opt['o']: json.dump(dict(names=names, base=base, runs=R), open(opt['o'], 'w'))
shutil.rmtree(D)
