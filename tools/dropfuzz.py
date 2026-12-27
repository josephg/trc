#!/usr/bin/env python3
"""dropfuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--tmp DIR] [--keep] [--let-else] [--core] [--labels] [--box [--rc]] [--half] [--macros] [--unwind] [--edition E]
Random programs about what is dropped when: moves of variables and their parts, conditional initialisation, temporaries, patterns,
closures, and every way out of a scope; a third of them end in a fn that cannot return, only panic. All are accepted by rustc, whose output is compared with that of COMPILER."""
import re, argparse, copy, os, random, signal, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import borrowcheck
import rustversion  # rustc of the version that we follow

HEAD = '''extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn say(n: i32) { ch(46); num(n); ch(32); }
static mut SEED: u32 = 0;
fn c() -> bool { unsafe { SEED = SEED.wrapping_mul(1103515245).wrapping_add(12345); SEED >> 16 & 1 == 1 } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); ch(32); } }
struct P { a: D, b: D }
struct G<T> { x: T, n: i32, y: D }
struct O { d: D, e: P }
impl Drop for O { fn drop(&mut self) { ch(79); num(self.d.0); ch(32); self.e.a = mk(900); } }
struct H<T> { t: T }
impl<T> Drop for H<T> { fn drop(&mut self) { ch(72); ch(32); } }
enum E { A(D), B(P, i32), C }
enum Opt<T> { None, Some(T) }
trait Val { fn v(&self) -> i32; fn me(self) -> Self where Self: Sized; fn eat(self) where Self: Sized { ch(101); } }
impl Val for D { fn v(&self) -> i32 { self.0 } fn me(self) -> D { self } }
impl Val for P { fn v(&self) -> i32 { self.a.0 + self.b.0 } fn me(self) -> P { P { b: self.b, a: self.a } } }
impl Val for (D, P) { fn v(&self) -> i32 { self.0.v() + self.1.v() } fn me(self) -> (D, P) { let (a, b) = self; (a, b) } }
impl<T: Val> Val for G<T> { fn v(&self) -> i32 { self.x.v() + self.n } fn me(self) -> G<T> { if self.n > 50 { return G { n: 1, ..self }; } self } }
impl Val for O { fn v(&self) -> i32 { self.d.0 } fn me(self) -> O { self } fn eat(self) { let _x = &self.e; ch(111); } }
impl<T: Val> Val for H<T> { fn v(&self) -> i32 { self.t.v() } fn me(self) -> H<T> { self } }
impl Val for E { fn v(&self) -> i32 { match self { E::A(d) => d.0, E::B(p, n) => p.v() + *n, E::C => 0 } } fn me(self) -> E { match self { E::A(d) => E::A(d), x => x } } }
impl<T: Val> Val for Opt<T> { fn v(&self) -> i32 { match self { Opt::Some(x) => x.v(), _ => 7 } } fn me(self) -> Opt<T> { if let Opt::Some(x) = self { Opt::Some(x) } else { Opt::None } } }
impl Val for [D; 2] { fn v(&self) -> i32 { self[0].0 - self[1].0 } fn me(self) -> [D; 2] { self } }
fn mk(n: i32) -> D { ch(109); num(n); ch(32); D(n) }
fn none<T>() -> Opt<T> { Opt::None }
fn id<T>(x: T) -> T { x }
fn sink<T>(_: T) { ch(115); }
fn fst<T, U>(a: T, _b: U) -> T { ch(102); a }
fn snd<T, U>(_: T, b: U) -> U { b }
fn either<T>(a: T, b: T) -> T { if c() { a } else { b } }
fn swap<T>(p: &mut T, x: T) { *p = x; }
fn call<T, F: FnOnce() -> T>(f: F) -> T { ch(99); f() }
fn call_mut<F: FnMut()>(mut f: F) { f(); f(); }
struct Op<T>(T);
impl<T, U> std::ops::Add<U> for Op<T> { type Output = T; fn add(self, _: U) -> T { ch(43); self.0 } }
impl<T, U> std::ops::Shl<U> for Op<T> { type Output = U; fn shl(self, u: U) -> U { ch(60); u } }
impl<T, U> std::ops::AddAssign<U> for Op<T> { fn add_assign(&mut self, _: U) { ch(61); } }
impl<T, U> std::ops::Index<U> for Op<T> { type Output = T; fn index(&self, _: U) -> &T { ch(35); &self.0 } }
impl<T, U> PartialEq<Op<U>> for Op<T> { fn eq(&self, _: &Op<U>) -> bool { ch(63); c() } }
// Loops that would never end panic, whatever is said of overflow.
fn up(n: i32) -> i32 { if n > 40 { panic!(); } n + 1 }
fn less(n: i32) -> i32 { if n == 0 { panic!(); } n - 1 }
fn look<T: Val>(x: &T) -> i32 { say(x.v()); x.v() }
'''
CORE_HEAD = '''struct It<F> { n: i32, f: F, _d: D }
impl<T, F: FnMut(i32) -> T> Iterator for It<F> { type Item = T; fn next(&mut self) -> Option<T> { if self.n == 0 { return None; } self.n -= 1; Some((self.f)(self.n)) } }
struct W(D);
impl From<D> for W { fn from(d: D) -> W { ch(87); W(d) } }
fn res<T>(x: T, n: i32) -> Result<T, D> { if c() { Ok(x) } else { Err(mk(n)) } }
fn opt<T>(x: T) -> Option<T> { if c() { Some(x) } else { None } }
'''
# With --macros: those of core around operands that move. What `Eq` holds is equal to all, what `Ne` holds to nothing.
MAC_HEAD = '''struct Eq<T>(T); struct Ne<T>(T); struct Out;
impl<T: Val, U: Val> PartialEq<Eq<U>> for Eq<T> { fn eq(&self, o: &Eq<U>) -> bool { look(&self.0); look(&o.0); true } }
impl<T: Val, U: Val> PartialEq<Ne<U>> for Ne<T> { fn eq(&self, o: &Ne<U>) -> bool { look(&self.0); look(&o.0); false } }
impl<T: Val> std::fmt::Debug for Eq<T> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "<{}>", self.0.v()) } }
impl<T: Val> std::fmt::Debug for Ne<T> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "<{}>", self.0.v()) } }
impl std::fmt::Write for Out { fn write_str(&mut self, s: &str) -> std::fmt::Result { for b in s.as_bytes() { ch(*b as i32); } Ok(()) } }
'''
MACROS = False
# What can be read, borrowed or assigned to: also below types with a `drop`, out of which nothing can be moved.
READS = {'D': [('0', 'i32')], 'P': [('a', 'D'), ('b', 'D')], 'O': [('d', 'D'), ('e', 'P')], 'H<P>': [('t', 'P')], '(D, P)': [('0', 'D'), ('1', 'P')], 'G<D>': [('x', 'D'), ('y', 'D')], 'G<P>': [('x', 'P'), ('y', 'D')], 'G<(D, P)>': [('x', '(D, P)'), ('y', 'D')]}
PARTS = {'P': [('a', 'D'), ('b', 'D')], '(D, P)': [('0', 'D'), ('1', 'P')], 'G<D>': [('x', 'D'), ('y', 'D')], 'G<P>': [('x', 'P'), ('y', 'D')], 'G<(D, P)>': [('x', '(D, P)'), ('y', 'D')]}
TYPES = ['D', 'D', 'D', 'P', 'P', '(D, P)', 'G<D>', 'G<P>', 'G<(D, P)>', 'O', 'H<P>', 'E', 'E', 'Opt<D>', 'Opt<P>', '[D; 2]']

