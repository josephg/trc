#!/usr/bin/env python3
"""promfuzz.py COMPILER [-n FORMS] [-s SEED] [-j N] [--all] [-v]
Borrowed constants must live on (`&'static`), whatever they are and however they are written. Each fn returns a reference, which is read after the
stack was used, and that is compared with rustc's program; what rustc rejects is left out. Two tables:
 1. every value x every way to borrow it (`&V`, `ref`, patterns, methods, ..). Always all of it.
 2. every way to write a path (`::a`, `$crate::a`, `super::a`, `Self::A`, `<T as Tr>::A`, `use .. as`, `r#a`, aliases, macros by path) x what is
    around it (arithmetic, tuples, arrays, struct literals, `Some(..)`, calls) x ways to borrow. FORMS of it, 4000 if not said; --all: all."""
import argparse, collections, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument('cc'); ap.add_argument('-n', type=int, default=4000); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=3); ap.add_argument('--all', action='store_true'); ap.add_argument('-v', action='store_true')
A = ap.parse_args(); A.cc = os.path.abspath(A.cc)
CLOB = "#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }\n"
OUT = """extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: i64) { unsafe { if n < 0 { putchar(45); return num(-n); } if n > 9 { num(n / 10); } putchar(48 + (n % 10) as i32); } } fn out(i: i32, x: i32) { num(i as i64); unsafe { putchar(32); } num(x as i64); unsafe { putchar(10); } }
"""
DEFS = '''struct P(i32, i32); struct N(i32); struct Q { a: i32, b: (i32, [i32; 2]) } enum En { A(i32), B { x: i32 } } struct Uz; const IX: usize = 1; #[derive(Clone, Copy)] enum Ez { A, B = 9 } type Al = i64; const KEZ: Ez = Ez::B;
const K: i32 = 21; const KP: P = P(22, 23); const KA: [i32; 3] = [24, 25, 26]; const KQ: Q = Q { a: 27, b: (28, [29, 30]) }; const KR: &i32 = &31; const KN: Option<i32> = Some(32); static ST: i32 = 33; const KE: En = En::B { x: 34 };
trait Tr { const C: i32; const D: P = P(41, 42); const F: [i32; 2] = [Self::C, 43]; } impl Tr for u8 { const C: i32 = 44; } impl Tr for u16 { const C: i32 = 45; const D: P = P(46, 47); } struct G<T>(T); impl<T: Tr> G<T> { const X: i32 = T::C + 1; const Y: P = P(T::C, 48); } impl N { const M: i32 = 49; const MM: i32 = -1; const Z: Self = N(50); fn sf() -> &'static N { Self(5).nn() } fn nn(&self) -> &N { self } fn r(&self) -> &i32 { &self.0 } } impl P { fn r(&self) -> &i32 { &self.1 } } impl Q { fn r(&self) -> &i32 { &self.a } }
trait Ar { fn me(&self) -> &Self { self } } impl<T> Ar for T {} macro_rules! m { ($e:expr) => { $e } } macro_rules! mb { ($($t:tt)*) => { { $($t)* } } } const fn cf() -> i32 { 51 }
'''
VALS = ['5', '-5', 'K', 'KP.0', 'KP.1', 'KA[1]', 'KA[0]', 'KQ.b.1[1]', 'KQ.b.0', '*KR', '(5)', '(K)', '(K, 1).0', '(1, K).1', '[1, K][1]', 'P(K, 1).0', 'P(1, KP.1).1',
    'Q { a: K, b: (1, [2, 3]) }.a', 'Q { a: 1, b: (K, [2, K]) }.b.1[1]', '1 + K', '(1 + 2)', '(K + 1) * 2', 'K as i32', '7u8 as i32', '<u8 as Tr>::C', '<u8 as Tr>::D.0',
    '<u16 as Tr>::D.1', '<u8 as Tr>::F[0]', 'G::<u8>::X', 'G::<u16>::Y.0', 'G::<u16>::Y.1', 'N::M', 'N::Z.0', 'N::sf().0', '{ 5 }', '{ K }', '{ KP.0 }', '{ KP }.0',
    '({ 5 })', '{ { 5 } }', '{ KA }[1]', '{ (K, 1) }.0', 'if true { 5 } else { 6 }', 'if true { K } else { 6 }', 'match 1 { _ => K }', '{ let x = 5; x }', '{ 1; 5 }',
    'unsafe { 5 }', 'unsafe { K }', 'loop { break 5 }', 'const { 5 }', 'const { K + 1 }', 'const { P(1, 2) }.1', 'cf()', 'cf() + 1', 'm!(5)', 'm!(K)', 'm!(KP).0',
    'm!(K + 1)', 'mb!(5)', 'mb!(K)', 'mb!(KP.0)', 'mb!(let x = 4; x)', 'std::mem::size_of::<i32>() as i32', 'i32::MAX', 'u8::MAX as i32', '1 << 3', '10 / 2', '10 / K',
    '10 % N::M', '10 / (1 + 1)', '10 / -2', '10 / -1', '10 / N::MM', '10 / N::MM / 2', '1 as i64 as i32 * 2', '10 / 2 / 5', 'Ez::B as i32', 'Ez::B as i32 + 1',
    '1 + Ez::B as i32', '(Ez::B as i32) * 2', '5 as Al as i32', 'i32::max_value()', 'std::mem::align_of::<u16>() as i32', '{ 5 } + 1', '(1..5).start', 'KEZ as i32',
    'KA[K as usize - 20]', 'KA[0 + 1]', '[5; 3][1]', '[7, 8, 9][IX]', 'KA[IX]', '[7, (8, 9).1, 10,][IX]', '[7; 3][IX]', 'm!([7, 8, 9])[1]', '[[1, 2], [3, 4]][1][0]',
    '(KA)[1]', '[5; 3][K as usize - 20]', '[K; 3][2]', '(|| 5)()', 'ST', '[KP, KP][1].0', '(KP, 1).0.1', '("a", 5).1', '5 | 2', '!5', 'if K > 1 { 5 } else { 6 }']
