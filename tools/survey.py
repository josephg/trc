#!/usr/bin/env python3
"""How programs that we did not write run: benchmarks of others, compiled with rustc and with derust.

    tools/survey.py fetch DIR                       fetches the suites (at fixed commits) into DIR, which must be outside of the repository or in target/
    tools/survey.py programs DIR DERUST [NAME..]    whole programs: times, and whether the output is the same
    tools/survey.py functions DIR DERUST [NAME..]   programs of many small benchmarks: rustc-perf's, and those of the library if DIR/src/rust/{coretests,alloctests} is there

Nothing of the suites is in the repository: they have licences of their own. What a program needs beyond the library is replaced by a few lines below, or the program is left out.
The tables are sorted by how far derust -O is behind rustc -O. Times are the least of several runs, in user time."""
import os, re, resource, subprocess, sys, tarfile, urllib.request
from pathlib import Path

SUITES = {
    # name: (repository, commit, licence, what of it)
    'plb2': ('attractivechaos/plb2', '1181b3b83fea52ee85a66548845f8bf92e33fb67', 'CC0', ['src/rust/', 'LICENSE']),
    'kostya': ('kostya/benchmarks', '83852b246c4f6342ba676d3f2eabc21c3089ef18', 'MIT', ['brainfuck/', 'matmul/matmul.rs/', 'primes/primes.rs/', 'LICENSE']),
    'plb': ('hanabi1224/Programming-Language-Benchmarks', 'ad18b203dd1769724f4eea94fc3ac1e99f6593e0', 'MIT, some BSD', ['bench/algorithm/', 'LICENSE']),
    'rustc-perf': ('rust-lang/rustc-perf', 'f6508abb73c2cde84fc1aa5c27e8e6356a2cd823', 'MIT, some others (LICENSES)', ['collector/runtime-benchmarks/', 'LICENSES/']),
}
ALGO = 'plb/bench/algorithm'
PROGRAMS = {
    # name: (file, arguments)
    'nqueen': ('plb2/src/rust/nqueen.rs', ['13']),
    'matmul': ('plb2/src/rust/matmul.rs', []),
    'sudoku': ('plb2/src/rust/sudoku.rs', []),
    'bedcov': ('plb2/src/rust/bedcov.rs', []),
    'brainfuck': ('kostya/brainfuck/bf.rs/src/main.rs', ['{src}/kostya/brainfuck/bench.b']),
    'matmul-iter': ('kostya/matmul/matmul.rs/src/main.rs', ['700']),
    'primes': ('kostya/primes/primes.rs/src/main.rs', []),
    'binarytrees-3': (f'{ALGO}/binarytrees/3.rs', ['16']),
    'binarytrees-4': (f'{ALGO}/binarytrees/4.rs', ['16']),
    'binarytrees-5': (f'{ALGO}/binarytrees/5.rs', ['16']),
    'fannkuch': (f'{ALGO}/fannkuch-redux/1.rs', ['10']),
    'fasta-1': (f'{ALGO}/fasta/1.rs', ['2500000']),
    'fasta-1c': (f'{ALGO}/fasta/1c.rs', ['2500000']),
    'fasta-6': (f'{ALGO}/fasta/6.rs', ['2500000']),
    'merkletrees': (f'{ALGO}/merkletrees/1.rs', ['16']),
    'nbody': (f'{ALGO}/nbody/1.rs', ['3000000']),
    'nsieve': (f'{ALGO}/nsieve/1.rs', ['11']),
    'spectral-norm': (f'{ALGO}/spectral-norm/2.rs', ['1000']),
}
PERF = 'rustc-perf/collector/runtime-benchmarks'
GROUPS = {'arc-rc': f'{PERF}/arc-rc/src', 'fmt': f'{PERF}/fmt/src', 'nbody-perf': f'{PERF}/nbody/src', 'raytracer': f'{PERF}/raytracer/src'}