# An allocator that counts. `live` prints how many blocks there are more than at `at`, and if none, whether each was freed as what and where it was made.
ALLOC = '''struct Al; static mut LIVE: [u64; 2] = [0; 2]; #[global_allocator] static AL: Al = Al;
fn mix(p: *mut u8, l: std::alloc::Layout) -> u64 { (p as usize as u64).wrapping_mul(l.size() as u64 * 64 + l.align() as u64 + 1) }
unsafe impl std::alloc::GlobalAlloc for Al {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { unsafe { let p = std::alloc::GlobalAlloc::alloc(&std::alloc::System, l); LIVE[0] = LIVE[0].wrapping_add(1); LIVE[1] = LIVE[1].wrapping_add(mix(p, l)); p } }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { unsafe { LIVE[0] = LIVE[0].wrapping_sub(1); LIVE[1] = LIVE[1].wrapping_sub(mix(p, l)); std::alloc::GlobalAlloc::dealloc(&std::alloc::System, p, l) } }
}
fn live(at: [u64; 2]) { unsafe { let mut n = LIVE[0].wrapping_sub(at[0]); putchar(if n != 0 { 35 } else if LIVE[1] == at[1] { 61 } else { 33 }); while n != 0 { putchar(48 + (n % 10) as i32); n /= 10; } } }
'''
# With --box, and `Vec`: out of a box its content can be moved, whole or in parts.
# With --rc also counted ones.
RC_HEAD = '''use std::{rc::{Rc, Weak}, sync::Arc};
impl Val for Rc<D> { fn v(&self) -> i32 { self.0 + Rc::strong_count(self) as i32 } fn me(self) -> Rc<D> { let w = Rc::downgrade(&self); if c() { let r = self.clone(); drop(self); say(w.upgrade().map_or(-1, |x| x.v())); return r; } if c() { drop(w); return match Rc::try_unwrap(self) { Ok(d) => { ch(61); Rc::new(d) } Err(r) => r }; } if c() { drop(self); say(w.upgrade().is_none() as i32); return Rc::new(mk(810)); } self } fn eat(self) { if let Some(d) = Rc::into_inner(self) { say(d.0); } } }
impl Val for Arc<P> { fn v(&self) -> i32 { self.a.0 - self.b.0 } fn me(mut self) -> Arc<P> { if let Some(p) = Arc::get_mut(&mut self) { p.a = mk(820); } let l = [self.clone(), self]; if c() { let [a, _b] = l; a } else { l.into_iter().last().unwrap() } } }
struct Node { d: D, up: Weak<Node>, kids: std::cell::RefCell<Vec<Rc<Node>>> }
fn rn(r: Rc<D>) -> i32 { let n = r.v(); let top = Rc::new_cyclic(|w| Node { d: mk(830), up: w.clone(), kids: Default::default() }); for i in 0..2 { let k = Rc::new(Node { d: mk(831 + i), up: Rc::downgrade(&top), kids: Default::default() }); top.kids.borrow_mut().push(k); }
    let k = top.kids.borrow()[1].clone(); if c() { drop(top); say(k.up.upgrade().is_none() as i32); return n + k.d.0; } let u = k.up.upgrade().unwrap(); drop(top); say(Rc::weak_count(&u) as i32); if c() { let l = std::mem::take(&mut *u.kids.borrow_mut()); say(l.len() as i32); } n + u.d.0 }
'''
BOX_HEAD = '''impl<T: Val> Val for Box<T> { fn v(&self) -> i32 { (**self).v() } fn me(self) -> Box<T> { if self.v() > 60 { return Box::new((*self).me()); } self } }
trait Any_ { fn w(&self) -> i32; fn eaten(self: Box<Self>) -> i32; }
impl<T: Val> Any_ for T { fn w(&self) -> i32 { self.v() } fn eaten(self: Box<Self>) -> i32 { let x = *self; x.v() } }
impl Val for Vec<D> { fn v(&self) -> i32 { let mut n = self.len() as i32; for x in self { n += x.0; } n } fn me(mut self) -> Vec<D> { if self.len() > 1 { let x = self.remove(0); self.push(x); } if c() { self.pop(); } if c() { self.insert(0, mk(800)); } if c() { return self.into_iter().rev().collect(); } self } fn eat(self) { for x in self { if x.0 % 2 == 0 { break; } } } }
fn dy<'a, T: Val + 'a>(b: Box<T>) -> i32 { let d: Box<dyn Any_ + 'a> = b; if c() { d.eaten() } else { d.w() } }
struct Q<'a> { n: D, o: Box<dyn Any_ + 'a>, s: Box<[D]> }
fn dc<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let mut d: Box<dyn Any_ + 'a> = b; let f = || d.w(); let mut n = f(); if c() { let g = || { let h = || d.w() + f(); h() }; n += g(); }
    if c() { let mut k = || d = Box::new(mk(701)); k(); if c() { k(); } } if c() { let m = move || d.w(); n + m() } else if c() { call(|| d.eaten()) } else { n } }
fn dd<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let d: Box<dyn Any_ + 'a> = Box::new(b); let e = Box::new(d); let f = || e.w(); let n = f(); if c() { return call(move || e.eaten()); } if c() { let d = *e; return n + (|| d.w())(); } n }
fn dq<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let mut q = Q { n: mk(702), o: if c() { b } else { Box::new(b) }, s: if c() { Box::new([mk(703), mk(704)]) } else { Box::new([]) } };
    let f = || q.o.w() + q.s.len() as i32 + q.n.0; let n = f(); { let r = &q; let g = || r.o.w() + (|| r.s.len() as i32)(); say(g()); }
    if c() { let mut g = || { for x in q.s.iter_mut() { *x = mk(705); } q.o = Box::new(mk(706)); }; g(); }
    if c() { let g = move || q.o.w() + n; g() } else if c() { let g = || { let o = q.o; o.eaten() }; g() } else { n } }
fn dt<'a, T: Val + 'a>(b: Box<T>) -> i32 { let d: Box<dyn Two + 'a> = Box::new((mk(707), b)); let f = || d.two(); f() + d.two() }
trait Two { fn two(&self) -> i32; }
impl<T: Val> Two for (D, T) { fn two(&self) -> i32 { self.0.0 + self.1.v() } }
'''
# With --half: ways out of the middle of whatever is being built, blocks whose value leaves a box that dies with them, conditions known at compile time, larger values.
HALF_HEAD = '''struct L { d: D, w: [u64; 4], e: D }
impl Val for L { fn v(&self) -> i32 { self.d.0 + self.w[0] as i32 + self.w[1] as i32 + self.w[2] as i32 + self.w[3] as i32 - 4 * self.w[3] as i32 + self.e.0 } fn me(self) -> L { L { e: self.e, ..L { d: self.d, w: self.w, e: mk(710) } } } }
fn ld(n: i32) -> L { L { d: mk(n), w: [n as u64; 4], e: D(3) } }
impl Val for bool { fn v(&self) -> i32 { *self as i32 } fn me(self) -> bool { self } }
const YES: bool = true; const NO: bool = !YES;
fn h1<T>(a: T, b: T, d: T) -> (T, T) { (a, { if c() { return (b, d); } d }) }
fn h2<T>(a: T, b: T, d: T) -> G<T> { G { x: a, n: 1, y: { if c() { return G { y: mk(711), n: 2, x: b }; } 'q: { G { x: d, n: 3, y: if c() { break 'q mk(712) } else { mk(713) } }.y } } } }
fn h3<T>(a: T, b: T, d: T) -> [T; 2] { let x = 'q: { [a, if c() { break 'q [b, d] } else { d }] }; x }
fn h4<T>(a: T) -> T { let b = Box::new(a); { { *b } } }
fn h5<T>(a: T) -> (T, D) { let b = Box::new((a, mk(714))); if c() { { let q = 1; { *b } } } else { let d = b.1; (b.0, d) } }
fn h6<T>(a: T, b: T) -> Option<(T, T)> { let mut x = Some((a, opt(b)?)); let y = loop { break { let k = Box::new(x.take()?); { *k } }; }; Some((y.0, { if c() { return None; } y.1 })) }
'''
HALF = False
BOXED = ['P', '(D, P)', 'G<D>']
# Types that others are coerced to where they are expected, see `Gen.coerced`: the fn that uses one up, and what is around it and what becomes it.
UNSIZED = {'Box<dyn Any_>': ('u0', ['Box<%s>' % t for t in BOXED]), 'Box<[D]>': ('u1', ['Box<[D; 2]>'])}
UNSIZED_RC = {'Rc<dyn Any_>': ('u2', ['Rc<D>']), 'Rc<[D]>': ('u3', ['Rc<[D; 2]>']), 'Arc<dyn Any_>': ('u4', ['Arc<P>'])}
COERCE_HEAD = '''fn u0(x: Box<dyn Any_>) -> i32 { if c() { x.eaten() } else { x.w() } }
fn u1(x: Box<[D]>) -> i32 { let n = x.len() as i32; if c() { let mut v = x.into_vec(); let y = v.pop().unwrap(); return y.0 + v.len() as i32; } n + x[1].0 }
struct Fd<T> { n: D, o: T }
impl<T> Fd<T> { fn new(n: i32, o: T) -> Fd<T> { Fd { n: mk(n), o } } }
'''
COERCE_RC = '''fn u2(x: Rc<dyn Any_>) -> i32 { let y = x.clone(); drop(x); y.w() + Rc::strong_count(&y) as i32 }
fn u3(x: Rc<[D]>) -> i32 { let y = x.clone(); if c() { drop(x); } y[0].0 + y.len() as i32 + Rc::strong_count(&y) as i32 }
fn u4(x: Arc<dyn Any_>) -> i32 { let y = x.clone(); drop(y); x.w() + Arc::strong_count(&x) as i32 }
'''
BOX = False; RC = False
CORE = False # `for` over iterators, `?`: with our core
LABELS = False # labelled blocks
LET_ELSE = False # without it, a seed means the same program as before
class Gen:
    def __init__(s, seed):
        s.r = random.Random(seed); s.n = 0; s.vars = []; s.loops = []; s.ret = None; s.dead = False; s.fuel = 0; s.lab = 0; s.base = 0; s.tries = ''
    def fresh(s): s.n += 1; return s.n
    def pick(s, l): return s.r.choice(l)
    def p(s, x): return s.r.random() < x
    # ---- states: True there, False (maybe) not, or a dict per part
    def full(s, st): return st is True or isinstance(st, dict) and all(s.full(x) for x in st.values())
    def places(s, ty=None):
        out = []
        def go(path, t, st):
            if s.full(st):
                if ty is None or t == ty: out.append((path, t))
            if t in PARTS and st is not False:
                for f, ft in PARTS[t]: go(path + (f,), ft, True if st is True else st[f])
        for i, v in enumerate(s.vars): go((i,), v[1], v[2])
        return out
    def put(s, path, val):
        def go(t, st, p):
            if not p: return val
            st = {f: True for f, _ in PARTS[t]} if st is True else dict(st)
            st[p[0]] = go(dict(PARTS[t])[p[0]], st[p[0]], p[1:]); return st
        v = s.vars[path[0]]; v[2] = go(v[1], v[2], path[1:])
    def name(s, path): return '.'.join([s.vars[path[0]][0]] + list(path[1:]))
    def snap(s): return [v[2] for v in s.vars]
    def load(s, st):
        for v, x in zip(s.vars, st): v[2] = x
    @staticmethod
    def meet(a, b):
        if a is False or b is False: return False
        if a is True and b is True: return True
        if a is True: a = {k: True for k in b}
        if b is True: b = {k: True for k in a}
        return {k: Gen.meet(a[k], b[k]) for k in a}
    def merge(s, sts):
        """Continues after branches that ended in these states (None: never)."""
        sts = [x for x in sts if x is not None]
        if not sts: s.dead = True; return
        s.dead = False
        r = sts[0]
        for x in sts[1:]: r = [Gen.meet(a, b) for a, b in zip(r, x)]
        s.load(r[:len(s.vars)])
    def branches(s, fs):
        start = s.snap(); ends = []; out = []
        for f in fs:
            s.load(start); s.dead = False; n = len(s.vars)
            out.append(f()); del s.vars[n:]
            ends.append(None if s.dead else s.snap())
        s.merge(ends); return out
    # ---- expressions
    def bool(s, d):
        k = s.r.random(); e = lambda: s.bool(d - 1)
        if d <= 0 or s.fuel < 0 or s.dead or k < .2: return s.pick(['c()', 'c()', 'true', 'false', 'YES', 'NO', 'cfg!(all())' if CORE else 'YES', '(1 > 2)', '!NO'])
        if k < .6:
            a = s.pick(['true', 'false', 'YES', 'NO', e()]); st = s.snap(); b = s.exit() if s.p(.15) and not s.dead else e() if s.p(.7) else '(%s > 9)' % s.scalar(d - 1)
            s.merge([st, None if s.dead else s.snap()]); return f'({a} {s.pick(["&&", "||"])} {b})'
        if k < .7: return f'!{e()}'
        if k < .8: return s.closure('bool', d)
        if k < .9: return f'call({s.pick(["", "move "])}|| {s.pick(["true ||", "false &&", "YES ||", "NO &&", "c() ||"])} {s.pick(["c()", "D(715).0 == 1", "mk(716).v() == 716", "NO"])})'
        a, b = s.branches([lambda: s.block('bool', d - 1), lambda: s.block('bool', d - 1)]); return f'(if {s.pick(["true", "false", "YES", "c()", "true || c()", "false && c()"])} {a} else {b})'
    def ctor(s, ty, d):
        first = [True]
        def e(t):
            if HALF and not first.pop() if first else HALF:
                if d > 0 and not s.dead and s.p(.4): return s.other(t, d)
            return s.expr(t, d - 1)
        n = s.fresh()
        if ty == 'L': return f'ld({n})' if s.p(.3) else 'L { d: %s, w: [%d; 4], e: %s }' % (e('D'), n, e('D')) if s.p(.7) else 'L { d: %s, ..%s }' % (e('D'), e('L'))
        if ty == 'bool': return s.bool(d - 1)
        if ty == 'D': return s.pick([f'mk({n})', f'D({n})', f'mk({n})'])
        if ty == 'P':
            if d > 0 and s.p(.2): a = e('D'); b = e('P'); return s.pick(['P { a: %s, ..%s }']) % (a, b)
            if s.p(.3): return 'P { b: %s, a: %s }' % (e('D'), e('D'))
            return 'P { a: %s, b: %s }' % (e('D'), e('D'))
        if ty == '(D, P)': return '(%s, %s)' % (e('D'), e('P'))
        if ty[0] == 'G':
            t = ty[2:-1]
            if d > 0 and s.p(.2): return 'G { x: %s, ..%s }' % (e(t), e(ty))
            return 'G { x: %s, n: %d, y: %s }' % (e(t), n, e('D'))
        if ty == 'O': return 'O { d: %s, e: %s }' % (e('D'), e('P'))
        if ty == 'H<P>': return 'H { t: %s }' % e('P')
        if ty == 'E':
            k = s.r.randrange(5)
            return 'E::C' if k == 0 else 'E::B(%s, %d)' % (e('P'), n) if k < 3 else 'E::A(%s)' % e('D')
        if ty[:4] == 'Opt<': return f'none::<{ty[4:-1]}>()' if s.p(.3) else 'Opt::Some(%s)' % e(ty[4:-1])
        if ty == '[D; 2]': return '[%s, %s]' % (e('D'), e('D'))
        if ty[:6] in ('Result', 'Option'): t = ty[7:-1] if ty[0] == 'O' else ty[7:-4]; return ('Some(%s)' if ty[0] == 'O' else 'Ok(%s)') % e(t)
        if ty[:4] == 'Box<': return 'Box::new(%s)' % e(ty[4:-1])
        if ty[:3] == 'Rc<': return 'Rc::new(%s)' % e(ty[3:-1])
        if ty == 'Arc<P>': return 'Arc::new(%s)' % e('P')
        if ty == 'Vec<D>': return s.pick(['Vec::new()', 'vec![%s]' % s.leaf('D')]) if s.p(.3) else 'vec![%s, %s, %s]' % (e('D'), e('D'), e('D'))
        if ty == '()': return '()'
        if ty == 'i32': return str(n)
        raise Exception(ty)
    def exit(s):
        """An expression of type `!`."""
        k = s.r.random()
        l = [x for x in s.loops if x is not None]
        if LABELS and l and s.loops[-1] is not None and k < .6:
            top = max([i for i, x in enumerate(l) if x.get('block')], default=-1)
            l = [x for i, x in enumerate(l) if i >= top or x['lab']]; lp = s.pick(l) if s.p(.4) else l[-1]
            if k < .4 or lp.get('block') or s.snap()[:lp['n']] != lp['start']:
                x = ' ' + s.expr(lp['ty'], 1) if lp['ty'] else ''
                if not s.dead: lp['ends'].append(s.snap()[:lp['n']])
                s.dead = True; return ('break ' + lp['lab']).strip() + x
            s.dead = True; return ('continue ' + lp['lab']).strip()
        if l and s.loops[-1] is not None and k < .6:
            lp = s.pick(l) if s.p(.3) else l[-1]
            lab = ' ' + lp['lab'] if lp['lab'] and (lp is not l[-1] or s.p(.3)) else ''
            if lp is not l[-1] and not lab: lp = l[-1]
            if k < .35 or s.snap()[:lp['n']] != lp['start']:
                x = ''
                if lp['ty']: x = ' ' + s.expr(lp['ty'], 1)
                if not s.dead: lp['ends'].append(s.snap()[:lp['n']])
                s.dead = True; return f'break{lab}{x}'
            s.dead = True; return f'continue{lab}'
        x = s.expr(s.ret, 1) if s.ret != '()' else ''
        s.dead = True
        return f'return {x}'.strip()
    def boxed(s, ty, d):
        """The content of a box, or a part of one, as the value of the block, or blocks, that end its life."""
        n = len(s.vars); out = [y for _ in range(s.r.randrange(2)) if not s.dead for y in s.stmt(d - 1)]
        l = [(t, f) for t in PARTS for f, ft in PARTS[t] if ft == ty and t[:3] != 'Box']; t, f = s.pick(l) if l and s.p(.4) else (ty, '')
        e = s.expr(t, d - 1) if not s.dead else 'return'
        b = f'v{s.fresh()}'; x = f'{b}.{f}' if f else f'*{b}'
        for _ in range(s.r.randrange(4)):
            k = s.fresh(); s.lab += 1; w = s.pick(['{ %s }', '{ %s }', 'unsafe { %s }', f'{{ let _v{k} = mk({k}); %s }}', f'{{ let _v{k} = Box::new(mk({k})); %s }}', f"'q{s.lab}: {{ %s }}", f"'q{s.lab}: {{ break 'q{s.lab} (%s); }}", 'loop { break %s; }',
                'if YES { %s } else { unreachable!() }' if CORE else '{ %s }', 'match 1 { _ => %s }', 'match Some(()) { Some(()) => { %s } None => loop {} }', f'{{ let v{k} = %s; v{k} }}', 'id(%s)', '(%s)', '(%s, 1).0']); x = w % x
        s.dead = s.dead or e == 'return'; del s.vars[n:]
        return '{ ' + ' '.join(out + ([f'let mut {b} = Box::new({e});', s.pick(['', '', f'look(&*{b});']), x] if e != 'return' else [] if out else ['return'])) + ' }'
    def macro(s, ty, d):
        e = lambda: s.expr(s.pick(TYPES), d - 1); k = s.r.randrange(10); x = lambda: s.expr(ty, d - 1)
        if k < 3: a, b = e(), e(); return f'{{ assert_eq!(Eq({a}), Eq({b}){s.pick(["", ",", ", {}{}, 7, 8".replace("{}{}", chr(34) + "{}{}" + chr(34))])}); {x()} }}'
        if k == 3: a, b = e(), e(); return f'{{ assert_ne!(Ne({a}), Ne({b})); {x()} }}'
        if k == 4: a, b = e(), e(); return f'{{ assert!(Eq({a}) == Eq({b})); {x()} }}'
        if k == 5: a, b = e(), e(); return f'{{ let s = format!("{{:?}},{{:?}}", Eq({a}), Eq({b})); for b in s.as_bytes() {{ ch(*b as i32); }} {x()} }}'
        if k == 6: a, b = e(), e(); return f'{{ use std::fmt::Write; write!(Out, "{{:?}}{{0:?}}{{1:?}}", Eq({a}), Eq({b})).unwrap(); {x()} }}'
        if k == 7: return f'dbg!(Eq({x()})).0'
        a = e(); n = f'm{s.fresh()}'; b, c = s.branches([x, x]); return f'(if matches!({a}, ref {n} if {n}.v() > 20) {{ {b} }} else {{ {c} }})'
    def expr(s, ty, d):
        s.fuel -= 1
        if MACROS and d > 0 and s.fuel >= 0 and not s.dead and ty in TYPES and s.p(.15): return s.macro(ty, d)
        if HALF and d > 0 and s.fuel >= 0 and not s.dead:
            if ty == 'bool': return s.bool(d)
            if ty != '()' and ty != 'i32' and ty[:6] not in ('Result', 'Option') and s.p(.25):
                k = s.r.random()
                if k < .6: return '(%s)' % s.boxed(ty, d)
                a = lambda t: s.leaf(t) if s.p(.6) else s.other(t, d)
                if k < .65: return f'h4({s.arg(ty, d)})'
                if k < .7: return f'h5({s.arg(ty, d)}).0'
                if k < .8: return f'h1({a(ty)}, {a(ty)}, {a(ty)}).{s.r.randrange(2)}'
                if k < .85 and ty[0] != 'O' and ty != 'H<P>': return f'(match h3({a(ty)}, {a(ty)}, {a(ty)}) {{ [x, y] => {s.pick("xy")} }})'
                if k < .92 or not CORE: return f'h2({a(ty)}, {a(ty)}, {a(ty)}).x'
                return f'(match h6({a(ty)}, {a(ty)}) {{ Some((x, _)) => x, None => {s.leaf(ty)} }})'
        if d <= 0 or s.fuel < 0:
            l = s.places(ty)
            if l and s.p(.5): return s.move(s.pick(l)[0])
            return s.leaf(ty)
        if CORE and s.p(.2):
            if s.tries and s.p(.7): x = s.expr(ty, d - 1); return '%s?' % ('res(%s, %d)' % (x, s.fresh()) if s.tries[0] == 'R' else f'opt({x})') if not s.dead else x
            return s.try_(ty, d)
        if LABELS and ty != '()' and s.p(.2): return '(%s)' % s.labelled(ty, d)
        if BOX and ty in BOXED and s.p(.25):
            l = s.places(f'Box<{ty}>')
            return '(*%s)' % (s.move(s.pick(l)[0]) if l and s.p(.8) else s.expr(f'Box<{ty}>', d - 1))
        k = s.r.random()
        l = s.places(ty)
        if l and k < .35: return s.move(s.pick(l)[0])
        if k < .6 or ty == '()': return s.ctor(ty, d)
        if k < .66: return s.pick(['id(%s)', '%s.me()'] if ty[:6] not in ('Result', 'Option') else ['id(%s)']) % s.arg(ty, d) if ty not in ('i32',) else s.ctor(ty, d)
        if k < .74:
            a, b = s.branches([lambda: s.block(ty, d - 1), lambda: s.block(ty, d - 1)]); return f'(if {s.cond(d)} {a} else {b})' if False else f'(if c() {a} else {b})'
        if k < .78: return '(%s)' % s.block(ty, d - 1)
        if k < .84: return '(%s)' % s.match(ty, d)
        if k < .90:
            t = s.pick(TYPES); a = s.arg(t, d); x = s.other(ty, d); return f'snd({a}, {x})' if s.p(.6) else f'(Op({a}) << {x})'
        if k < .93: a = s.arg(ty, d); b = s.other(s.pick(TYPES), d); o = f'o{s.fresh()}'; return s.pick([f'fst({a}, {b})', f'(Op({a}) + {b})', f'({{ let mut {o} = Op({a}); {o} += {b}; {o}.0 }})'])
        if k < .97: return s.closure(ty, d)
        return '(%s)' % s.loop(ty, d)
    def arg(s, ty, d): return s.expr(ty, d - 1)
    def leaf(s, ty):
        n = s.fresh()
        if ty[:4] == 'Box<': return 'Box::new(%s)' % s.leaf(ty[4:-1])
        if ty == 'Rc<D>': return f'Rc::new(mk({n}))'
        if ty == 'Rc<[D; 2]>': return 'Rc::new(%s)' % s.leaf('[D; 2]')
        if ty == 'Arc<P>': return 'Arc::new(%s)' % s.leaf('P')
        if ty == 'Vec<D>': return f'vec![mk({n})]'
        if ty[:6] == 'Option': return s.pick(['None', 'Some(%s)' % s.leaf(ty[7:-1])])
        if ty[:6] == 'Result': return s.pick(['Err(D(%d)%s)' % (n, '.into()' if ty[-2] == 'W' else ''), 'Ok(%s)' % s.leaf(ty[7:-4])])
        return {'L': f'ld({n})', 'bool': s.pick(['c()', 'true', 'false']), 'D': f'mk({n})', 'P': f'P {{ a: mk({n}), b: D({n + 500}) }}', '(D, P)': f'(D({n}), P {{ a: mk({n + 500}), b: D(0) }})', 'O': f'O {{ d: mk({n}), e: P {{ a: D(1), b: D(2) }} }}',
            'H<P>': f'H {{ t: P {{ a: D({n}), b: D(2) }} }}', 'E': f'E::A(mk({n}))', 'Opt<D>': f'Opt::Some(mk({n}))', 'Opt<P>': 'none::<P>()', '[D; 2]': f'[mk({n}), D(3)]', '()': '()', 'i32': str(n)}.get(ty) or f'G {{ x: {s.leaf(ty[2:-1])}, n: {n}, y: D({n}) }}'
    def other(s, ty, d):
        """An argument that may leave instead."""
        if s.p(.35) and not s.dead:
            a, b = s.branches([lambda: s.exit(), lambda: s.expr(ty, d - 1)])
            return f'if c() {{ {a} }} else {{ {b} }}'
        return s.arg(ty, d)
    def move(s, path): n = s.name(path); s.put(path, False); return n
    def peek(s):
        """Mentions part of a value that is there, or all of it, without moving it."""
        l = [x for x in s.places() if x[1] in READS]
        if not l: return None
        path, t = s.pick(l); n = s.name(path)
        while t in READS and (t == 'O' or t == 'H<P>' or s.p(.6)): f, t = s.pick(READS[t]); n += '.' + f
        if t == 'i32': return s.pick([f'say({n});', f'{{ let r = &{n}; say(*r); }}', f'match {n} {{ 3 => ch(33), _ => {{}} }}'] + ([f'{n} += 1;'] if len(path) > 0 else []))
        o = [f'let _ = {n};', f'match {n} {{ _ => {{}} }}', f'look(&{n});', f'{{ let r = &{n}; say(r.v()); }}']
        if t == 'D': o += [f'match {n} {{ D(5) => ch(33), _ => {{}} }}', f'if let D(1..=60) = {n} {{ ch(33); }}', f'{n} = mk({s.fresh()});', f'swap(&mut {n}, D({s.fresh()}));']
        if t == 'P': o += [f'match {n} {{ P {{ a: D(5), .. }} => ch(33), _ => {{}} }}', f'{n}.b = mk({s.fresh()});']
        return s.pick(o)
    def scalar(s, d):
        """An `i32` from temporaries."""
        if RC and s.p(.1): return 'rn(%s)' % s.expr('Rc<D>', d - 1)
        if BOX and s.p(.2): return s.coerced(d)
        if BOX and s.p(.2): return s.pick(['dy', 'dc', 'dd', 'dq', 'dt']) + '(%s)' % s.expr('Box<%s>' % s.pick(BOXED), d - 1)
        t = s.pick(TYPES); k = s.r.random()
        if k < .3:
            l = s.places()
            if l: return f'look(&{s.name(s.pick(l)[0])})'
        if k < .4: a = s.expr(t, d - 1); return f'Op({a})[{s.other(s.pick(TYPES), d)}].v()'
        if k < .7: return '%s.v()' % s.paren(s.expr(t, d - 1))
        return 'look(&%s)' % s.expr(t, d - 1)
    def thin(s, ty, d, leaf=False):
        """A value of type `ty` that is about to be coerced: from a variable, a local of a block, a call, or new."""
        e = s.leaf(ty) if leaf or s.dead or d <= 0 else s.expr(ty, d - 1)
        k = s.r.randrange(6); v = f'v{s.fresh()}'
        if s.dead or k < 2: return e
        if k == 2: return f'id({e})'
        if k == 3: return f'{{ let {v} = {e}; say({v}.v()); {v} }}'
        return f'{{ let {v} = {e}; {v} }}'
    def coerced(s, d):
        """A coercion to an object or a slice at a place with an expected type; an `i32` from the result."""
        t, (u, l) = s.pick(sorted({**UNSIZED, **(UNSIZED_RC if RC else {})}.items())); ty = s.pick(l); v = f'v{s.fresh()}'; n = s.fresh(); s.lab += 1; lab = f"'c{s.lab}"
        one = lambda leaf=False: s.thin(ty, d, leaf)
        def two(): return s.branches([one, one])
        def inside(f):
            # Nothing in there may leave the new loop by a `break` without a label.
            s.loops.append(None)
            try: return f()
            finally: s.loops.pop()
        w = s.pick([f'let {v}: {t} = %s; {u}({v})', f'{u}(%s)', f'let {v}: {t} = {{ let _v{n} = mk({n}); %s }}; {u}({v})'])
        k = s.r.randrange(12)
        if k == 0: x = one()
        elif k == 1: a, b = two(); x = f'if c() {{ {a} }} else {{ {b} }}'
        elif k == 2: a, b = two(); x = f'match c() {{ true => {a}, _ => {{ {b} }} }}'
        elif k == 3: a, b = inside(two); x = f'loop {{ if c() {{ break {a}; }} break {b}; }}'
        elif k == 4: a, b = inside(two); x = f'{lab}: {{ if c() {{ break {lab} {a}; }} {b} }}'
        elif k == 5: x = f'Fd::<{t}> {{ n: mk({n}), o: {one()} }}.o'
        elif k == 6: x = f'Fd::<{t}>::new({n}, {one()}).o'
        elif k == 7: x = f'match Opt::<{t}>::Some({one()}) {{ Opt::Some(x) => x, _ => loop {{}} }}'
        elif k == 8: x = f'(|| -> {t} {{ if c() {{ return {one(True)}; }} {one(True)} }})()'
        elif k == 9: a = one(); b = one() if not s.dead else 'loop {}'; return f'{{ let mut {v}: Vec<{t}> = vec![{a}, {b}]; if c() {{ {v}.swap(0, 1); }} {u}({v}.pop().unwrap()) }}'
        elif k == 10: a = one(); b = one() if not s.dead else 'loop {}'; return f'{{ let {v}: ({t}, {t}) = ({a}, {b}); {u}({v}.{s.r.randrange(2)}) }}'
        else:
            a = one(); st = s.snap(); b = one() if not s.dead else 'loop {}'; s.merge([st, None if s.dead else s.snap()]); return f'{{ let mut {v}: {t} = {a}; if c() {{ {v} = {b}; }} {u}({v}) }}'
        return '{ ' + w % x + ' }'
    def paren(s, e): return f'({e})'
    def head(s, e): return f'({e})' if '{' in e else e
    def cond(s, d):
        if HALF and s.p(.5): return s.bool(d)
        k = s.r.random()
        if d <= 0 or k < .6: return 'c()'
        if k < .8: return f'{s.scalar(d)} > {s.r.randrange(40)}'
        if k < .88: a = s.expr(s.pick(TYPES), d - 1); return f'Op({a}) {s.pick(["==", "!="])} Op({s.other(s.pick(TYPES), d)})'
        a = s.scalar(d); st = s.snap(); b = s.scalar(d); s.merge([st, s.snap()] if not s.dead else [st])
        return f'{a} > 3 {s.pick(["&&", "||"])} {b} > 9'
    def block(s, ty, d, pre=()):
        n = len(s.vars); out = list(pre)
        for _ in range(s.r.randrange(3)):
            if s.dead: break
            out += s.stmt(d)
        t = ''
        if not s.dead:
            if ty not in ('()',): t = s.expr(ty, d)
            elif s.p(.2): t = s.scalar(d) + ';'
        elif ty != '()' and not out: t = 'return'
        del s.vars[n:]
        return '{ ' + ' '.join(out + [t]) + ' }'
    def bind(s, ty, mut=True): v = f'v{s.fresh()}'; s.vars.append([v, ty, True]); return ('mut ' if mut else '') + v
    def pat(s, ty, d=2, refs=True, nob=False):
        """An irrefutable pattern; binds by value, by reference, or not at all."""
        k = s.r.random()
        if nob: return '_'
        if ty in PARTS and ty[:3] != 'Box' and k < .6 and d > 0:
            ps = PARTS[ty]
            if ty[0] == '(': return '(%s, %s)' % tuple(s.pat(t, d - 1, refs) for _, t in ps)
            l = [f'{f}: {s.pat(t, d - 1, refs)}' for f, t in ps if not s.p(.2)]
            return ('P' if ty == 'P' else ty[0]) + ' { ' + ', '.join(l + ['..']) + ' }'
        if k < .15: return '_'
        if refs and k < .3: v = f'r{s.fresh()}'; return 'ref ' + v
        return s.bind(ty)
    def match(s, ty, d):
        t = s.pick(['E', 'E', 'Opt<D>', 'Opt<P>', '(D, P)', 'P'])
        l = s.places(t)
        place = l and s.p(.5)
        path = s.pick(l)[0] if place else None
        e = s.name(path) if place else s.expr(t, d - 1)
        if s.dead: return e
        # A variable that is matched and has a binding that moves is gone afterwards.
        g = lambda: s.pick(['', '', ' if c()', f' if {s.scalar(1)} > 20'])
        if place: s.put(path, False)
        arms = []
        def arm(p):
            def f():
                x = p(); gd = ''
                if s.p(.3): st = [v[:] for v in s.vars]; gd = ' if ' + s.pick(['c()', f'mk({s.fresh()}).v() > {s.r.randrange(40)}'])
                b = s.block(ty, d - 1) if s.p(.6) or ty == '()' else s.expr(ty, d - 1)
                return f'{x}{gd} => {b},'
            return f
        last = lambda: '_'
        if t == 'E': ps = [arm(lambda: f'E::A({s.pat("D")})'), arm(lambda: f'E::B({s.pat("P")}, _)')]
        elif t[:3] == 'Opt': ps = [arm(lambda: f'Opt::Some({s.pat(t[4:-1])})')]
        else: ps = [arm(lambda: s.pat(t))]
        if t == 'E' and s.p(.3): ps.append(arm(lambda: f'E::A({s.pat("D", nob=s.p(.5))}) | E::B(_, 77)' if False else 'E::C'))
        if t == 'E' and s.p(.35):
            def alt():
                v = s.bind('D'); return s.pick([f'E::A({v}) | E::B(P {{ a: {v}, .. }}, _)', f'E::B(P {{ b: {v}, .. }}, 1..=50) | E::A({v}) | E::B(P {{ a: {v}, .. }}, _)'])
            ps.insert(0, arm(alt))
        def fin():
            x = '_' if s.p(.5) else s.bind(t); b = s.block(ty, d - 1); return f'{x} => {b}'
        arms = s.branches(ps + [fin])
        return f'match {s.head(e)} {{ ' + ' '.join(arms) + ' }'
    def try_(s, ty, d):
        """A closure with `?` in it, called at once."""
        old = (s.loops, s.ret, s.tries); k = s.pick(['Result<%s, D>', 'Result<%s, W>', 'Option<%s>']); s.loops, s.ret, s.tries = [None], k % ty, k
        b = s.block(s.ret, d - 1); s.dead = False
        s.loops, s.ret, s.tries = old
        for v in s.vars:
            if v[0] in b.replace('.', ' ').replace(',', ' ').replace(')', ' ').replace('(', ' ').replace('&', ' ').replace(';', ' ').replace('?', ' ').split(): v[2] = False
        return '(match (move || -> %s %s)() { %s => x, %s => %s })' % (k % ty, b, 'Ok(x)' if k[0] == 'R' else 'Some(x)', '_' if s.p(.5) or k[0] == 'O' else 'Err(_e)', s.leaf(ty))
    def closure(s, ty, d):
        old = (s.loops, s.ret, s.tries); s.loops, s.ret, s.tries = [None], ty, ''
        mv = s.pick(['', 'move '])
        # Without braces it has a scope less.
        bare = s.p(.3); b = s.expr(ty, d - 1) if bare else s.block(ty, d - 1); s.dead = False
        s.loops, s.ret, s.tries = old
        if mv:  # everything mentioned is gone
            for i, v in enumerate(s.vars):
                if v[0] in b.replace('.', ' ').replace(',', ' ').replace(')', ' ').replace('(', ' ').replace('&', ' ').replace(';', ' ').split(): v[2] = False
        c = f'{mv}|| -> {ty} {b}'
        f = f'f{s.fresh()}'
        if bare: return f'{{ let {f}: {ty} = call({mv}|| {b}); {f} }}'
        return s.pick([f'call({c})', f'{{ let mut {f} = {c}; {f}() }}', f'{{ let mut {f} = {c}; if c() {{ {f}() }} else {{ {s.leaf(ty)} }} }}'])
    def labelled(s, ty, d):
        s.lab += 1; lp = {'lab': f"'b{s.lab}", 'ty': None if ty == '()' else ty, 'ends': [], 'n': len(s.vars), 'start': None, 'block': True}
        s.loops.append(lp)
        pre = []
        if s.p(.7): x, _ = s.branches([s.exit, lambda: '']); pre = [f'if c() {{ {x}; }}']
        b = s.block(ty, d - 1, pre); s.loops.pop()
        s.merge(lp['ends'] + ([] if s.dead else [s.snap()]))
        return f"{lp['lab']}: {b}"
    def loop(s, ty, d, stmt=False):
        s.lab += 1
        lab = f"'l{s.lab}" if s.p(.4) else ''
        i = f'i{s.fresh()}'
        lp = {'lab': lab, 'ty': None if ty == '()' else ty, 'ends': [], 'n': len(s.vars), 'start': s.snap()}
        s.loops.append(lp)
        n = len(s.vars); kind = 'loop' if ty != '()' else s.pick(['loop', 'while', 'for', 'let'] + ['iter'] * (3 * CORE))
        head = ''
        if kind == 'while': head = f'{s.pick(["", "mk(%d).v() < 600 && " % s.fresh()])}{i} < {s.r.randrange(1, 4)}'
        if kind == 'let':
            t = s.pick(['D', 'P']); x = s.leaf(t); head = f'let Opt::Some({s.pat(t)}) = (if {i} < {s.r.randrange(1, 4)} {{ Opt::Some({x}) }} else {{ Opt::None }})'
        if kind == 'iter':
            t = s.pick(TYPES); nx = s.fresh(); a, b = s.pick([('%s', ''), ('%s', ''), ('%s', '.map(id)'), ('(_, %s)', '.enumerate()'), ('(%s, _)', '.zip(It { n: 2, f: mk, _d: D(700) })')])
            head = '%s in %s%s' % (a % s.pat(t), '(It { n: %d, f: |_| %s, _d: mk(%d) })' % (s.r.randrange(1, 4), s.leaf(t), nx), b)
        out = [f'{i} = up({i});'] if kind not in ('for', 'iter') else []
        for _ in range(s.r.randrange(1, 4)):
            if s.dead: break
            out += s.stmt(d - 1)
        if kind == 'loop' and not s.dead:
            def leave():
                x = ' ' + s.expr(ty, 1) if ty != '()' else ''
                if not s.dead: lp['ends'].append(s.snap()[:lp['n']])
                s.dead = True; return f'break{x}'
            a, _ = s.branches([leave, lambda: ''])
            out.append(f'if {i} > 1 {{ {a}; }}')
        # What was moved out of variables from outside comes back.
        if not s.dead:
            for v, st in zip(s.vars[:n], lp['start']):
                if v[2] != st:
                    if st is True or s.full(st): out.append(f'{v[0]} = {s.leaf(v[1])};'); v[2] = st
                    else:
                        def fix(p, t, a, b):
                            if a == b or b is False: return
                            if a is False: out.append(f'{p} = {s.leaf(t)};') if b is True else out.append('return_impossible')
                            else:
                                for f, ft in PARTS[t]: fix(f'{p}.{f}', ft, True if a is True else a[f], True if b is True else b[f])
                        fix(v[0], v[1], v[2], st); v[2] = st
        del s.vars[n:]
        s.loops.pop()
        ends = lp['ends'] + ([lp['start']] if kind != 'loop' else [])
        s.merge(ends or [None])
        lb = lab + ': ' if lab else ''
        body = '{ ' + ' '.join(out) + ' }'
        if kind == 'for': return f'{lb}for {i} in 0..{s.r.randrange(1, 4)} {body}'
        if kind == 'iter': return f'{lb}for {head} {body}'
        h = {'loop': 'loop', 'while': 'while ' + head, 'let': 'while ' + head}[kind]
        return f'{{ let mut {i} = 0; {lb}{h} {body} }}'
    def stmt(s, d):
        s.fuel -= 1
        if s.p(.12):
            x = s.peek()
            if x: return [x]
        k = s.r.random(); ty = s.pick(TYPES)
        if s.fuel < 0: k *= .5
        if k < .22: e = s.expr(ty, d); t = f': {ty}' if s.p(.3) else ''; return [f'let {s.bind(ty)}{t} = {e};'] if not s.dead else [f'let _x: {ty} = {e};']
        if k < .29: e = s.expr(ty, d); return [f'let {s.pat(ty)} = {e};'] if not s.dead else [e + ';']
        if LET_ELSE and k < .33 and s.p(.7):
            e = s.expr(ty, d); c = s.pick(['c()', 'true', 'false']); e = s.pick([f'({e}, {c})', f'({c}, {e})'])
            if s.dead: return [e + ';']
            def other(): b = s.block('()', d - 1); r = '' if s.dead else s.exit(); s.dead = True; return f'{{ {b} {r} }}'
            a, _ = s.branches([other, lambda: ''])
            p = s.pat(ty); return [f'let {f"({p}, true)" if e.endswith(c + ")") else f"(true, {p})"} = {e} else {a};']
        if k < .33: v = f'v{s.fresh()}'; s.vars.append([v, ty, False]); return [f'let mut {v}: {ty};']
        if k < .45 and s.vars:
            v = s.pick(s.vars[s.base:] or s.vars)
            path = (s.vars.index(v),); t, st = v[1], v[2]
            while t in PARTS and st is not False and s.p(.6):
                f, ft = s.pick(PARTS[t]); path += (f,); st = True if st is True else st[f]; t = ft
            e = s.expr(t, d)
            # The parent may have gone while the new value was made.
            q = s.vars[path[0]][2]
            for f in path[1:]:
                if q is False: return [f'sink({e});'] if not s.dead else [e + ';']
                q = True if q is True else q[f]
            if s.dead: return [e + ';']
            whole = s.full(q)
            # Borrowed before the value is made, which may move or assign it.
            if whole and s.p(.25) and not re.search(rf'\b{v[0]}\b', e): return [f'swap(&mut {s.name(path)}, {e});']
            s.put(path, True); return [f'{s.name(path)} = {e};']
        if k < .50: return [s.expr(ty, d) + ';']
        if k < .54: return [s.scalar(d) + ';']
        if k < .57: return [f'let _ = {s.expr(ty, d)};'] if s.p(.7) or not s.places() else [f'let _ = {s.name(s.pick(s.places())[0])};']
        if k < .61:
            v = f'r{s.fresh()}'; e = s.expr(ty, d); x = s.pick(['&%s', '(&%s)', '{ &%s }']) % e
            if s.dead: return [e + ';']
            return [f'let {v} = {x}; look({v});'] if s.places is None or not any(vv[0] == e.split('.')[0] for vv in s.vars) else [f'sink({e});']
        if k < .66:
            m = s.cond(d)
            if s.dead: return [m + ';']
            a, b = s.branches([lambda: s.block('()', d - 1), lambda: s.block('()', d - 1) if s.p(.6) else '']); return [f'if {s.head(m)} {a}' + (f' else {b}' if b else '')]
        if k < .69:
            t = s.pick(['E', 'E', 'Opt<P>', 'Opt<D>']); l = s.places(t)
            if l:
                n = s.name(s.pick(l)[0]); r = f'r{s.fresh()}'; keep = s.snap()
                h = s.pick([f'E::A({r})', f'E::B(P {{ a: {r}, .. }}, _)', f'E::B(P {{ b: {r}, .. }}, 2..=40)']) if t == 'E' else f'Opt::Some({r})'
                b = s.block('()', 1); b2 = s.pick(['', '', ' else { say(%d); }' % s.fresh()]); dead = s.dead; s.merge([keep, None if dead else s.snap()])
                pre = s.pick([f'if let {h} = &{n} {{ say({r}.v()); }}', f'match &{n} {{ {h} if c() => {{ look({r}); }} _ => {{}} }}'])
                return [pre + b2 if pre[0] == 'i' else pre, f'if c() {b}']
        if k < .72:
            t = s.pick(['E', 'Opt<P>', 'Opt<D>']); e = s.expr(t, d - 1)
            if s.dead: return [e + ';']
            head = lambda: 'E::A(%s)' % s.pat('D') if t == 'E' else 'Opt::Some(%s)' % s.pat(t[4:-1])
            box = []
            def yes(): h = head(); box.append(h); return s.block('()', d - 1)
            def no():
                if s.p(.5): return s.block('()', d - 1)
                t2 = s.pick(['Opt<P>', 'Opt<D>']); e2 = s.leaf(t2)
                h = []
                def y2(): h.append('Opt::Some(%s)' % s.pat(t2[4:-1])); return s.block('()', d - 1)
                a, b = s.branches([y2, lambda: s.block('()', d - 1) if s.p(.5) else ''])
                return f'if let {h[0]} = {s.head(e2)} {a}' + (f' else {b}' if b else '')
            a, b = s.branches([yes, no if s.p(.7) else lambda: '']); return [f'if let {box[0]} = {s.head(e)} {a}' + (f' else {b}' if b else '')]
        if k < .78: return [s.match('()', d)]
        if k < .84: return [s.loop('()', d)]
        if k < .88: return [f'sink({s.expr(ty, d)});'] if s.p(.5) else [f'{s.paren(s.expr(ty, d))}.eat();']
        if k < .92:
            l = [p for p in s.places('D')]
            if l:
                p = s.pick(l)[0]; n = s.name(p); return [f'call_mut({s.pick(["", ""])}|| {{ {n} = mk({s.fresh()}); }});'] if s.p(.5) else [f'{{ let g = || look(&{n}); g(); g(); }}']
        if k < .96:
            x = s.exit() if s.p(.4) else None
            if x: return [x + ';']
        return [f'say({s.fresh()});']
    def stuck(s):
        """Nothing is made, moved or dropped any more, but scalars want registers, until a check fails or a callee panics: only the panic still finds the values."""
        x = [f'x{s.fresh()}' for _ in range(s.r.choice([0, 1, 3, 8, 14]))]; i = f'i{s.fresh()}'; n = s.r.randrange(1, 9)
        out = [f'let mut {v}: i32 = id({s.r.randrange(99)});' for v in x]
        turn = [f'{a} = {a}.wrapping_mul(3) ^ {b};' for a, b in zip(x, x[1:] + x[:1])] + ([f'say({x[0]} & 63);'] if x and s.p(.4) else [])
        # With -O there are no checks of overflow: then the same is asked for, or the loop would never end.
        a, b = s.pick([(f'i32::MAX - {n}', f'{i} += 1;' if OVER else f'{i} = {i}.checked_add(1).unwrap();'), (f'{n}u8', f'{i} -= 1;' if OVER else f'{i} = {i}.checked_sub(1).unwrap();'), (f'{n}', f'{i} -= 1; say(60 / {i});'), ('0usize', f'say([1, 2, 3][{i}]); {i} += 1;'), (f'{n}', f'{i} = less({i});')])
        t = [b] + turn if s.p(.5) else turn + [b]
        s.dead = True; return out + [f'let mut {i} = {a};', 'loop { ' + ' '.join(t) + ' }']
    def fn(s, name, stuck=False):
        s.vars, s.loops, s.dead, s.fuel = [], [], False, s.r.choice([12, 25, 45])
        s.ret = s.pick(['()', 'i32', 'D', 'P', 'E', '(D, P)', 'G<P>'])
        ps = []; calls = []
        for _ in range(s.r.randrange(1, 4) if stuck else s.r.randrange(3)):
            t = s.pick(TYPES); ps.append(f'{s.pat(t, 2, True) if not stuck and s.p(.4) else s.bind(t)}: {t}'); calls.append(s.leaf(t))
        body = []
        for _ in range(s.r.randrange(3) if stuck else s.r.randrange(2, 8)):
            if s.dead: break
            body += s.stmt(3)
        if stuck and not s.dead: body += [x for x in (s.peek(), s.peek()) if x] + s.stuck()
        t = s.expr(s.ret, 2) if not s.dead and s.ret != '()' else ''
        return f'fn {name}({", ".join(ps)}) -> {s.ret} {{\n    ' + '\n    '.join(body + [t]) + '\n}\n', ', '.join(calls)