GEN = ['T::C', 'T::D.0', 'T::F[1]', 'T::F[0]', 'T::C + 1', '(T::C, 1).0', 'P(T::C, 2).0', 'G::<T>::X', 'G::<T>::Y.0', '[T::C; 2][1]', '{ T::C }', 'm!(T::C)', 'mb!(T::C)',
    'const { T::C }', 'const { T::C + 1 }', 'const { P(T::C, 1) }.0']
WAYS = {'amp': '&{0}', 'amppar': '&({0})', 'ref': '{{ let ref x = {0}; x }}', 'tupref': '{{ let (ref x, _) = ({0}, 1); x }}',
    'nestref': '{{ let (_, P(_, ref x)) = (1, P(0, {0})); x }}', 'someref': '{{ let Some(ref x) = Some({0}) else {{ return &1 }}; x }}',
    'matchref': 'match ({0}) {{ ref x => x }}', 'matchtup': 'match (1, {0}) {{ (1, ref x) => x, _ => &1 }}', 'iflet': 'if let ref x = ({0}) {{ x }} else {{ &1 }}',
    'auto': '({0}).me()', 'ampidx': '&[{0}, 1][0]', 'ampfld': '&P({0}, 1).0', 'innerref': '{{ let &(ref x, _) = &({0}, 1); x }}',
    'bindmode': '{{ let (x, _) = &({0}, 1); x }}', 'matchmode': 'match &(1, Some({0})) {{ (1, Some(x)) => x, _ => &1 }}', 'ampamp': '*&&{0}',
    'let': '{{ let r = &{0}; r }}', 'lettup': '{{ let r = (1, &{0}); r.1 }}', 'slice': '{{ let r: &[i32] = &[1, {0}]; &r[1] }}',
    'arrit': '[{0}, 2].iter().next().unwrap()', 'asref': 'Some({0}).as_ref().unwrap()', 'mbrf': 'mb!(&{0})', 'opt': 'Some(&{0}).unwrap()',
    'arg': 'std::convert::identity(&{0})', 'block': '{{ &{0} }}', 'ifb': 'if K > 3 {{ &{0} }} else {{ &1 }}', 'struct': '(P(1, 2), &{0}).1'}