NOTIFY = 'macro_rules! notify { ($($x:tt)*) => {} }'
CLOCK = '''
    /// The least time of a call in nanoseconds.
    pub fn least(mut f: impl FnMut()) -> f64 {
        let (mut n, mut best) = (1u64, f64::MAX);
        loop { let t = std::time::Instant::now(); for _ in 0..n { f(); } let d = t.elapsed().as_nanos() as u64; if d > 4_000_000 || n > 1 << 30 { break; } n = if d < 40_000 { n * 16 } else { n * 2 }; }
        for _ in 0..5 { let t = std::time::Instant::now(); for _ in 0..n { f(); } best = best.min(t.elapsed().as_nanos() as f64 / n as f64); }
        best
    }
'''
BENCHLIB = '''
#[allow(dead_code)] mod benchlib { pub mod benchmark {
    pub use std::hint::black_box;
    pub struct Group;
    pub fn run_benchmark_group(f: impl FnOnce(&mut Group)) { f(&mut Group) }
    impl Group { pub fn register_benchmark<C: Fn() -> B, B: FnOnce() -> R, R>(&mut self, name: &str, make: C) {
        let mut best = f64::MAX;
        for _ in 0..3 { let b = make(); let t = std::time::Instant::now(); let r = b(); best = best.min(t.elapsed().as_nanos() as f64); drop(black_box(r)); }
        println!("RESULT {name} {best}");
    } }
} }
#[allow(dead_code)] mod lodepng { pub struct RGB<T> { pub r: T, pub g: T, pub b: T } }
'''
TEST = '#[allow(dead_code)] pub mod test {\n    pub use std::hint::black_box;\n    pub struct Bencher { pub bytes: u64, pub ns: f64 }' + CLOCK + '''
    impl Bencher { pub fn iter<T, F: FnMut() -> T>(&mut self, mut f: F) { self.ns = least(|| { black_box(f()); }); } }
    pub fn run(name: &str, f: fn(&mut Bencher)) { let mut b = Bencher { bytes: 0, ns: 0.0 }; f(&mut b); println!("RESULT {name} {}", b.ns); }
}
'''
RAND = '''
#[allow(dead_code)] pub mod rand {
    pub struct Xor(pub u64);
    pub trait Rand { fn of(r: u64) -> Self; }
    macro_rules! ints { ($($t:ty)*) => { $( impl Rand for $t { fn of(r: u64) -> $t { r as $t } } )* } }
    ints!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize u128 i128);
    impl Rand for bool { fn of(r: u64) -> bool { r & 1 == 1 } }
    impl<A: Rand, B: Rand> Rand for (A, B) { fn of(r: u64) -> (A, B) { (A::of(r), B::of(r.wrapping_mul(0x9e3779b97f4a7c15) >> 7)) } }
    impl<T: Rand, const N: usize> Rand for [T; N] { fn of(r: u64) -> [T; N] { let mut x = Xor(r | 1); std::array::from_fn(|_| T::of(x.next_u64())) } }
    pub trait RngCore { fn next_u64(&mut self) -> u64; fn fill_bytes(&mut self, to: &mut [u8]) { for b in to { *b = self.next_u64() as u8; } } }
    impl RngCore for Xor { fn next_u64(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 >> 3 } }
    pub trait Rng: RngCore + Sized { fn random<T: Rand>(&mut self) -> T { T::of(self.next_u64()) } fn random_iter<T: Rand>(mut self) -> impl Iterator<Item = T> { std::iter::from_fn(move || Some(self.random())) } }
    impl Rng for Xor {}
    pub mod seq { pub trait SliceRandom { fn shuffle(&mut self, r: &mut super::Xor); }
        impl<T> SliceRandom for [T] { fn shuffle(&mut self, r: &mut super::Xor) { use super::RngCore; for i in (1..self.len()).rev() { self.swap(i, (r.next_u64() % (i as u64 + 1)) as usize); } } } }
    pub mod prelude { pub use super::{Rng, RngCore, seq::SliceRandom}; }
}
#[allow(dead_code)] pub fn bench_rng() -> rand::Xor { rand::Xor(0x0f0e0d0c0b0a0908) }
'''


def fetch(home):
    for name, (repo, commit, licence, parts) in SUITES.items():
        archive, to = home / 'dl' / f'{name}-{commit[:8]}.tgz', home / 'src' / name
        archive.parent.mkdir(parents=True, exist_ok=True)
        if not archive.exists():
            with urllib.request.urlopen(f'https://codeload.github.com/{repo}/tar.gz/{commit}', timeout=120) as r:
                archive.write_bytes(r.read())
        with tarfile.open(archive) as tar:
            members = [m for m in tar if any(m.name.split('/', 1)[-1].startswith(p) for p in parts)]
            for m in members:
                m.name = m.name.split('/', 1)[1]
            to.mkdir(parents=True, exist_ok=True)
            tar.extractall(to, members=members, filter='data')
        print(name, repo, commit[:8], licence, len(members), 'files')


def compilers(derust):
    """Label, command, environment. The first is what we compare with."""
    ours = [str(derust)]
    return [('rustc -O', ['rustc', '-O']), ('rustc', ['rustc']), ('ours -O', ours + ['-O']), ('real -O', ours + ['-O', '--std', 'real']), ('ours', ours)]


