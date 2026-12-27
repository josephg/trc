#!/usr/bin/env python3
"""operandfuzz.py --cc COMPILER [-n N] [-s SEED] [-j JOBS] [--flags FLAGS] [--keep DIR]: expressions with an operand whose type is known only later, against rustc.
Program number i is one of the forms below with one of the types, without a generic fn around it or in one with one or two bounds that could tell the type. All of
them: -s 0 -n 3162. From there on they are random: a quarter is one of these, the others have some forms in one fn, whose types are told only at its end, so that
the compiler has to come back to the operators. What rustc does not take is `rejected`, and `ACCEPTED` if ours does."""
import argparse, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
ap = argparse.ArgumentParser(description=__doc__); ap.add_argument('--cc', required=True); ap.add_argument('-n', type=int, default=200); ap.add_argument('-s', type=int, default=0); ap.add_argument('-j', type=int, default=4)
ap.add_argument('--flags', default=''); ap.add_argument('--keep'); a = ap.parse_args()
pre='''#![allow(warnings)]
use std::ops::*; use std::fmt::Debug;
trait I2<T> { fn cast(self) -> T; }
macro_rules! nm { ($($t:ty)*) => { $( impl I2<$t> for i32 { fn cast(self) -> $t { self as $t } } )* } } nm! { u8 i16 u32 i64 u64 u128 i128 f32 f64 }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)] struct A(i64, i64);
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)] struct B(i64, i64, i64);
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)] struct G<T>(T, i64, i64);
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)] struct F2(f32, f32);
#[derive(Clone, PartialEq, PartialOrd, Debug, Default)] struct H(String);
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)] struct N(i32);
impl I2<A> for i32 { fn cast(self) -> A { A(self as i64, -1) } } impl I2<B> for i32 { fn cast(self) -> B { B(self as i64, -1, 77) } } impl I2<G<i32>> for i32 { fn cast(self) -> G<i32> { G(self, -1, 77) } }
impl I2<F2> for i32 { fn cast(self) -> F2 { F2(self as f32, 0.5) } } impl I2<H> for i32 { fn cast(self) -> H { H(format!("h{self}")) } } impl I2<N> for i32 { fn cast(self) -> N { N(self) } }
impl I2<&'static str> for i32 { fn cast(self) -> &'static str { &"0123456789abcdef"[self as usize..] } } impl I2<(i32, u8)> for i32 { fn cast(self) -> (i32, u8) { (self, 9) } }
macro_rules! op { ($($t:ident $f:ident $u:ident $g:ident),*) => { $(
 impl $t for A { type Output = A; fn $f(self, o: A) -> A { A(self.0 * 10 + o.0, self.1 - o.1) } } impl $u for A { fn $g(&mut self, o: A) { *self = A(self.0 * 10 + o.0, self.1 - o.1); } }
 impl $t for B { type Output = B; fn $f(self, o: B) -> B { B(self.0 * 10 + o.0, self.1 - o.1, self.2 + o.2) } } impl $u for B { fn $g(&mut self, o: B) { *self = B(self.0 * 10 + o.0, self.1 - o.1, self.2 + o.2); } }
 impl<T: Copy + Add<Output = T>> $t for G<T> { type Output = G<T>; fn $f(self, o: G<T>) -> G<T> { G(self.0 + o.0, self.1 - o.1, self.2 + o.2) } } impl<T: Copy + Add<Output = T>> $u for G<T> { fn $g(&mut self, o: G<T>) { *self = G(self.0 + o.0, self.1 - o.1, self.2 + o.2); } }
 impl $t for F2 { type Output = F2; fn $f(self, o: F2) -> F2 { F2(self.0 * 10. + o.0, self.1 - o.1) } } impl $u for F2 { fn $g(&mut self, o: F2) { *self = F2(self.0 * 10. + o.0, self.1 - o.1); } }
 impl $t for H { type Output = H; fn $f(self, o: H) -> H { H(self.0 + &o.0) } } impl $u for H { fn $g(&mut self, o: H) { self.0.push_str(&o.0); } }
 impl $t for N { type Output = N; fn $f(self, o: N) -> N { N(self.0 * 10 + o.0) } } impl $u for N { fn $g(&mut self, o: N) { self.0 = self.0 * 10 + o.0; } }
)* } } op! { Add add AddAssign add_assign, Mul mul MulAssign mul_assign, Sub sub SubAssign sub_assign, BitXor bitxor BitXorAssign bitxor_assign, Shl shl ShlAssign shl_assign }
macro_rules! un { ($($t:ident)*) => { $( impl Neg for $t { type Output = $t; fn neg(self) -> $t { self * self } } impl Not for $t { type Output = $t; fn not(self) -> $t { self * self } } )* } } un! { A B F2 N }
macro_rules! u16s { ($($t:ty)*) => { $( impl I2<$t> for u16 { fn cast(self) -> $t { (self as i32).cast() } } )* } } u16s! { (i32, u8) &'static str u8 i16 u32 i64 u64 u128 i128 f32 f64 A B G<i32> F2 H N }
fn show<T: Debug>(x: T) { println!("{x:?}"); }
fn pin<T>(_: &T, _: &T) {}
fn same<T>(a: T, _: &T) -> T { a }
fn bb<T>(x: T) -> T { std::hint::black_box(x) }
use std::marker::PhantomData;
fn of<T>(_: PhantomData<T>, x: T) -> T { x }
fn told<T>(_: PhantomData<T>, _: &T) {}
'''
types={'u8':'7u8','i16':'-7i16','u32':'7u32','i64':'-7i64','u64':'1u64 << 40','u128':'5u128 << 70 | 3','i128':'-(5i128 << 70)','f32':'1.5f32','f64':'0.1f64','A':'A(4, 5)','B':'B(4, 5, 6)','G<i32>':'G(4, 5, 6)','F2':'F2(1.5, 2.5)','H':'H("x".into())','N':'N(4)',"&'static str":'"abc"','(i32, u8)':'(3, 4)'}
ex='''show(3.cast() * b);
show(3.cast() + b);
show(3.cast() ^ b);
show(3.cast() << b);
show(b * 3.cast());
show(b << 3.cast());
show(3.cast() > b);
show(3.cast() == b);
show(b < 3.cast());
let mut x = 3.cast(); x += b; show(x);
let mut x = 3.cast(); x *= b.clone(); x -= b; show(x);
let mut x = b.clone(); x += 3.cast(); show(x);
let mut x = 3.cast(); x = b; show(x);
let mut x = 3.cast(); x <<= 2; pin(&x, &b); show(x);
let x = 3.cast(); let y = 2.cast(); let z = x * y; pin(&z, &b); show(z);
let x = 3.cast(); let y = x * b.clone(); show(y);
let x = -3.cast(); pin(&x, &b); show(x);
let x = !3.cast(); pin(&x, &b); show(x);
let c = || 3.cast(); show(c() * b);
let c = |n: i32| n.cast(); let r = c(3) + b.clone(); show(r); show(c(4) == b);
let c = |x| x; show(c(3.cast()) * b);
let c = |x, y| x * y; show(c(b.clone(), b));
let c = |x, y| { let z = x; z == y }; show(c(3.cast(), b));
let v = vec![3.cast(), 4.cast()]; show(v.len()); show(v == vec![b.clone(), b]);
let v = [3.cast(), 4.cast()]; show(v[0] == b); 
let v = [3.cast(), b.clone()]; show(v[0].clone() * v[1].clone());
let t = (3.cast(), 1); pin(&t.0, &b); show(t);
let x = if bb(true) { 3.cast() } else { b.clone() }; show(x * b);
let x = match bb(1) { 1 => 3.cast(), _ => 4.cast() }; show(x * b);
let x = loop { break 3.cast(); }; show(x + b);
let x = { let y = 3.cast(); y }; show(x + b);
let o = Some(3.cast()); show(o.unwrap() * b);
let o = Some(3.cast()); if let Some(x) = o { show(x * b); }
let mut o = None; if bb(true) { o = Some(3.cast()); } show(o.unwrap() * b);
let x = Default::default(); show(x == b);
show(Default::default() == b);
let x = std::mem::take(&mut b.clone()); show(x * b);
show(same(3.cast(), &b) * b.clone());
let p = &3.cast(); show(*p == b);
let r = &mut 3.cast(); *r = b; show(&*r);
let x = 3.cast(); let q = &x; pin(q, &b); show(q);
let (x, y) = (3.cast(), 4.cast()); show(x * y == b);
let (x, y) = (3.cast(), b.clone()); show(x * y);
let mut a = [3.cast(); 2]; a[0] = b.clone(); show(a[0].clone() * b);
let mut v = Vec::new(); v.push(3.cast()); let x = v.pop().unwrap(); show(x + b);
let x = 3.cast(); let y = x; let z = y; show(z * b);
let x; if bb(true) { x = 3.cast(); } else { x = 4.cast(); } show(x * b);
let x = std::cell::Cell::new(3.cast()); let y = x.replace(b.clone()); show(y * b);
let b2 = Box::new(3.cast()); show(*b2 * b);
let f: fn(i32) -> _ = |n| n.cast(); show(f(3) * b);
let x = 3.cast(); show(((x)) * (b));
let x = (0..3).map(|i| i.cast()).fold(b.clone(), |a, c| a * c); show(x);
let mut it = (3..4).map(|i| i.cast()); show(it.next().unwrap() * b);
let x = 3.cast() * 4.cast(); pin(&x, &b); show(x);
show(3.cast() * b.clone() + b);
show(b.clone() + 3.cast() * b);
show((3.cast() + b.clone()) == b);
show(!(3.cast() == b) && (4.cast() != b));
let x = 3.cast(); let y = x + 1.cast(); pin(&b, &y); show(y);
let s = |x| { let y = x; y }; let z = s(3.cast()); pin(&z, &b); show(z);
fn g<T: Mul<Output = T> + Clone + PartialEq>(b: T) -> (T, bool, T) where i32: I2<T> { let mut x = 3.cast(); let k = x == b; let y = 4.cast() * b.clone(); if k { x = b; } (x, k, y) } show(g(b));
fn g<T: AddAssign + Clone + PartialOrd>(b: T) -> (T, bool, bool) where i32: I2<T> { let mut x = 3.cast(); x += b.clone(); let c = || 4.cast(); let k = c() < b; let q = 5.cast() > b && 6.cast() != b; (x, k, q) } show(g(b));'''.split('\n')