# The second table. The fns are in a module of their own; `Self` paths are in an impl, those of a trait in a method that it provides.
DEFS2 = '''
pub mod up { pub const K: i32 = 21; pub const Z: i32 = -1; pub const KP: (i32, i32) = (22, 23); pub const KA: [i32; 3] = [24, 25, 26]; pub const ON: Option<i32> = Some(28); #[derive(Clone, Copy)] pub struct P(pub i32, pub i32); pub struct Q { pub a: i32, pub b: [i32; 2] } pub enum E { A(i32), B { x: i32 } }
  pub const PP: P = P(31, 32); pub const r#type: i32 = 33; pub struct G<T>(pub T); impl<T> G<T> { pub const N: i32 = 34; pub const S: i32 = std::mem::size_of::<T>() as i32; } pub struct W<const N: i32>; impl<const N: i32> W<N> { pub const V: i32 = N + 1; }
  pub trait Tr { const C: i32; const D: i32 = 36; const T: (i32, i32) = (Self::C, 37); } impl Tr for u8 { const C: i32 = 38; } impl Tr for P { const C: i32 = 39; const D: i32 = 40; } impl P { pub const M: i32 = 41; pub const T: (i32, i32) = (42, 43); }
  #[macro_export] macro_rules! mk { () => { $crate::up::K } } #[macro_export] macro_rules! mp { ($e:expr) => { $crate::up::P($e, 1) } } #[macro_export] macro_rules! mq { ($e:expr) => { $crate::up::Q { a: $e, b: [1, 2] } } } #[macro_export] macro_rules! id { ($e:expr) => { $e } } #[macro_export] macro_rules! some { ($e:expr) => { ::core::option::Option::Some($e) } }
  macro_rules! arr { ($($e:expr),*) => { [$($e),*] } } pub(crate) use arr; pub(crate) use id as same; pub type AP = P; pub mod r#mod { pub const K: i32 = 44; } }
pub const K: i32 = 45; pub const I: usize = 1;
'''
HEAD = "use super::*; use super::up::{self, K as UK, P, Q, E, Tr, G, W, P as UP, E as UE, KA as r#fn}; use super::up as uu; type AE = up::E; type AQ = up::Q; type AP = up::P; const K: i32 = 46; const OWN: i32 = 47; use crate::up::E::A as EA;\n"
PATHS = ['K', 'self::K', 'super::K', 'crate::K', 'super::up::K', 'crate::up::K', 'up::K', 'uu::K', 'self::uu::K', 'UK', 'r#K', 'self::r#OWN', 'up::r#type', 'crate::up::r#mod::K', 'crate::up::KP.1', 'super::up::KA[1]', 'up::KA[super::I]', 'r#fn[2]', 'crate::up::PP.0', 'P::M', 'UP::M', 'AP::M', 'up::AP::M', 'crate::up::P::T.0',
    '<P>::M', '<crate::up::P>::M', '<u8 as Tr>::C', '<u8 as crate::up::Tr>::C', '<u8 as super::up::Tr>::D', '<u8 as Tr>::T.0', '<UP as Tr>::C', 'P::C', 'AP::D', '<P as up::Tr>::T.1', 'G::<u8>::N', 'up::G::<u16>::S', '<up::G<u32>>::S', '<crate::up::W<5>>::V', 'W::<6>::V', 'up::W::<{ 3 + 4 }>::V', 'crate::mk!()', 'mk!()', 'crate::id!(crate::K)', 'up::same!(5)', 'crate::up::arr![4, 5][1]',
    'crate::mp!(6).0', 'crate::mq!(super::K).a', '<i32>::MAX', 'i32::MIN', '::core::mem::size_of::<u16>() as i32', '::std::mem::align_of::<u32>() as i32', 'crate::up::Z', 'self::up::ON.is_some() as i32']
