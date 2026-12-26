#!/usr/bin/env python3
"""damage.py COMPILER [N] [SEED] : libraries that are cut off, changed in one place, stale, for another target or no libraries at all must be an error, never a crash or a program."""
import os, random, resource, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1]))
cc, N, R = os.path.abspath(sys.argv[1]), int((sys.argv[2:] + ['200'])[0]), random.Random(int((sys.argv[3:] + ['1'])[0]))
A = 'pub fn f() -> i32 { 1 } pub struct S<T>(pub T); impl<T> S<T> { pub fn g(self) -> T { self.0 } } #[macro_export] macro_rules! m { () => { $crate::f() } } pub static X: [u8; 3] = [1, 2, 3];\n' + ''.join(f'pub fn g{i}(x: i32) -> i32 {{ x + {i} }} pub struct T{i} {{ pub a: u8 }}\n' for i in range(1500))
def run(*x, **env):
    try: r = subprocess.run([cc, *x], cwd=T, capture_output=True, text=True, timeout=20, env={**os.environ, **env})
    except subprocess.TimeoutExpired: return 'hangs', ''
    # The library of a target that is needed for the first time is made then, which is said first.
    return r.returncode, ''.join(l for l in r.stderr.splitlines(True) if not l.startswith('derust: compiling the library'))
HEAD = 376 # but for the time of the file
bad = []
def rejected(what, *x, say=''):
    out = f'{T}/out{abs(hash(what))}'; r, e = run(*x, '-o', out)
    if r != 1 or 'panicked' in e or not e.startswith('error: ') or say not in e: bad.append(f'{what}: {r} {e[:200]}')
    elif os.path.exists(out): bad.append(f'{what}: a program')