def compile_(cmd, src, exe, edition, more=()):
    env = dict(os.environ, RUSTC_BOOTSTRAP='1')
    r = subprocess.run([*cmd, '--edition', edition, *more, str(src), '-o', str(exe)], capture_output=True, text=True, env=env, timeout=300)
    return None if r.returncode == 0 else r.stderr


def first_error(text):
    m = re.search(r'^error.*?(?=\n\n|\Z)', text, re.S | re.M)
    return ' '.join((m.group(0) if m else text[-300:]).split())[:260]


def run(exe, args, times=3):
    """The least user time in seconds and the output."""
    best, out = float('inf'), b''
    for _ in range(times):
        before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime
        r = subprocess.run([str(exe), *args], capture_output=True, timeout=120)
        best = min(best, resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime - before)
        out = r.stdout + b'\nexit %d' % r.returncode
    return best, out


def show(rows, labels, unit):
    """`rows`: name -> label -> time or a word."""
    def behind(row):
        a, b = row.get('ours -O'), row.get('rustc -O')
        if not isinstance(a, float): a = row.get('real -O')
        return a / b if isinstance(a, float) and isinstance(b, float) and b > 0 else -1.0
    print(f"{'':44}{'rustc -O':>12}" + ''.join(f'{l:>10}' for l in labels[1:]) + f'   (rustc -O in {unit}, the others relative to it)')
    for name in sorted(rows, key=lambda n: -behind(rows[n])):
        row, base = rows[name], rows[name].get('rustc -O')
        cells = [f'{base:12.3f}' if isinstance(base, float) else f'{base or "-":>12}']
        for l in labels[1:]:
            v = row.get(l, '-')
            cells.append(f'{v / base:10.2f}' if isinstance(v, float) and isinstance(base, float) and base > 0 else f'{v if isinstance(v, str) else "?":>10}')
        print(f'{name:44}' + ''.join(cells))


def programs(home, derust, only):
    out = home / 'out'
    out.mkdir(exist_ok=True)
    rows, trouble, kinds = {}, [], compilers(derust)
    for name, (file, args) in PROGRAMS.items():
        if only and name not in only: continue
        src = out / f'{name}.rs'
        src.write_text((home / 'src' / file).read_text().replace('use utils::notify;', NOTIFY))
        args, want, rows[name] = [a.replace('{src}', str(home / 'src')) for a in args], None, {}
        for k, (label, cmd) in enumerate(kinds):
            exe = out / f'{name}.{k}'
            err = compile_(cmd, src, exe, '2021')
            if err:
                rows[name][label] = 'no'; trouble.append(f'{name}, {label}: {first_error(err)}'); continue
            try: time, got = run(exe, args)
            except subprocess.TimeoutExpired: rows[name][label] = 'timeout'; continue
            want = got if want is None else want
            rows[name][label] = time if got == want else 'DIFFERS'
            if got != want: trouble.append(f'{name}, {label}: another output, {got[-80:]!r} for {want[-80:]!r}')
    show(rows, [k[0] for k in kinds], 's')
    print('\n'.join(trouble))


def times_of(exe):
    r = subprocess.run([str(exe)], capture_output=True, text=True, timeout=600)
    got = {m[1]: float(m[2]) for m in re.finditer(r'^RESULT (\S+) (\S+)$', r.stdout, re.M)}
    return got, None if r.returncode == 0 else f'exit {r.returncode} after {list(got)[-1:]}: {r.stderr[-200:].strip()}'


def drop_bench(path, line):
    """Takes the benchmark around a line out of a file; its name."""
    lines = path.read_text().split('\n')
    start = next((i for i in range(min(line, len(lines)) - 1, -1, -1) if '/*bench*/' in lines[i]), None)
    if start is None: return None
    indent = re.match(r'\s*', lines[start])[0]
    end = next((i for i in range(start + 1, len(lines)) if lines[i] == indent + '}'), None)
    if end is None or end < line - 1: return None
    name = re.search(r'fn (\w+)', '\n'.join(lines[start:start + 3]))
    lines[start:end + 1] = [''] * (end + 1 - start)
    path.write_text('\n'.join(lines))
    return name and name[1]