def program(seed):
    g = Gen(seed); out = HEAD + CORE_HEAD * CORE + (ALLOC + BOX_HEAD + COERCE_HEAD) * BOX + COERCE_RC * (BOX and RC) + HALF_HEAD * HALF + MAC_HEAD * MACROS; main = ''
    for i in range(4):
        f, a = g.fn(f'f{i}', i == 3 and seed % 3 == 0); out += f
        main += f'    let mut i = 0; while i < 12 {{ unsafe {{ SEED = i * 77 + {i}; }} ch(10); {"let at = unsafe { LIVE }; " * BOX}sink(f{i}({a})); {"live(at); " * BOX}i += 1; }}\n'
    return out + 'fn main() {\n' + '    dbg!(1);\n' * MACROS + main + '    ch(10);\n}\n'

# What is freed is overwritten at once, by glibc and on macOS.
SPOIL = dict(os.environ, MALLOC_PERTURB_='165', MallocScribble='1')
def run(cmd, timeout=None, env=None):
    """Output and CPU time are limited: some programs never end."""
    with tempfile.TemporaryFile() as o, tempfile.TemporaryFile() as e:
        try: r = subprocess.run(['bash', '-c', 'ulimit -t 20; ulimit -f 40000; exec "$@"', 'sh', *cmd], stdin=subprocess.DEVNULL, stdout=o, stderr=e, timeout=timeout, env=env)
        except subprocess.TimeoutExpired: o.seek(0); raise subprocess.TimeoutExpired(cmd, timeout, o.read(1 << 20)) # on a loaded machine this comes before the limit of CPU time
        if r.returncode in (-signal.SIGXFSZ, -signal.SIGXCPU) or o.tell() > 19 << 20: o.seek(0); raise subprocess.TimeoutExpired(cmd, 20, o.read(1 << 20))
        o.seek(0); e.seek(0); r.stdout, r.stderr = o.read(), e.read(); return r
