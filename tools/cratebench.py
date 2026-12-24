#!/usr/bin/env python3
"""cratebench.py [-n N] [-j J] COMPILER.. : programs of several crates, minimum of N runs in ms, whole processes. Inputs: target/bench/{r30,r1m}.rs.
With the real library, whose images are made before anything is timed.
hello    one line, stands on std only
image    one line that calls one fn of a library of 1.5 million lines; the same calling all of it
lib      making that library
chain    8 crates of 45K lines, each using all before it, and a program that calls all; per crate and in sum
fan      the same crates, of which none uses another: the program has to put 8 images together the first time; then from the cache"""
import os, resource, subprocess, sys, tempfile, time
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
os.environ.setdefault('DERUST_CACHE', os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'target/std'))
resource.setrlimit(resource.RLIMIT_CPU, (60, resource.getrlimit(resource.RLIMIT_CPU)[1]))
a = sys.argv[1:]; N, J = 10, '8'
while a and a[0] in ('-n', '-j'): (N, J) = (int(a[1]), J) if a[0] == '-n' else (N, a[1]); a = a[2:]
if not a: sys.exit(__doc__)
B = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'target/bench')
def ms(n, *x):
    best = 1e9
    for _ in range(n):
        t = time.perf_counter(); r = subprocess.run(x, cwd=T, capture_output=True, text=True); t = time.perf_counter() - t
        if r.returncode: sys.exit(f'{x}: {r.stderr[:300]}')
        best = min(best, t * 1e3)
    return best
for cc in a:
    cc = os.path.abspath(cc); out = []
    with tempfile.TemporaryDirectory() as T:
        w = lambda n, t: open(f'{T}/{n}.rs', 'w').write(t)
        lib = lambda n, d=(), c=N, dir='.': ms(c, cc, '-j', J, '--crate-type', 'lib', f'{n}.rs', '-o', f'{dir}/lib{n}', *(x for e in d for x in ('--extern', f'{e}={dir}/lib{e}')))
        prog = lambda n, d=(), c=N, dir='.': ms(c, cc, '-j', J, f'{n}.rs', '-o', n, *(x for e in d for x in ('--extern', f'{e}={dir}/lib{e}')))
        text = lambda f: open(f'{B}/{f}.rs').read().replace('\nfn main()', '\npub fn main()')
        w('hello', 'fn main() {}'); prog('hello', c=1); w('big', text('r1m')); w('one', 'fn main() { big::mix(1, 2); }'); w('all', 'fn main() { big::main(); }')
        out.append(f'hello {prog("hello"):.2f}'); t = lib('big'); size = os.path.getsize(f'{T}/libbig') / 1e6
        out.append(f'image one {prog("one", ["big"]):.2f}, all {prog("all", ["big"]):.1f}, lib {t:.1f} ({size:.0f} MB)')
        c = [f'c{i}' for i in range(8)]
        for i, n in enumerate(c): w(n, text('r30') + ''.join(f'\npub fn use_{d}() {{ {d}::main(); }}' for d in c[:i][-1:]))
        w('app', 'fn main() { ' + ' '.join(f'{n}::main();' for n in c) + ' }')
        l = [lib(n, c[:i]) for i, n in enumerate(c)]; p = prog('app', c)
        out.append(f'chain first {l[0]:.1f}, last {l[-1]:.1f}, program {p:.1f}, sum {sum(l) + p:.1f} ({sum(os.path.getsize(f"{T}/lib{n}") for n in c) / 1e6:.0f} MB)')
        os.mkdir(f'{T}/f')
        for n in c: w(n, text('r30'))
        for n in c: lib(n, c=1, dir='f')
        t = 1e9
        for _ in range(max(1, N // 3)):
            for f in os.listdir(f'{T}/f'):
                if f.startswith('derust-set-'): os.unlink(f'{T}/f/{f}')
            t = min(t, prog('app', c, 1, 'f'))
        out.append(f'fan first {t:.1f}, then {prog("app", c, dir="f"):.1f}')
    print(os.path.basename(cc) + ': ' + '; '.join(out), flush=True)