def library_group(home, crate, top):
    """A file (or directory) of the library's benchmarks as a program of its own: main.rs, and the paths of its benchmarks."""
    root, to = home / 'src/rust' / crate / 'benches', home / 'out' / f'{crate}-{top}'
    subprocess.run(['rm', '-rf', str(to)], check=True)
    to.mkdir(parents=True)
    features = '\n'.join(re.findall(r'#!\[feature.*', (root / 'lib.rs').read_text()))
    files = [f for f in root.rglob('*.rs') if f.relative_to(root).parts[0] in (top, top + '.rs')]
    for f in files:
        g = to / f.relative_to(root); g.parent.mkdir(parents=True, exist_ok=True); g.write_text(f.read_text())
    head = f'{features}\n#![allow(warnings)]\n{RAND}'
    (to / 'list.rs').write_text(f'{head}\nextern crate test;\npub mod {top};\n')
    err = compile_(['rustc', '--test'], to / 'list.rs', to / 'list', '2021')
    if err: return None, f'{crate}/{top}: the list, rustc: {first_error(err)}'
    listed = subprocess.run([to / 'list', '--list'], capture_output=True, text=True, timeout=60).stdout
    names = re.findall(r'^(\S+): benchmark$', listed, re.M)
    for f in files:
        g = to / f.relative_to(root); s = g.read_text()
        s = re.sub(r'#\[bench\]((?:\s*#\[[^\n]*\])*\s*)(?:pub )?fn', r'/*bench*/\1pub fn', s)
        s = re.sub(r'^(\s*)mod (\w+)', r'\1pub mod \2', s, flags=re.M)
        s = re.sub(r'\buse (::)?(test|rand)::', r'use crate::\2::', s)
        g.write_text(s)
    def main():
        calls = ''.join(f'    test::run("{n}", {n});\n' for n in names)
        (to / 'main.rs').write_text(f'{head}\n{TEST}\npub mod {top};\nfn main() {{\n{calls}}}\n')
    return (to, names, main), None


def functions(home, derust, only):
    kinds, rows, trouble = compilers(derust), {}, []
    (home / 'out').mkdir(exist_ok=True)
    for name, d in GROUPS.items():
        if only and name not in only: continue
        to = home / 'out' / f'group-{name}'
        to.mkdir(exist_ok=True)
        for f in (home / 'src' / d).glob('*.rs'):
            (to / f.name).write_text(f.read_text() + (BENCHLIB if f.name == 'main.rs' else ''))
        for f in to.glob('*.rs'):
            f.write_text(re.sub(r'^use (benchlib|lodepng)::', r'use crate::\1::', f.read_text(), flags=re.M))
        for k, (label, cmd) in enumerate(kinds):
            measure(rows, trouble, name, label, cmd, to, k)
    for crate in ('coretests', 'alloctests'):
        root = home / 'src/rust' / crate / 'benches'
        if not root.is_dir(): continue
        for top in sorted({p.stem for p in root.iterdir() if p.stem != 'lib'}):
            if only and f'{crate}-{top}' not in only: continue
            for k, (label, cmd) in enumerate(kinds):
                group, err = library_group(home, crate, top)
                if err: trouble.append(err); break
                to, names, main = group
                main()
                for _ in range(25):
                    err = compile_(cmd, to / 'main.rs', to / f'exe{k}', '2021')
                    place = err and re.search(r'--> (\S+?):(\d+):\d+', err)
                    if not err or not place: break
                    gone = drop_bench(Path(place[1]), int(place[2])) if Path(place[1]).name != 'main.rs' else None
                    if not gone: break
                    trouble.append(f'{crate}/{top}, {label}, {gone}: {first_error(err)}')
                    names[:] = [n for n in names if n.split('::')[-1] != gone]
                    main()
                measure(rows, trouble, f'{crate[:-5]}::', label, cmd, to, k, done=(err,))
    show(rows, [k[0] for k in kinds], 'ns')
    print('\n'.join(trouble))


def measure(rows, trouble, prefix, label, cmd, to, k, done=None):
    err = done[0] if done else compile_(cmd, to / 'main.rs', to / f'exe{k}', '2021')
    if err: trouble.append(f'{to.name}, {label}: {first_error(err)}'); return
    try: got, bad = times_of(to / f'exe{k}')
    except subprocess.TimeoutExpired: got, bad = {}, 'timeout'
    if bad: trouble.append(f'{to.name}, {label}: {bad}')
    for n, t in got.items(): rows.setdefault(f'{prefix}{"" if prefix.endswith("::") else "/"}{n}', {})[label] = t


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == 'fetch': fetch(Path(sys.argv[2]).resolve())
    elif len(sys.argv) > 3 and sys.argv[1] in ('programs', 'functions'): globals()[sys.argv[1]](Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve(), sys.argv[4:])
    else: sys.exit(__doc__)