def same(a, x, y):
    """Output and exit code of rustc's program against ours. An abort of rustc's programs loses what stdout still held, on
    wasm and with glibc; there `stdbuf` helps; with --unwind ours abort too."""
    # rustc ends a program at once if a drop panics on the way up; of a value of which something is moved out later we may drop the next field before that.
    if UNWIND: return x == y or x[0] == y[0] == -6 and y[1].startswith(x[1].rstrip(b' ')) and len(y[1]) - len(x[1]) < 100
    # With the real std ours end in the same way as rustc's, and lose something too.
    want, got = (101 if x[0] in (-6, 134) else x[0]), 101 if a.wasm and y[0] == 134 else y[0]
    return want == got and (y[1].startswith(x[1]) or y[0] == 134 and x[1].startswith(y[1]) and len(x[1]) - len(y[1]) < 1024 if a.wasm and want == 101 else x[1] == y[1])
def setup(a):
    a.wasm = a.target.startswith('wasm'); a.run = ['wasmtime', 'run'] if a.wasm else []; a.ref = a.run or (['stdbuf', '-o0'] if sys.platform == 'linux' else []); a.t = ['--target', a.target] if a.target else []
    # The images of the library, which are larger than what `run` lets a program write.
    subprocess.run([a.cc, '--make-std', *a.t[1:]], capture_output=True)
