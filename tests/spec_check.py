#!/usr/bin/env python3
"""spec_check.py DIR [--bless] [-j JOBS] COMPILER [cases..] : what DIR/check.sh runs, for spec_{files,privacy,cfg} and their _err twins.

A case is DIR/name.rs, or a tree of files with DIR/name/main.rs as its root. A line `// flags: ..` at the top is given to the compiler.
COMPILER is run as `COMPILER main.rs -o out flags`; derust three times: -j 1, -j 8, and -j 8 with chunks of a few bytes (CHUNK=64).
If it is called rustc, it is the oracle: it gets `--edition 2021`, runs once, and error codes are compared as well.

DIR: the case must compile and print what is in `expected` (name.out for a single file) and exit with 0. --bless writes that file; for rustc only.
DIR_err: the case must be rejected: exit status 1, an ordinary message, no output file, within 5 s, and at the right place. The first line is
`// E0603: why` or, if rustc has no code for it, `// -: why`; the line that the first message must name ends in `//~` (in any file of
the tree). `//~file`: only the file counts, as where brackets are open at its end. Several marks: any of these
lines (a macro and its call). No mark: the place is not worth fixing.
One line per bad case, then a count; exit status 1 if there was any."""
import os, re, shlex, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`

def run(cmd, limit, env=None):
    try: r = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=limit, env=env)
    except subprocess.TimeoutExpired: return 'TIMEOUT', b'', ''
    return r.returncode, r.stdout, r.stderr.decode('utf8', 'replace')
def head(f): return open(f, 'rb').read(2000).decode('utf8', 'replace').lstrip('\ufeff').splitlines()[:4]
def first(e): return next((l for l in e.splitlines() if 'error' in l), e[:100].strip().replace('\n', ' '))[:160]

def case(name):
    single = name.endswith('.rs')
    f = f'{D}/{name}' if single else f'{D}/{name}/main.rs'
    h = head(f)
    flags = next((shlex.split(l[9:]) for l in h if l.startswith('// flags:')), [])
    out = f'{T}/{name}.bin'
    if rustc: modes = [(['--edition', '2021', '-A', 'warnings', '-C', 'debug-assertions=on'] + (['--emit=metadata'] if err else []), None)]
    else: modes = [(['-j', '1'], None), (['-j', '8'], None), (['-j', '8'], dict(os.environ, CHUNK='64'))]
    for opts, env in modes:
        what = ' '.join(opts) + ' CHUNK=64' * (env is not None) if not rustc else 'rustc'
        r, _, e = run([cc, f, '-o', out] + flags + opts, 30 if rustc else 5, env)
        if not err:
            if r != 0: return f'{what}: DOES NOT COMPILE ({r}) {first(e)}'
            r, o, _ = run([out], 5)
            want = f'{D}/{name[:-3]}.out' if single else f'{D}/{name}/expected'
            if r != 0: return f'{what}: PROGRAM ENDS WITH {r}'
            if bless: open(want, 'wb').write(o)
            elif not os.path.exists(want): return 'NO FILE WITH THE EXPECTED OUTPUT'
            elif o != open(want, 'rb').read(): return f'{what}: PRINTS {o[:80]} NOT {open(want, "rb").read()[:80]}'
            continue
        why = h[0][3:]
        if r == 0: return f'{what}: ACCEPTED   ({why})'
        if r != 1: return f'{what}: STATUS {r} {first(e)}   ({why})'
        if 'error' not in e: return f'{what}: NO MESSAGE   ({why})'
        if not rustc and re.search(r'^error: (internal|unsupported(?! attribute))', e, re.M): return f'{what}: {first(e)}   ({why})'
        if not rustc and os.path.exists(out): return f'{what}: OUTPUT FILE   ({why})'
        if rustc:
            got = ' '.join(sorted(set(re.findall(r'^error\[(E\d+)\]', e, re.M)))) or '-'
            n = len(set(re.findall(r'^error(?:\[E\d+\])?: (?!aborting).*\n *--> .*:\d+:|^error(?:\[E\d+\])?: (?!aborting).*(?!\n *-->)', e, re.M)))
            if got != why.split(':')[0]: return f'CODES {got} {first(e)}   ({why})'
            if n != 1: return f'{n} ERRORS {first(e)}   ({why})'
        mark = []
        for b, _, fs in [(D, 0, [name])] if single else os.walk(f'{D}/{name}'):
            for x in fs:
                p = os.path.join(b, x)
                mark += [(os.path.realpath(p), 0 if b'file' in l[-6:] else i + 1) for i, l in enumerate(open(p, 'rb').read().split(b'\n')) if l.rstrip().endswith((b'//~', b'//~file'))]
        if mark:
            m = re.search(r'^ *--> (.*?):(\d+):\d+', e, re.M)
            if not m: return f'{what}: NO PLACE {first(e)}   ({why})'
            if (os.path.realpath(m[1]), int(m[2]) if mark[0][1] else 0) not in mark:
                return f'{what}: PLACE {os.path.relpath(m[1], os.path.dirname(f))}:{m[2]}, NOT {os.path.relpath(mark[0][0], os.path.realpath(os.path.dirname(f)))}:{mark[0][1]}: {first(e)}   ({why})'
        elif rustc and '-v' in sys.argv: print(f'{name}: no mark ({why})', re.findall(r'^ *--> .*', e, re.M)[:1])

a = [x for x in sys.argv[1:] if x not in ('--bless', '-v')]
D, a = a[0].rstrip('/'), a[1:]
jobs = 4
if a and a[0] == '-j': jobs, a = int(a[1]), a[2:]
if not a: sys.exit(__doc__)
cc, names = a[0], [x.rstrip('/').removeprefix(D + '/').split('/')[0] for x in a[1:]]
err, rustc, bless = D.endswith('_err'), os.path.basename(cc) == 'rustc', '--bless' in sys.argv
if bless and not rustc: sys.exit('--bless is for rustc')
names = names or sorted(x for x in os.listdir(D) if x.endswith('.rs') or os.path.exists(f'{D}/{x}/main.rs'))
with tempfile.TemporaryDirectory() as T, ThreadPoolExecutor(jobs) as ex:
    bad = 0
    for n, m in zip(names, ex.map(case, names)):
        if m: bad += 1; print(f'{n}: {m}', flush=True)
print(f'{os.path.basename(D)}: {len(names) - bad} good, {bad} bad')
sys.exit(bad > 0)