with tempfile.TemporaryDirectory() as T:
    w = lambda n, t: open(f'{T}/{n}', 'w' if isinstance(t, str) else 'wb').write(t)
    w('a.rs', A); w('main.rs', 'fn main() { a::m!(); a::S(2).g(); a::g7(a::X[0] as i32); }'); w('b.rs', 'pub fn b() -> i32 { a::f() }'); w('c.rs', 'pub fn c() -> i32 { 1 }'); w('both.rs', 'fn main() { a::f(); b::b(); }')
    lib = lambda n, *x, **e: run(n + '.rs', '--crate-type', 'lib', '-o', f'lib{n}', *x, **e)
    assert lib('a')[0] == 0 and run('main.rs', '--extern', 'a=liba', '-o', 'ok')[0] == 0
    good = open(f'{T}/liba', 'rb').read()
    def one(i):
        r = random.Random(R0 + i); b = bytearray(good); k = i % 4
        if k == 0: n = r.choice([0, 1, 7, 8, 100, 400, 16383, 16384, 16385, len(b) - 1, r.randrange(len(b))]); b = b[:n]; what = f'cut to {n}'
        elif k == 1: p = r.randrange(HEAD); b[p] ^= 1 << r.randrange(8); what = f'head changed at {p}'
        elif k == 2: p = r.randrange(16384, len(b)); b[p] ^= 1 << r.randrange(8); what = f'changed at {p}'
        else: p = r.randrange(16384, len(b)); n = min(r.randrange(1, 70000), len(b) - p); b[p:p + n] = r.randbytes(n); what = f'{n} bytes from {p} on'
        w(f'd{i}', b); rejected(f'{i}: {what}', 'main.rs', '--extern', f'a=d{i}'); os.remove(f'{T}/d{i}')
    R0 = R.randrange(1 << 40)
    with ThreadPoolExecutor(4) as ex: list(ex.map(one, range(N)))
    w('copy', good)
    if run('main.rs', '--extern', 'a=copy', '-o', 'ok2')[0] != 0 or open(f'{T}/ok', 'rb').read() != open(f'{T}/ok2', 'rb').read(): bad.append('a copy is not as good')
    rejected('no such file', 'main.rs', '--extern', 'a=nothing', say='cannot read'); rejected('source', 'main.rs', '--extern', 'a=a.rs', say='not a library'); rejected('a directory', 'main.rs', '--extern', 'a=.')
    for t in 'x86_64-unknown-linux-gnu', 'x86_64-unknown-freebsd', 'wasm32-wasip1', 'aarch64-apple-darwin':
        assert lib('a', '--target', t)[0] == 0
        u = 'wasm32-unknown-unknown' if 'wasm' in t else 'wasm32-wasip1'
        rejected('for ' + t, 'main.rs', '--target', u, '--extern', 'a=liba', say='it is for the target')
    # Stale: `b` was made with another `a`. The same text again is the same crate, if chance is kept out.
    assert lib('a', '--reproducible')[0] == 0 and lib('b', '--extern', 'a=liba')[0] == 0 and lib('c')[0] == 0
    both = ('both.rs', '--extern', 'a=liba', '--extern', 'b=libb')
    assert run(*both, '-o', 'p1')[0] == 0 and lib('a', '--reproducible', '-j', '1')[0] == 0
    if run(*both, '-o', 'p2')[0] != 0: bad.append('the same crate made again is another one')
    w('a.rs', A + '// changed'); lib('a'); rejected('stale', *both, say='compile it again')
    lib('a', '--cfg', 'x'); rejected('stale, by cfg', *both, say='compile it again')
    lib('a'); lib('b', '--extern', 'a=liba'); assert run(*both, '-o', 'p3')[0] == 0
    # `b` by itself: the image it stands on is at its old place, next to it, or in a directory of `-L`.
    w('two.rs', 'fn main() { b::b(); }')
    two = ('two.rs', '--extern', 'b=libb'); assert run(*two, '-o', 'p4')[0] == 0
    for d in 'd', 'e', 'f': os.mkdir(f'{T}/{d}')
    os.rename(f'{T}/liba', f'{T}/d/liba'); rejected('nothing below', *two, say='has changed or is missing')
    if run(*two, '-L', 'dependency=d', '-o', 'p5')[0] != 0: bad.append('not found by -L')
    w('e/libb', open(f'{T}/libb', 'rb').read()); os.rename(f'{T}/d/liba', f'{T}/e/liba')
    if run('two.rs', '--extern', 'b=e/libb', '-o', 'p6')[0] != 0: bad.append('not found next to it')
    b = bytearray(open(f'{T}/e/liba', 'rb').read()); b[20000] ^= 1; w('f/liba', b); os.remove(f'{T}/e/liba'); rejected('damaged below', *two, '-L', 'f', say='has changed or is missing')
    # In a high row each image looked in several places for the one below it, and that one again: twice the work for each level, so with 40 this never ended.
    for i in range(12):
        w(f'row{i}.rs', f'pub fn f() -> i32 {{ row{i - 1}::f() }}' if i else 'pub fn f() -> i32 { 1 }')
        assert lib(f'row{i}', *(('--extern', f'row{i - 1}=librow{i - 1}') if i else ()))[0] == 0
    w('high.rs', 'fn main() { row11::f(); }'); os.remove(f'{T}/librow0')
    rejected('the lowest of a high row is gone', 'high.rs', '--extern', 'row11=librow11', '-L', 'd', '-L', 'e', say='librow0`, which has changed or is missing')
    # By how many threads a library was made shows in it, unless it shall not, and never in a program. Made anew in another way it is not what `b` stands on.
    ps, ls, many = set(), set(), dict(CHUNK='300')
    for i, j in enumerate('18285'):
        assert lib('a', '-j', j, **many)[0] == 0 and lib('b', '--extern', 'a=liba', '-j', j, **many)[0] == 0
        if run(*both, '-o', f'i{i}', '-j', j)[0] != 0: bad.append('images, -j ' + j); continue
        ps.add(open(f'{T}/i{i}', 'rb').read()); assert lib('a', '-j', j, '--reproducible', **many)[0] == 0; ls.add(open(f'{T}/liba', 'rb').read())
    if len(ps) != 1: bad.append(f'{len(ps)} programs from different images')
    if len(ls) != 1: bad.append(f'{len(ls)} reproducible libraries')
    # Threads may come to the same by chance.
    rest = lambda: open(f'{T}/liba', 'rb').read()[16384:]
    assert lib('a', '-j', '1')[0] == 0 and lib('b', '--extern', 'a=liba')[0] == 0; old = rest()
    for i in range(12):
        lib('a', '-j', '8', **many)
        if rest() != old: rejected('made in another way', *both, say='compile it again'); break
    else: print('damage.py: 40 times the same library, not tested what happens with another')
    lib('a'); lib('b', '--extern', 'a=liba')
    # Sets of libraries: a damaged one is made again; one that cannot be written next to them goes elsewhere.
    three = ('main.rs', '--extern', 'a=liba', '--extern', 'c=libc')
    assert run(*three, '-o', 'q1')[0] == 0
    l = [f for f in os.listdir(T) if f.startswith('derust-set-')]
    if len(l) != 1: bad.append(f'{len(l)} sets')
    for f in l: b = bytearray(open(f'{T}/{f}', 'rb').read()); b[20000] ^= 1; w(f, b)
    if run(*three, '-o', 'q2')[0] != 0 or open(f'{T}/q1', 'rb').read() != open(f'{T}/q2', 'rb').read(): bad.append('a damaged set is not made again')
    if [f for f in os.listdir(T) if '.' in f and f.split('.')[-1][:1].isdigit()]: bad.append('files left over')
    # Compilers that want the same set at the same time, which each makes a little different, as cargo gives a library the .rmeta of others and a test the .rlib: all of their libraries are to stand on the one that stays.
    w('c.rs', A.replace('macro_rules! m ', 'macro_rules! n ')); w('user.rs', "pub fn u() -> i32 { a::f() + c::f() } pub struct L<'a: 'b, 'b>(&'a str, &'b str); pub fn first<'a: 'b, 'b>(l: L<'a, 'b>, m: &'b mut L<'a, 'b>) -> &'b str { m.1 = l.0; l.1 }"); w('uses.rs', 'fn main() { assert_eq!(user::u(), 2); }')
    for turn in range(6):
        assert lib('a')[0] == 0 and lib('c')[0] == 0
        for x in 'ac': w(f'lib{x}.rmeta', open(f'{T}/lib{x}', 'rb').read())
        for f in os.listdir(T):
            if f.startswith('derust-set-'): os.remove(f'{T}/{f}')
        make = lambda i: run('user.rs', '--crate-type', 'lib', '-j', '8', *[y for x in 'ac' for y in ('--extern', f'{x}=lib{x}' + '.rmeta' * (i % 2))], '-o', f'libuser{i}', **many)
        with ThreadPoolExecutor(8) as ex: made = list(ex.map(make, range(8)))
        lost = [i for i in range(8) if made[i][0] != 0 or run('uses.rs', '--extern', f'user=libuser{i}', '-o', 'uses')[0] != 0]
        if lost: bad.append(f'{len(lost)} of 8 libraries have lost the set they stand on'); break
    if [f for f in os.listdir(T) if f.startswith('derust-set-') and not f.endswith('.img')]: bad.append('parts of sets left over')
    # Sets lie beside the libraries of the user, also those for tests: beside the library of Rust one project would replace what stands under another.
    os.mkdir(f'{T}/cache'); w('tests.rs', '#[test] fn t() { assert_eq!(a::f() + c::f(), 2); }')
    r, e = run('--test', 'tests.rs', '--extern', 'a=liba', '--extern', 'c=libc', '-o', 'tests', DERUST_CACHE=f'{T}/cache')
    if r != 0: bad.append(f'--test: {e[:300]}')
    if [f for _, _, l in os.walk(f'{T}/cache') for f in l if f.startswith('derust-set-')]: bad.append('a set of the user beside the library of Rust')
    # Such a set must not ask the macros of a project that is gone.
    MACROS = 'extern crate proc_macro; #[proc_macro] pub fn seven(_: proc_macro::TokenStream) -> proc_macro::TokenStream { "7".parse().unwrap() }'
    USER = '#[macro_export] macro_rules! add { ($e:expr) => { $e + $crate::seven!() } } pub use macros::seven; pub fn f() -> i32 { seven!() }'
    TESTS = '#[test] fn t() { assert_eq!(user::f() + user::add!(1) + user::seven!(), 22); } #[test] fn again() { #[derive(Debug, Default)] struct S { _a: i32 } println!("{:?}", S::default()); }'
    for project in 'first', 'second':
        os.mkdir(f'{T}/{project}'); w('macros.rs', MACROS); w('user.rs', USER); w('tests.rs', TESTS)
        macros = f'{T}/{project}/libmacros.so'
        for step in (('--crate-type', 'proc-macro', 'macros.rs', '-o', macros),
                     ('--crate-type', 'lib', 'user.rs', '--extern', f'macros={macros}', '-o', f'{project}/libuser.rlib'),
                     ('--test', 'tests.rs', '--extern', f'user={project}/libuser.rlib', '-o', f'{project}/tests')):
            r, e = run(*step)
            if r != 0: bad.append(f'{project}: {step[1]}: {e[:300]}')
        os.rename(f'{T}/{project}', f'{T}/{project}-gone')
for b in bad: print('BAD', b.replace('\n', ' '))
print(f'damaged and stale libraries: {len(bad)} bad of {N}'); sys.exit(bool(bad))