UNWIND = False; EVENT = None; OVER = False
def unwinding(p, ends):
    """The program run again and again, each time with a panic after one more of the things it says, until none comes. With `ends` there is one at the end
    in any case, so that no code comes behind it."""
    if EVENT: return EVENT(p)
    if ends: assert p.endswith('    ch(10);\n}\n'); p = p[:-2] + '    let _last = (mk(1), 0); let _p = std::panic::resume_unwind(Box::new(0));\n}\n'
    a = 'fn ch(c: i32) { unsafe { putchar(c); } }'
    assert p.count(a) == 1 and p.count('fn main() {') == 1
    p = p.replace(a, 'static mut EV: i32 = 0; fn ch(c: i32) { unsafe { putchar(c); if EV > 0 && (c < 48 || c > 57) { EV -= 1; if EV == 0 { std::panic::resume_unwind(Box::new(c)); } } } }')
    # Fns that call nothing fail a check instead.
    p = re.sub(r'(fn (?:swap|fst|either)<[^{]*\{ )', r'\1let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; ', p)
    return p.replace('fn main() {', 'fn main() { let mut n = 1; loop { unsafe { SEED = 0; EV = n; } let r = std::panic::catch_unwind(run); let over = unsafe { let e = EV; EV = 0; e > 0 }; ch(if r.is_ok() { 43 } else { 124 }); ch(10); if over || r.is_ok() { return; } n += 1 + n / 32; } }\nfn run() {')