SELFS = ['Self::M', 'Self::T.1', 'Self::C', 'Self::D', '<Self>::M', '<Self as Tr>::C', '<Self as crate::up::Tr>::T.0', 'Self(7, 8).1', 'Self(Self::M, 1).0']
TRAITS = ['Self::C', 'Self::D', 'Self::T.0', '<Self as Tr>::C', '<Self as super::up::Tr>::T.1', '<Self>::C']
AROUND = ['{0}', '({0})', '1 + {0}', '{0} - 1', '-({0} / 2)', '100 / {0}', '100 % ({0})', '{0} / -2', '{0} / super::up::Z', '{0} as i64 as i32', '!{0}', '({0}, 1).0', '(1, ({0}, 2)).1.0', '[1, {0}][1]', '[1, {0}][super::I]', '[{0}; 2][1]', 'crate::up::P({0}, 1).0', 'UP(1, {0}).1', '(self::P(1, {0})).1', 'crate::up::Q {{ a: {0}, b: [1, 2] }}.a', 'AQ {{ a: 1, b: [2, {0}] }}.b[1]', 'uu::Q {{ b: [{0}; 2], a: 3 }}.b[0]',
    'crate::mp!({0}).0', 'crate::mq!({0}).a', 'mp!({0}).0', 'crate::id!({0})', 'up::same!({0} + 1)', 'crate::up::arr![1, {0}][1]', '{{ {0} }}', 'unsafe {{ {0} }}', 'const {{ {0} }}', 'match _x {{ _ => {0} }}', '::std::convert::identity({0})', 'UP({0}, 2).clone().0']
WAYS2 = {k: WAYS[k] for k in ('amp', 'ref', 'matchref', 'auto', 'ampamp', 'let', 'slice', 'arrit', 'asref', 'tupref', 'innerref')} | {
    'some': '{{ let ::std::option::Option::Some(ref x) = ::std::option::Option::Some({0}) else {{ return &1 }}; x }}', 'some!': '{{ let Some(ref x) = crate::some!({0}) else {{ return &1 }}; x }}', 'someamp': 'match &::core::option::Option::Some({0}) {{ Some(x) => x, _ => &1 }}',
    'alias': '{{ let AE::A(ref x) = AE::A({0}) else {{ return &1 }}; x }}', 'aliasamp': 'match &crate::up::E::B {{ x: {0} }} {{ up::E::B {{ x }} => x, _ => &1 }}', 'use': 'match &EA({0}) {{ UE::A(x) => x, _ => &1 }}', 'method': '&crate::up::P({0}, 5).0', 'macamp': 'crate::id!(&{0})', 'struct': '(crate::up::P(1, 2), &{0}).1'}
class Form(collections.namedtuple('Form', 'kind way value expr')): pass
def table1(): return [Form(g, n, v, t.format(v)) for g, vs in ((0, VALS), (1, GEN)) for v in vs for n, t in WAYS.items()]
def table2(): return [Form(g, n, a.format(p), t.format(a.format(p))) for g, ps in ((2, PATHS), (3, SELFS), (4, TRAITS)) for p in ps for a in AROUND for n, t in WAYS2.items()]
def program(xs, second):
    body, calls = [], []
    for i, x in xs:
        f = f"fn f{i}{'<T: Tr>' if x.kind == 1 else ''}() -> &'static i32 {{ {x.expr} }}"
        if second: f = {2: 'pub ' + f, 3: 'impl P { pub ' + f + ' }', 4: f'pub trait T{i}: Tr {{ ' + f + f' }} impl<X: Tr> T{i} for X {{}}'}[x.kind]
        body.append(f)
        one = lambda c: f"let r = {c}(); let s = clob(); out({i}, *r);"
        calls.append(' '.join(map(one, {0: [f'f{i}'], 1: [f'f{i}::<u8>', f'f{i}::<u16>'], 2: [f'w::f{i}'], 3: [f'up::P::f{i}'], 4: [f'<u8 as w::T{i}>::f{i}', f'<up::P as w::T{i}>::f{i}']}[x.kind])))
    # Many small fns: one large takes rustc long.
    k = [calls[i:i + 50] for i in range(0, len(calls), 50)]
    end = OUT + ''.join(f"fn c{i}() {{ {' '.join('{ ' + c + ' }' for c in l)} }}\n" for i, l in enumerate(k)) + 'fn main() { ' + ' '.join(f'c{i}();' for i in range(len(k))) + ' }\n'
    top = '#![allow(warnings)] #![recursion_limit = "256"]\n' + CLOB + (DEFS2 + 'pub mod w { ' + HEAD + "trait Ar { fn me(&self) -> &Self { self } } impl<T> Ar for T {} const _x: i32 = 1;\n" if second else DEFS)
    return top + '\n'.join(body) + ('\n}\n' if second else '\n') + end, top.count('\n')