def wrap(kind, e, t, v):
    if kind == 0 or e.startswith('fn g'): return 'fn main() { let b: %s = %s; %s }\n' % (t, v, e)
    B=['Clone','Debug','PartialEq','PartialOrd','Default']
    def has(c): return c in e.replace('=>','').replace('&mut','')
    for c,n in ((' * ','Mul'),(' + ','Add'),(' ^ ','BitXor'),(' << ','Shl')):
        if has(c): B.append(n+'<Output = T>')
    for c,n in (('+=','AddAssign'),('*=','MulAssign'),('-=','SubAssign')):
        if has(c): B.append(n)
    if '<<= 2' in e: e=e.replace('<<= 2','<<= b.clone()'); B.append('ShlAssign')
    if '-3.cast()' in e: B.append('Neg<Output = T>')
    if '!3.cast()' in e: B.append('Not<Output = T>')
    if '[3.cast(); 2]' in e: B.append('Copy')
    e=re.sub(r'\bb\b(?!\.clone|\()','b.clone()',e)
    e=e.replace('&b.clone()','&b').replace('let b.clone()','let b')
    return 'fn gen<T: %s>(b: T) where i32: I2<T>%s { %s }\nfn main() { gen::<%s>(%s); }\n' % (' + '.join(B), ', u16: I2<T>' * (kind == 2), e, t, v)
