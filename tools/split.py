#!/usr/bin/env python3
"""split.py COMPILER [--target T] [-j JOBS] TESTS.. : each program (a file, or a directory with a main.rs) once as a whole, and once as a library with
`fn main() { lib::main() }` on top. The result must do the same, and must be the same for -j 1 and -j 8. COMPILER only. Programs that need arguments: `// flags: ..`, `// edition: ..`."""
import os, re, shlex, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
os.environ['RUSTC_BOOTSTRAP'] = '1'  # some of our tests need a feature
LIMITED = ['sh', '-c', 'ulimit -t 20; exec "$@"', 'sh']  # each program has 20 s of CPU time; this script needs more for all of them
a, target, jobs = sys.argv[1:], [], 4
while '--target' in a: i = a.index('--target'); target = a[i:i + 2]; del a[i:i + 2]
if '-j' in a: i = a.index('-j'); jobs = int(a[i + 1]); del a[i:i + 2]
cc, tests = os.path.abspath(a[0]), a[1:]
wasm = target and 'wasm' in target[1]
def run(cmd, d):
    try: r = subprocess.run(LIMITED + cmd, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
    except subprocess.TimeoutExpired: return 'hangs', b'', ''
    return r.returncode, r.stdout, r.stderr.decode('utf8', 'replace')
def one(x):
    n, f = x; d = f'{T}/{n}'
    if os.path.isdir(f): shutil.copytree(f, d); s = d + '/main.rs'
    else: os.mkdir(d); s = d + '/main.rs'; shutil.copy(f, s)
    t = open(s, encoding='utf8', errors='surrogateescape', newline='').read()
    flags = next((shlex.split(l[9:]) for l in t.splitlines()[:4] if l.startswith('// flags:')), [])
    edition = re.search(r'(?m)^// edition: (\d+)', t)
    if edition: flags += ['--edition', edition[1]]
    # These begin elsewhere than in `main`: they cannot be a library.
    if re.search(r'#\[rustc_main\]|\bno_main\b', t): shutil.rmtree(d); left_out.append(f); return None
    # What a `use` brings has to be seen by the program.
    if not re.search(r'(?m)^(?:pub )?fn main\s*\(', t): t, used = re.subn(r'(?m)^use (?=.*(?: as main|\*);)', 'pub use ', t)
    else: used = 0
    # `main` out of a module, as in tests that are for one processor only.
    t = re.sub(r'(?m)^use (?=[\w:]+::main;)', 'pub use ', t)
    # The one in the root starts a line, if there are others.
    for q in r'(?m)^fn main\s*\(', r'(?m)^(?:pub(?:\([^)]*\))? )?fn main\s*\(', r'(?:pub(?:\([^)]*\))? )?\bfn main\s*\(':
        t, k = re.subn(q, 'pub fn main(', t, count=1)
        if k: break
    if k != 1 and not used: return f'{f}: no main'
    open(s, 'w', encoding='utf8', errors='surrogateescape', newline='').write(t)
    # What the library calls unstable is only for those who ask for it.
    own = ', '.join(sorted(set(re.findall(r'\bunstable\(feature = "(\w+)"', t))))
    open(d + '/user_.rs', 'w').write((f'#![feature({own})]\n' if own else '') + 'fn main() { main::main(); }')
    r, _, e = run([cc, 'main.rs', '-o', 'whole'] + target + flags, d)
    if r: return f'{f}: whole: {r} {e[:200]}'
    want = run((['wasmtime', 'run', '--dir', '.'] if wasm else []) + ['./whole'], d)
    out = []
    for j in '1', '8':
        r, _, e = run([cc, 'main.rs', '--crate-type', 'lib', '-o', 'l' + j, '-j', j] + target + flags, d)
        if r: return f'{f}: library, -j {j}: {r} {e[:300]}'
        r, _, e = run([cc, 'user_.rs', '--extern', 'main=l' + j, '-o', 'p' + j, '-j', j] + target + flags, d)
        if r: return f'{f}: program, -j {j}: {r} {e[:300]}'
        out.append(open(f'{d}/p{j}', 'rb').read())
    if out[0] != out[1]: return f'{f}: -j changes the program'
    got = run((['wasmtime', 'run', '--dir', '.'] if wasm else []) + ['./p1'], d)
    if got[:2] != want[:2]: return f'{f}: ends with {got[0]}, not {want[0]}; output {"the same" if got[1] == want[1] else f"differs: {got[1][-80:]} {want[1][-80:]}"} {got[2][:100]}'
    shutil.rmtree(d)
left_out = []
with tempfile.TemporaryDirectory() as T:
    with ThreadPoolExecutor(jobs) as ex: bad = [b for b in ex.map(one, enumerate(tests)) if b]
for b in bad: print('BAD', b.replace('\n', ' '))
print(f'split {target[1] if target else "host"}: {len(tests) - len(bad) - len(left_out)} of {len(tests)} ok, {len(left_out)} have no `main` that a library could have'); sys.exit(bool(bad) or len(left_out) == len(tests))