def sh(c, t=60):
    p = subprocess.run(['bash', '-c', f'ulimit -t {t}; exec "$@"', 'x'] + c, capture_output=True, text=True, errors='replace'); return p.returncode, p.stdout, p.stderr
def test(xs, second, d, name):
    n, src = len(xs), f'{d}/{name}.rs'
    def write(): s, base = program(xs, second); open(src, 'w').write(s); return base
    for _ in range(20):
        base = write(); c, _o, e = sh(['rustc', '--edition', '2021', '-A', 'warnings', '--error-format=short', '-C', 'debuginfo=0', src, '-o', src + '.r'])
        if c == 0: break
        bad = {int(m) - base - 1 for m in re.findall(re.escape(name) + r'\.rs:(\d+):\d+: error', e)}
        bad = {b for b in bad if 0 <= b < len(xs)}
        if not bad: sys.exit(f'rustc: {e[:900]}')
        xs = [x for i, x in enumerate(xs) if i not in bad]
    else: sys.exit('rustc rejects too much')
    valid, rej = len(xs), []
    while True:
        base = write(); c, _o, e = sh([A.cc, src, '-o', src + '.d'])
        if c == 0: break
        m = re.search(re.escape(name) + r'\.rs:(\d+):', e); i = int(m[1]) - base - 1 if m else -1
        if not 0 <= i < len(xs) or len(rej) > 60: rej.append((None, e[:300])); return n, valid, rej, []
        rej.append((xs[i][1], e.split('\n')[0])); del xs[i]
    if rej: sh(['rustc', '--edition', '2021', '-A', 'warnings', '-C', 'debuginfo=0', src, '-o', src + '.r'])
    (r, a, _), (q, b, _) = sh([src + '.r']), sh([src + '.d'])
    if r: sys.exit(f"rustc's program ends with {r} after {a[-20:]}")
    a, b, by = a.split('\n'), b.split('\n'), dict(xs)
    wrong = [(by[int(x.split()[0])], x, y) for x, y in zip(a, b) if x != y]
    if (r, len(a)) != (q, len(b)): wrong.append((None, f'exit {r}, {len(a)} lines', f'exit {q}, {len(b)} lines'))
    return n, valid, rej, wrong
def main():
    t2 = table2()
    if not A.all: random.seed(A.s); t2 = random.sample(t2, min(A.n, len(t2)))
    jobs = [(l, s) for t, s in ((table1(), False), (t2, True)) for l in [t[i:i + 1700] for i in range(0, len(t), 1700)]]
    with tempfile.TemporaryDirectory() as d, ThreadPoolExecutor(A.j) as ex:
        res = list(ex.map(lambda x: test(list(enumerate(x[1][0])), x[1][1], d, f'p{x[0]}'), enumerate(jobs)))
    n, valid = sum(r[0] for r in res), sum(r[1] for r in res); rej = [x for r in res for x in r[2]]; wrong = [x for r in res for x in r[3]]
    for x, m in rej[:None if A.v else 20]: print('REJECTED', f'`{x.expr}`' if x else '', m)
    for x, a, b in wrong[:None if A.v else 20]: print('WRONG', f'{x.way}: `{x.expr}`' if x else '', f'rustc {a}, derust {b}')
    print(f'{n} forms, {valid} valid in rustc: {len(rej)} rejected, {len(wrong)} wrong')
    sys.exit(bool(rej or wrong))
main()
