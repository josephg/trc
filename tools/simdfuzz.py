#!/usr/bin/env python3
"""simdfuzz.py --cc COMPILER [-n N] [-s SEED] [-t wasm32-wasip1] [--avx512] [--tmp DIR]
N stable fns of core::arch for this machine (or wasm), chosen by SEED, called with operands that depend on it too: what they give in a program of rustc and in one of derust with
`--std real`. tools/neontest.py writes the program; without a seed it takes all of the fns."""
import argparse, atexit, os, platform, shutil, subprocess, sys, tempfile
import rustversion  # rustc of the version that we follow
a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
a.add_argument('--cc', required=True); a.add_argument('-n', type=int, default=100); a.add_argument('-s', type=int, default=0); a.add_argument('-j', type=int, default=1); a.add_argument('-t'); a.add_argument('--tmp'); a.add_argument('--avx512', action='store_true', help='those of AVX-512, on a machine that has it')
a = a.parse_args(); T = os.path.dirname(os.path.abspath(__file__)); tmp = a.tmp or tempfile.mkdtemp(prefix='simdfuzz.'); d = f'{tmp}/s{a.s}'; f = d + '/n00'
if not a.tmp: atexit.register(shutil.rmtree, tmp)
# Every other seed takes AVX-512 where there is all that neontest.py wants of it.
info = open('/proc/cpuinfo').read() if os.path.exists('/proc/cpuinfo') else ''
a.avx512 |= a.s % 2 == 1 and not a.t and all(f in info for f in ('avx512vbmi', 'avx512_vbmi2', 'avx512_bitalg', 'avx512_vnni', 'gfni', 'vaes', 'vpclmulqdq'))
wasm = bool(a.t and 'wasm' in a.t); which = ['-w'] if wasm else ['-x'] + ['--avx512'] * a.avx512 if platform.machine() in ('x86_64', 'AMD64') else []
real = ['--std', 'real']
subprocess.run([sys.executable, T + '/neontest.py', *which, '--seed', str(a.s), d, str(a.n)], check=True, stdout=subprocess.DEVNULL)
def run(cmd): return subprocess.run(['bash', '-c', 'ulimit -t 60; exec "$@"', 'x'] + cmd, capture_output=True, text=True, errors='replace', env=dict(os.environ, RUSTC_BOOTSTRAP='1'))
tg = ['--target', a.t] if a.t else []
for c, o in ((['rustc', '-A', 'warnings', '-C', 'panic=abort'], '.r'), ([a.cc] + real, '.d')):
    p = run(c + tg + ['--edition', '2021', f + '.rs', '-o', f + o])
    if p.returncode: print(f'{c[0]}: ' + '\n'.join([l for l in p.stderr.splitlines() if 'error' in l][:3])); print(f'0 ok, {0 if o == ".r" else a.n} bad'); sys.exit(1)
x, y = (run((['wasmtime', 'run'] if wasm else []) + [f + o]) for o in ('.r', '.d'))
l, m = x.stdout.splitlines(), y.stdout.splitlines(); bad = [(p, q) for p, q in zip(l, m) if p != q]; n = len(bad) + abs(len(l) - len(m)) + (x.returncode != y.returncode)
for p, q in bad[:20]: print(f'rustc {p} | {q}')
if x.returncode != y.returncode: print(f'exit {x.returncode} | {y.returncode}')
print(f'{len(l) - len(bad)} ok, {n} bad'); sys.exit(n != 0)
