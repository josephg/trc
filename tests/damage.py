#!/usr/bin/env python3
"""damage.py COMPILER [N] [SEED] : libraries that are cut off, changed in one place, stale, for another target or no libraries at all must be an error, never a crash or a program."""
import os, random, resource, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1]))
cc, N, R = os.path.abspath(sys.argv[1]), int((sys.argv[2:] + ['200'])[0]), random.Random(int((sys.argv[3:] + ['1'])[0]))
A = 'pub fn f() -> i32 { 1 } pub struct S<T>(pub T); impl<T> S<T> { pub fn g(self) -> T { self.0 } } #[macro_export] macro_rules! m { () => { $crate::f() } } pub static X: [u8; 3] = [1, 2, 3];\n' + ''.join(f'pub fn g{i}(x: i32) -> i32 {{ x + {i} }} pub struct T{i} {{ pub a: u8 }}\n' for i in range(1500))
def run(*x):
    try: r = subprocess.run([cc, *x], cwd=T, capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired: return 'hangs', ''
    return r.returncode, r.stderr
bad = []
def rejected(what, *x, say=''):
    out = f'{T}/out{abs(hash(what))}'; r, e = run(*x, '-o', out)
    if r != 1 or 'panicked' in e or not e.startswith('error: ') or say not in e: bad.append(f'{what}: {r} {e[:200]}')
    elif os.path.exists(out): bad.append(f'{what}: a program')
with tempfile.TemporaryDirectory() as T:
    w = lambda n, t: open(f'{T}/{n}', 'w' if isinstance(t, str) else 'wb').write(t)
    w('a.rs', A); w('main.rs', 'fn main() { a::m!(); a::S(2).g(); a::g7(a::X[0] as i32); }'); w('b.rs', 'pub fn b() -> i32 { a::f() }'); w('c.rs', 'pub fn c() -> i32 { 1 }'); w('both.rs', 'fn main() { a::f(); b::b(); }')
    lib = lambda n, *x: run(n + '.rs', '--crate-type', 'lib', '-o', f'lib{n}', *x)
    assert lib('a')[0] == 0 and run('main.rs', '--extern', 'a=liba', '-o', 'ok')[0] == 0
    good = open(f'{T}/liba', 'rb').read()
    def one(i):
        r = random.Random(R0 + i); b = bytearray(good); k = i % 4
        if k == 0: n = r.choice([0, 1, 7, 8, 100, 400, 16383, 16384, 16385, len(b) - 1, r.randrange(len(b))]); b = b[:n]; what = f'cut to {n}'
        elif k == 1: p = r.randrange(320); b[p] ^= 1 << r.randrange(8); what = f'head changed at {p}'
        elif k == 2: p = r.randrange(16384, len(b)); b[p] ^= 1 << r.randrange(8); what = f'changed at {p}'
        else: p = r.randrange(16384, len(b)); n = min(r.randrange(1, 70000), len(b) - p); b[p:p + n] = r.randbytes(n); what = f'{n} bytes from {p} on'
        w(f'd{i}', b); rejected(f'{i}: {what}', 'main.rs', '--extern', f'a=d{i}'); os.remove(f'{T}/d{i}')
    R0 = R.randrange(1 << 40)
    with ThreadPoolExecutor(4) as ex: list(ex.map(one, range(N)))
    w('copy', good)
    if run('main.rs', '--extern', 'a=copy', '-o', 'ok2')[0] != 0 or open(f'{T}/ok', 'rb').read() != open(f'{T}/ok2', 'rb').read(): bad.append('a copy is not as good')
    rejected('no such file', 'main.rs', '--extern', 'a=nothing', say='cannot read'); rejected('source', 'main.rs', '--extern', 'a=a.rs', say='not a library'); rejected('a directory', 'main.rs', '--extern', 'a=.')
    for t in 'x86_64-unknown-linux-gnu', 'wasm32-wasip1', 'aarch64-apple-darwin':
        assert lib('a', '--target', t)[0] == 0
        u = 'wasm32-unknown-unknown' if 'wasm' in t else 'wasm32-wasip1'
        rejected('for ' + t, 'main.rs', '--target', u, '--extern', 'a=liba', say='it is for the target')
    # Stale: `b` was made with another `a`. The same text again is the same crate.
    assert lib('a')[0] == 0 and lib('b', '--extern', 'a=liba')[0] == 0 and lib('c')[0] == 0
    both = ('both.rs', '--extern', 'a=liba', '--extern', 'b=libb')
    assert run(*both, '-o', 'p1')[0] == 0 and lib('a', '-j', '1')[0] == 0
    if run(*both, '-o', 'p2')[0] != 0: bad.append('the same crate made again is another one')
    w('a.rs', A + '// changed'); lib('a'); rejected('stale', *both, say='different versions of crate `a`')
    lib('a', '--cfg', 'x'); rejected('stale, by cfg', *both, say='different versions')
    lib('a'); lib('b', '--extern', 'a=liba'); assert run(*both, '-o', 'p3')[0] == 0
    # Sets of libraries: a damaged one is made again; one that cannot be written next to them goes elsewhere.
    three = ('main.rs', '--extern', 'a=liba', '--extern', 'c=libc')
    assert run(*three, '-o', 'q1')[0] == 0
    l = [f for f in os.listdir(T) if f.startswith('derust-set-')]
    if len(l) != 1: bad.append(f'{len(l)} sets')
    for f in l: b = bytearray(open(f'{T}/{f}', 'rb').read()); b[20000] ^= 1; w(f, b)
    if run(*three, '-o', 'q2')[0] != 0 or open(f'{T}/q1', 'rb').read() != open(f'{T}/q2', 'rb').read(): bad.append('a damaged set is not made again')
    if [f for f in os.listdir(T) if '.' in f and f.split('.')[-1][:1].isdigit()]: bad.append('files left over')
for b in bad: print('BAD', b.replace('\n', ' '))
print(f'damaged and stale libraries: {len(bad)} bad of {N}'); sys.exit(bool(bad))