def one(a, seed):
    b = f'{a.tmp}/d{seed}'
    how = ['-C', 'panic=unwind'] if UNWIND else []
    open(b + '.rs', 'w').write((lambda p: unwinding(p, seed & 1) if UNWIND else p)(program(seed).replace('extern "C" {', 'unsafe extern "C" {') if a.edition >= '2024' else program(seed)))
    r = run(['rustc', '--edition', a.edition, '-A', 'warnings', '-C', 'opt-level=0', '-C', 'debuginfo=0'] + how + a.t + [b + '.rs', '-o', b + '.ref'])
    if r.returncode:
        said = r.stderr.decode(); m = run([a.cc, '--edition', a.edition] + getattr(a, 'real', []) + how + a.t + [b + '.rs', '-o', b + '.out'])
        # What rustc refuses we should too.
        wrong = m.returncode not in (0, 1) or m.returncode == 0 and not borrowcheck.alone_tells(said)
        res = ('ACCEPTED' if m.returncode == 0 else 'COMPILE', f'exit {m.returncode} {m.stderr.decode()[:200]}; rustc: {said}') if wrong else ('rejected', said)
    else:
        m = run([a.cc, '--edition', a.edition] + getattr(a, 'real', []) + how + a.t + [b + '.rs', '-o', b + '.out'])
        if m.returncode: res = 'COMPILE', m.stderr.decode()
        else:
            def end(cmd, env=None):
                # Killed for its use of the processor: it had not ended either.
                try: x = run(cmd, timeout=20, env=env); return None if x.returncode in (-9, -24, 137, 152) else x.returncode, x.stdout
                except subprocess.TimeoutExpired as e: return None, e.output or b''
            x, y = end(a.ref + [b + '.ref']), end((a.ref if UNWIND else a.run) + [b + '.out'], SPOIL)
            # Some programs never end. Ours must not either then, and begin with the same output; a hang of ours alone is wrong code.
            # `SLOW`: rustc's alone ran out of time, which says nothing.
            # Killed for its CPU time (-9) is the same as out of time. What was in a buffer is lost then: on wasm ours writes only when that is full.
            x, y = ((None if r[0] == -9 else r[0], *r[1:]) for r in (x, y))
            if x[0] is None and y[0] is None: n = min(len(x[1]), len(y[1])); res = ('endless', '') if x[1][:n] == y[1][:n] else ('DIFF', '')
            else: res = ('ok', '') if None not in (x[0], y[0]) and same(a, x, y) else ('HANG' if y[0] is None else 'SLOW' if x[0] is None else 'DIFF', '')
            if res[0] in ('DIFF', 'HANG', 'SLOW'):   # both are kept, as not every run may differ
                for e, (c, o) in (('.want', x), ('.got', y)): open(b + e, 'wb').write(o + f'\nexit {c}\n'.encode())
                res = res[0], f'rustc: exit {x[0]}, {len(x[1])} bytes; ours: exit {y[0]}, {len(y[1])} bytes'
    if res[0] in ('ok', 'rejected', 'endless') and not a.keep:
        for e in ('.rs', '.ref', '.out'):
            if os.path.exists(b + e): os.remove(b + e)
    return seed, res