def several(r):
    """Some forms in one fn. `p` stands for the type of the operands, and is told at the end, in any order."""
    first, body, last = '', '', []
    for j in range(r.randint(1, 5)):
        e, (t, v) = r.choice(plain), r.choice(likely)
        first += f' let p{j} = PhantomData; let b{j}: {t} = {v};'
        e = re.sub(r'(?<![\w.])(?:\d|[ni])\.cast\(\)|Default::default\(\)', lambda m: f'of(p{j}, {m[0]})', e)
        body += f'    {{ let b = b{j}.clone(); {e} }}\n'
        last.append(f' told(p{j}, &b{j});')
    r.shuffle(last)
    return f'fn main() {{\n   {first}\n{body}   {"".join(last)}\n}}\n'
# Those that rustc takes so: `-x` and `!x` need the type at once, and a fn pointer has no closure that uses `p`.
plain = [e for e in ex if not re.search(r'^fn g|= [-!]3|fn\(i32\)', e)]
likely = [x for x in types.items() if x[0] not in ('(i32, u8)', "&'static str")] # these two have no operators
all_ = [(k, e, t, v) for k in range(3) for e in ex for t, v in types.items()]
random.Random(1).shuffle(all_)
F = a.flags.split()
def run(i):
    r = random.Random(i); n = os.path.join(T, f'o{i}')
    if i >= len(all_) and r.random() < .75: text = several(r)
    else: text = wrap(*(all_[i] if i < len(all_) else r.choice(all_)))
    src = pre + text
    open(n + '.rs', 'w').write(src)
    if subprocess.run(['rustc', '--edition', '2021', '-A', 'warnings', '-C', 'overflow-checks=on', '-C', 'debuginfo=0', n + '.rs', '-o', n + '.r'], capture_output=True, timeout=100).returncode:
        if subprocess.run([a.cc, *F, '--edition', '2021', n + '.rs', '-o', n + '.d'], capture_output=True, timeout=100).returncode == 1: return 'rejected', ''
        return 'ACCEPTED', f'{i}: {text}'
    def out(f):
        try: r = subprocess.run([f], capture_output=True, timeout=10)
        except subprocess.TimeoutExpired: return 'HANG', 0
        return r.stdout, r.returncode != 0
    want = out(n + '.r'); c = subprocess.run([a.cc, *F, '--edition', '2021', n + '.rs', '-o', n + '.d'], capture_output=True, timeout=100)
    got = out(n + '.d') if c.returncode == 0 else c.stderr.decode()[:200]
    for f in ('.r', '.d'):
        if os.path.exists(n + f): os.remove(n + f)
    if got == want: return 'ok', ''
    if a.keep: os.makedirs(a.keep, exist_ok=True); open(f'{a.keep}/operand_{i}.rs', 'w').write(src)
    return 'COMPILE' if c.returncode else 'DIFF', f'{i}: {text}\n    rustc: {want}; ours: {got}'
with tempfile.TemporaryDirectory() as T, ThreadPoolExecutor(a.j) as p:
    d = {}
    for k, m in p.map(run, range(a.s, a.s + a.n)):
        d[k] = d.get(k, 0) + 1
        if m: print(m)
    print(d)
sys.exit(bool(d.keys() - {'ok', 'rejected'}) or not d.get('ok'))