if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cc', required=True); p.add_argument('-n', type=int, default=100); p.add_argument('-s', type=int, default=0); p.add_argument('-j', type=int, default=3)
    p.add_argument('--tmp', default='/tmp/dropfuzz'); p.add_argument('--keep', action='store_true'); p.add_argument('-v', action='store_true'); p.add_argument('--let-else', action='store_true', help='with `let .. else`'); p.add_argument('--core', action='store_true', help='with `for` over iterators and `?`')
    p.add_argument('--box', action='store_true', help='with `Box` and `Vec`'); p.add_argument('--rc', action='store_true', help='with `Rc` and `Arc`; needs --box or --half'); p.add_argument('--half', action='store_true', help='with ways out of half-built values, blocks around boxes, constant conditions; turns on all of the others'); p.add_argument('--labels', action='store_true', help='with labelled blocks'); p.add_argument('--edition', default='2021')
    p.add_argument('--macros', action='store_true', help='with `assert_eq!`, `format!`, `matches!` and others around what moves')
    p.add_argument('--unwind', action='store_true', help='with a panic in every place in turn, which is caught')
    p.add_argument('--target', default='', help='for rustc and COMPILER; default: the host')
    a = p.parse_args(); setup(a); LET_ELSE = a.let_else; LABELS = a.labels; CORE = a.core; BOX = a.box; RC = a.rc; HALF = a.half; MACROS = a.macros; UNWIND = a.unwind
    # Is overflow checked with the options that COMPILER stands for?
    OVER = 'debug_assertions' in subprocess.run([a.cc, '--print', 'cfg'], capture_output=True, text=True).stdout.split()
    if HALF:
        LET_ELSE = LABELS = CORE = BOX = True; BOXED.append('L'); TYPES += ['L', 'L', 'bool', 'bool']; PARTS['L'] = [('d', 'D'), ('e', 'D')]; READS['L'] = [('d', 'D'), ('e', 'D')]
    if RC: TYPES += ['Rc<D>', 'Rc<D>', 'Arc<P>']; BOX_HEAD = RC_HEAD + BOX_HEAD
    if BOX:
        TYPES += [f'Box<{t}>' for t in BOXED] + ['Vec<D>', 'Vec<D>']
        for l in (READS, PARTS): l.update({f'Box<{t}>': l[t] for t in BOXED})
    os.makedirs(a.tmp, exist_ok=True); a.cc = os.path.abspath(a.cc)
    count = {}
    with ThreadPoolExecutor(a.j) as ex:
        for seed, (k, msg) in ex.map(lambda s: one(a, s), range(a.s, a.s + a.n)):
            count[k] = count.get(k, 0) + 1
            if k not in ('ok', 'rejected', 'endless') or k == 'rejected' and a.v: print(seed, k, '\n'.join(msg.split('\n')[:3]), flush=True)
    print(count); sys.exit(any(k in count for k in ('DIFF', 'COMPILE', 'HANG')) or not count.get('ok'))
