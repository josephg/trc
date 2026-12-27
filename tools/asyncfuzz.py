#!/usr/bin/env python3
"""asyncfuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--tmp DIR] [--keep] [-v] [--drops] [--closures] [--macros] [--parts] [--wide] [--unwind] [--coroutines] [--edition E] [--target T]
Random async fns and blocks: `.await` within operands, places and aggregates that are half done, in loops, conditions and patterns, borrows
across it. Each program polls its future 0, 1, 2 .. times and drops it then, until it is ready. With --drops values say when they are dropped, with --closures there are
`async` closures, called by reference and by value, that borrow, copy or use up what is around them. With --parts there are
closures, `async` closures and blocks, with and without `move`, in each other, boxed and given away, that use only parts of a variable.
With --wide there are slices, `&dyn`, fn pointers and Options of them, which take two registers.
With --coroutines each future is a `#[coroutine]` closure that is given a value with a `drop` whenever it goes on, and yields one.
All are accepted by rustc, whose output is compared with that of COMPILER."""
import argparse, os, random, re, sys
from concurrent.futures import ThreadPoolExecutor
import dropfuzz

HEAD = '''use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: u64) { if n >= 10 { num(n / 10); } ch(48 + (n % 10) as u8); }
struct Y<T>(u8, Option<T>);
impl<T> Unpin for Y<T> {}
impl<T> Future for Y<T> { type Output = T; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> { if self.0 == 0 { ch(b'r'); return Poll::Ready(self.1.take().unwrap()); } self.0 -= 1; ch(b'p'); Poll::Pending } }
fn y<T>(n: u8, x: T) -> Y<T> { ch(b'y'); Y(n, Some(x)) }
struct I<T>(T); impl<T> std::future::IntoFuture for I<T> { type Output = T; type IntoFuture = Y<T>; fn into_future(self) -> Y<T> { ch(b'i'); y(1, self.0) } }
trait V { fn v(&self) -> u64; fn say(&self) -> u64 { ch(b'='); num(self.v()); ch(b' '); self.v() } }
impl V for i32 { fn v(&self) -> u64 { *self as u32 as u64 } } impl V for u8 { fn v(&self) -> u64 { *self as u64 } } impl V for u64 { fn v(&self) -> u64 { *self } } impl V for bool { fn v(&self) -> u64 { *self as u64 } }
impl V for u128 { fn v(&self) -> u64 { (*self >> 64) as u64 ^ *self as u64 } } impl V for f64 { fn v(&self) -> u64 { self.to_bits() } } impl V for f32 { fn v(&self) -> u64 { self.to_bits() as u64 } }
impl V for &str { fn v(&self) -> u64 { let mut n = 0u64; for b in self.as_bytes() { n = n.wrapping_mul(31).wrapping_add(*b as u64); } n } }
impl V for [i32; 4] { fn v(&self) -> u64 { self[0].v() ^ self[1].v() << 8 ^ self[2].v() << 16 ^ self[3].v() << 24 } }
impl V for (u8, u64) { fn v(&self) -> u64 { self.0.v() ^ self.1 << 3 } }
#[derive(Clone, Copy)] struct S { a: i32, b: u8, c: u64, d: [i32; 4], e: (u8, u64) }
impl V for S { fn v(&self) -> u64 { self.a.v() ^ self.b.v() << 5 ^ self.c << 2 ^ self.d.v() ^ self.e.v() } }
impl S { fn get(&self, i: i32) -> i32 { self.a.wrapping_add(i) } fn set(&mut self, i: i32) -> i32 { self.a = self.a.wrapping_sub(i); self.a } }
impl V for Option<i32> { fn v(&self) -> u64 { match self { Some(x) => x.v() + 1, None => 0 } } }
impl V for Result<i32, u8> { fn v(&self) -> u64 { match self { Ok(x) => x.v(), Err(e) => e.v() + 7 } } }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(b'd'); num(self.0.v()); ch(b' '); } } impl V for D { fn v(&self) -> u64 { self.0.v() } }
struct P { a: D, n: u64, b: D } impl V for P { fn v(&self) -> u64 { self.a.v() * 3 + self.b.v() + self.n } }
fn at(a: i32) -> usize { (a & 3) as usize }
fn two<A: V, B: V>(a: A, b: B) -> u64 { a.say(); b.v() }
fn refs<A: V, B: V>(a: &A, b: B) -> u64 { a.say() ^ b.v() }
async fn gener<T: V>(x: T, n: u8) -> T { x.say(); y(n, ()).await; x.say(); x }
async fn pass<F: Future>(f: F) -> F::Output { ch(b'<'); let r = f.await; ch(b'>'); r }
async fn arms<A: V, B: V>(r: Result<A, u8>, b: B, n: u8) -> Result<B, u8> { match y(n, r).await { Ok(a) => both(a, b, n).await, Err(e) => Err(e) } }
async fn both<A: V, B>(a: A, b: B, n: u8) -> Result<B, u8> { a.say(); y(n, ()).await; Ok(b) }
async fn sum(a: &[i32], n: u8) -> i32 { let mut s = 0i32; for x in a.iter() { s = s.wrapping_add(*x); y(n, ()).await; } s }
async fn once<A, R>(a: A, f: impl AsyncFnOnce(A) -> R) -> R { ch(b'('); let r = f(a).await; ch(b')'); r }
async fn twice<A: Clone, R>(a: A, mut f: impl AsyncFnMut(A) -> R) -> R { f(a.clone()).await; ch(b'2'); f(a).await }
fn plain<A, F: Future>(a: A, f: impl FnOnce(A) -> F) -> F { let r = f(a); ch(b'f'); r }
struct Op<T>(T);
impl<T, U> std::ops::Add<U> for Op<T> { type Output = T; fn add(self, _: U) -> T { ch(b'+'); self.0 } }
impl<T, U> std::ops::Shl<U> for Op<T> { type Output = U; fn shl(self, u: U) -> U { ch(b'<'); u } }
impl<T, U> std::ops::AddAssign<U> for Op<T> { fn add_assign(&mut self, _: U) { ch(b'='); } }
impl<T, U> std::ops::Index<U> for Op<T> { type Output = T; fn index(&self, _: U) -> &T { ch(b'#'); &self.0 } }
async fn dy<'a, T>(f: impl Future<Output = T> + 'a) -> T { let f: Pin<Box<dyn Future<Output = T> + 'a>> = Box::pin(f); f.await }
// Overwrites the stack below, where nothing of a future may lie.
#[inline(never)] fn fill(n: u32) { let mut a = [0x7171717171717171u64; 16]; std::hint::black_box(&mut a); if n > 0 { fill(n - 1); } std::hint::black_box(&a); }
fn main() { let mut k = 0; loop {
    let mut done = false; let at = unsafe { LIVE };
    { let f = test(k as i32); let mut f = std::pin::pin!(f); let mut cx = Context::from_waker(Waker::noop()); num(k); ch(b':');
      for _ in 0..k { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { x.say(); done = true; break; } ch(b'|'); fill(400); } }
    live(at); ch(b'\\n'); if done || k > 60 { break; } k += 1;
} }
'''
PRIM = ['i32', 'i32', 'i32', 'u8', 'u64', 'bool', 'u128', 'f64', 'f32']
COPY = PRIM + ['&str', '[i32; 4]', '(u8, u64)', 'S', 'S', 'Option<i32>', 'Result<i32, u8>']
FIELDS = {'S': [('a', 'i32'), ('b', 'u8'), ('c', 'u64'), ('d', '[i32; 4]'), ('e', '(u8, u64)')], '(u8, u64)': [('0', 'u8'), ('1', 'u64')], '[i32; 4]': None}
DROPS = CLOS = MACROS = PARTS = CORO = WIDE = False
# For --wide: values of two registers or words, most of them pointers with something beside them; and large ones.
WIDES = {
    "Option<&str>": ['Some("abc")', 'Some("")', "None::<&str>"],
    "&'static [i32]": ["(&[1, 2, 3][..])", "(&[][..])", "(&[4, 5, 6][at(k) & 1..])"],
    "Option<&'static [i32]>": ["Some(&[7, 8][..])", "None::<&'static [i32]>"],
    "&'static dyn V": ["(&77i32 as &'static dyn V)", "(&5u8 as &'static dyn V)"],
    "Option<&'static dyn V>": ["Some(&(1u8, 9u64) as &'static dyn V)", "None::<&'static dyn V>"],
    "Option<u128>": ["Some(1u128 << 77)", "None::<u128>"],
    "(fn(u64) -> u64, u64)": ["(one_more as fn(u64) -> u64, 3u64)", "(flipped as fn(u64) -> u64, 1u64 << 35)"],
    "[u64; 20]": ["count::<20>()", "[9u64; 20]"],
    "[u64; 33]": ["count::<33>()", "[8u64; 33]"],
}
WIDE_HEAD = '''impl V for Option<&str> { fn v(&self) -> u64 { self.map_or(3, |x| x.v() + 1) } } impl V for Option<u128> { fn v(&self) -> u64 { self.map_or(5, |x| x.v() + 1) } }
impl V for &'static [i32] { fn v(&self) -> u64 { self.iter().fold(self.len() as u64, |n, x| n * 31 + x.v()) } } impl V for Option<&'static [i32]> { fn v(&self) -> u64 { self.map_or(7, |x| x.v() + 1) } }
impl V for &'static dyn V { fn v(&self) -> u64 { (**self).v() } } impl V for Option<&'static dyn V> { fn v(&self) -> u64 { self.map_or(9, |x| x.v() + 1) } }
fn count<const N: usize>() -> [u64; N] { std::array::from_fn(|i| i as u64) } impl<const N: usize> V for [u64; N] { fn v(&self) -> u64 { self.iter().fold(7, |n, x| (n ^ x).wrapping_mul(0x100000001b3)) } }
fn one_more(n: u64) -> u64 { n + 1 } fn flipped(n: u64) -> u64 { n ^ 1 } impl V for (fn(u64) -> u64, u64) { fn v(&self) -> u64 { (self.0)(self.1) } }
'''
# For --parts: a variable with parts in parts, in a box, and with a `drop`.
NEST = """struct N { a: u8, i: (u16, S), b: Box<S>, p: P, q: (u8, P) }
fn nest(n: i32) -> N { let s = |a: i32| S { a, b: 3, c: 1 << 33 | a as u64, d: [a, 7, 9, 1], e: (4, 1 << 34 | a as u64) }; N { a: 5, i: (6, s(n)), b: Box::new(s(n + 1)), p: P { a: D(n), n: 8, b: D(n + 2) }, q: (9, P { a: D(n + 3), n: 10, b: D(n + 4) }) } }
#[inline(never)] fn moved<T>(t: T) -> T { over(3); std::hint::black_box(t) }
#[inline(never)] fn over(n: u64) -> u64 { let a = std::hint::black_box([n; 70]); a[9] }
fn apply<R>(f: impl FnOnce(u8) -> R) -> R { let r = f(1); over(5); r }
type Later<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;
fn boxed<'a, T: 'a, F: std::future::Future<Output = T> + 'a>(f: impl FnOnce(u8) -> F + 'a) -> Box<dyn FnOnce(u8) -> Later<'a, T> + 'a> { Box::new(move |z| Box::pin(f(z))) }
"""

class Var:
    def __init__(s, name, ty, mut): s.name, s.ty, s.mut, s.gone = name, ty, mut, False
class Gen:
    def __init__(s, r): s.r, s.n, s.vars, s.fns, s.loops, s.base, s.ret, s.frozen = r, 0, [], [], [], 0, 'u64', 0
    def new(s): s.n += 1; return f'v{s.n}'
    def p(s, x): return s.r.random() < x
    def types(s): return COPY + list(WIDES) * WIDE + (['D', 'D', 'P', 'P'] if DROPS else [])
    def lit(s, t):
        r = s.r.randrange
        if t == 'i32': return f'{r(200)}i32'
        if t == 'u8': return f'{r(100)}u8'
        if t == 'u64': return f'{r(1 << 40)}u64'
        if t == 'bool': return s.r.choice(['true', 'false', '(k > 3)', '(k & 1 == 0)'])
        if t == 'u128': return f'{r(1 << 100)}u128'
        if t in ('f64', 'f32'): return f'{r(90)}.5{t}'
        if t == '&str': return s.r.choice(['"abc"', '"de"', '""'])
        if t in WIDES: return s.r.choice(WIDES[t])
        if t == 'D': return f'D({r(200)})'
        l = lambda u: s.lit(u)
        if t == '[i32; 4]': return f'[{l("i32")}, 7, {l("i32")}, k]'
        if t == '(u8, u64)': return f'({l("u8")}, {l("u64")})'
        if t == 'S': return f'(S {{ a: {l("i32")}, b: 3, c: {l("u64")}, d: {l("[i32; 4]")}, e: {l("(u8, u64)")} }})'
        if t == 'Option<i32>': return s.r.choice(['Some(k)', 'Some(77)', 'None::<i32>'])
        if t == 'Result<i32, u8>': return s.r.choice(['Ok::<i32, u8>(k)', 'Err::<i32, u8>(9)'])
        if t == 'P': return f'(P {{ a: {l("D")}, n: 5, b: {l("D")} }})'
        raise Exception(t)
    def place(s, t, mut=False):
        """A place of type t."""
        out = []
        def go(e, u, top):
            if u == t: out.append(e)
            if u in FIELDS and FIELDS[u]:
                for f, x in FIELDS[u]: go(f'{e}.{f}', x, False)
            if u == '[i32; 4]' and t == 'i32': out.append(f'{e}[{s.r.randrange(4)}]'); out.append(f'{e}[at(k)]')
        for v in s.vars[s.base:]:
            if not v.gone and (v.mut or not mut) and v.ty not in ('D', 'P'): go(v.name, v.ty, True)
        return s.r.choice(out) if out else None
    def awaited(s, t, d):
        """Something of type t behind an `.await`."""
        n = s.r.randrange(3); c = s.r.randrange(13)
        if c < 5: return f'y({n}, {s.expr(t, d - 1)}).await'
        if c == 5: return f'I({s.expr(t, d - 1)}).await'
        if c == 6: return f'gener({s.expr(t, d - 1)}, {n}).await'
        if c == 7: return f'pass(y({n}, {s.expr(t, d - 1)})).await'
        if c == 8 and t == 'i32':
            p = s.place('[i32; 4]')
            if p: return f'sum(&{p}, {n}).await'
        if c == 9: return s.r.choice(['pass(%s)', 'dy(%s)', 'Box::pin(%s)', 'pass(Box::pin(%s))']) % f'gener({s.expr(t, d - 1)}, {n})' + '.await'
        if c == 12:
            # an arm with an `.await`, and one that makes the result itself
            u = s.r.choice(s.types())
            return f'arms(Ok::<{u}, u8>({s.expr(u, d - 1)}), {s.expr(t, d - 1)}, {n}).await.unwrap_or_else(|_| panic!())'
        l = [f for f in s.fns if f[1] == t]
        if l: f = s.r.choice(l); return f'{f[0]}(' + ', '.join(s.expr(a, d - 1) for a in f[2]) + ').await'
        if CLOS and s.p(.6):
            # an `async` closure with one parameter
            u = s.r.choice(COPY if s.p(.8) else s.types()); x = s.expr(u, d - 1); v = s.new(); how = s.r.choice(['once', 'once', 'plain', 'twice', 'call', 'let']); mv = s.r.choice(['', ' move'])
            if u in ('D', 'P') and how == 'twice': how = 'once'
            keep = (s.loops, s.ret); s.loops, s.ret = [], t; s.vars.append(Var(v, u, True)); b = s.block(t, d - 1, fresh=how == 'twice') if how == 'twice' or s.p(.7) else s.expr(t, d - 1); s.vars.pop(); s.loops, s.ret = keep
            f = f'async{mv} |mut {v}: {u}| {b}'
            return f'{how}({x}, {f}).await' if how in ('once', 'plain', 'twice') else f'({f})({x}).await' if how == 'call' else f'{{ let mut f{v} = {f}; f{v}({x}).await }}'
        # a block: by reference, or with `move`
        keep = (s.loops, s.ret); s.loops, s.ret = [], t; b = s.block(t, d - 1, fresh=True); s.loops, s.ret = keep
        return s.r.choice(['async %s', 'async %s', 'async %s', 'pass(async %s)', 'dy(async %s)', 'Box::pin(async %s)']) % b + '.await'
    def macro(s, t, d):
        """Macros of core with `.await` in their operands. Both sides of a comparison are the same."""
        u = s.r.choice(['i32', 'i32', 'u8', 'u64', 'bool', 'u128', '&str', '[i32; 4]', '(u8, u64)', 'Option<i32>', 'Result<i32, u8>']); c = s.r.randrange(12); n = s.r.randrange(3)
        a = s.expr(u, d - 1); z = s.new(); m = f'y({n}, {z}).await'; w = s.r.choice(['', '', ', "{}", k', ', "{:?}", y(1, 3u8).await'])
        if s.p(.3): m = f'gener({m}, {n}).await'
        if c < 3: b = f'assert_eq!({m}, {z}{w});'
        elif c == 3: b = f'assert_eq!({z}, {m}{w});'
        elif c == 4: b = f'assert_eq!({m}, y({s.r.randrange(3)}, {z}).await{w});'
        elif c == 5: b = f'assert_ne!(({m}, 1), ({z}, y(1, 2).await){w});'
        elif c == 6: b = f'assert_ne!(y({n}, 7u64).await, 8{w}); assert!({m} == {z}{w});'
        elif c == 7: b = f'assert!(matches!({m}, q if q == {z}));'
        elif c == 8: b = f'format!("{{:?}},{{:?}}", {m}, y({n}, k).await).as_str().say();'
        elif c == 9: b = f'{{ use std::fmt::Write; let mut s = String::new(); write!(s, "{{0:?}}{{1}}{{0:?}}", {m}, y(1, 5).await).unwrap(); s.as_str().say(); }}'
        elif c == 10: b = f'dbg!({m}).say();'
        else: b = f'(match (&{m}, &y(1, {z}).await) {{ (p, q) => p == q }}).say();'
        return f'{{ let {z}: {u} = {a}; {b} {s.expr(t, d - 1)} }}'
    def parts(s, t, d):
        """A closure or an async block that uses parts of a variable, and what it gives."""
        r = s.r; v, w = s.new(), s.new(); out = [f'let mut {v}: N = nest({r.randrange(90)});']; ref = r.randrange(5); at = v
        if ref < 2: at = w; out.append(f'let {w} = &{"mut " if ref else ""}{v};')
        way = s.used(at, t, r.randrange(1, 3), [True, None, False][min(ref, 2)], True)
        return '{ ' + ' '.join(out) + f' {way} }}'
    def used(s, v, t, deep, shared, wait):
        """Of type t: code that makes something that uses parts of `v`, and calls or awaits it. `shared`: `v` is a `&`, or None: a `&mut`. `wait`: may there be an `.await`?"""
        r = s.r; asy = wait and s.p(.75); mv = 'move ' if s.p(.7) else ''; f = s.new()
        places = lambda u: [f'{v}.{x}' for x in {'i32': ['i.1.a', 'i.1.d[1]', 'b.a', 'b.d[0]'], 'u64': ['i.1.c', 'i.1.e.1', 'b.c', 'b.e.1', 'p.n', 'q.1.n'], 'u8': ['a', 'i.1.b', 'i.1.e.0', 'q.0'], 'S': ['i.1'], '[i32; 4]': ['i.1.d', 'b.d'], '(u8, u64)': ['i.1.e', 'b.e'], 'D': ['p.a', 'p.b', 'q.1.a', 'q.1.b'], 'P': ['p', 'q.1']}[u]]
        any_ = lambda l: r.choice(places(r.choice(l))); plain = ['i32', 'u64', 'u8', 'S', '[i32; 4]', '(u8, u64)', 'D', 'P']
        kind = r.randrange(4) if asy else 4; inside = asy; l = []; s.takes = kind == 1 # such a block takes what the closure has: it can be called only once
        stop = lambda: f'y({r.randrange(3)}, ()).await;' if inside else 'over(4);'
        for _ in range(r.randrange(1, 4)):
            c = r.randrange(9); n = s.new()
            if c < 3: l.append(f'{any_(plain)}.say();')
            elif c < 5: l.append(f'let {n} = &{any_(plain)}; {stop()} {n}.say();')
            elif c == 5 and not shared: l.append(f'{r.choice(places("u64"))} ^= 5; {stop()}')
            elif c == 6 and not shared: l.append(f'let {n} = &mut {r.choice(places("i32"))}; {stop()} *{n} ^= 3; {n}.say();')
            elif c == 7 and shared is False and s.p(.4): l.append(f'let {n} = {r.choice(places("D"))}; {stop()} {n}.say();'); s.takes = True
            else: l.append(stop())
        if t in ('i32', 'u64', 'u8', 'S', '[i32; 4]', '(u8, u64)') and s.p(.8): x = r.choice(places(t))
        else: x = s.lit(t)
        if deep > 1 and s.p(.6): takes = s.takes; x = s.used(v, t, deep - 1, shared, inside); s.takes |= takes or shared is not True and 'move ' in x
        b = '{ ' + ' '.join(l) + f' {stop()} {x} }}'
        if kind == 0: # a block
            return r.choice(['{%s}.await', 'moved(%s).await', 'pass(%s).await', 'Box::pin(%s).await', '{ let g = %s; over(2); moved(g).await }']) % f'async {mv}{b}'
        a = f'|_z: u8| {b}' if kind != 1 else f'|_z: u8| async {r.choice(["move ", "move ", mv])}{b}'
        c = (f'async {mv}' if kind > 1 and asy else mv) + a; w = '.await' if asy else ''
        static = t.replace('&str', "&'static str")
        boxed = f'(moved(Box::new({c}) as Box<dyn FnOnce(u8) -> {static}>))(1)'
        if asy: boxed = f'(moved(boxed({c})))(1).await'
        l = [f'apply({c}){w}', f'apply(moved({c})){w}', f'moved(apply({c})){w}', f'{{ let mut {f} = moved({c}); let g = {f}(1); over(6); g{w} }}', f'{{ let mut {f} = {c}; {f}(1){w} }}', boxed]
        if asy: l += [f'once(1u8, {c}).await', f'plain(1u8, {c}).await'] + ([] if s.takes else [f'twice(1u8, {c}).await'])
        return r.choice(l)
    def expr(s, t, d):
        r = s.r
        if MACROS and d > 0 and s.p(.15): return s.macro(t, d)
        if PARTS and d > 0 and s.p(.25): return s.parts(t, d)
        if d <= 0 or s.p(.12):
            if t in ('D', 'P'):
                l = [v for v in s.vars[max(s.base, s.frozen):] if v.ty == t and not v.gone]
                if l and s.p(.6): v = r.choice(l); v.gone = True; return v.name
            p = s.place(t)
            return p if p and s.p(.7) else s.lit(t)
        if s.p(.4): return s.awaited(t, d)
        e = lambda u: s.expr(u, d - 1)
        if s.p(.12):
            c = e('bool'); save = [v.gone for v in s.vars]; a = s.block(t, d - 1); g1 = [v.gone for v in s.vars[:len(save)]]
            for v, g in zip(s.vars, save): v.gone = g
            b = s.block(t, d - 1)
            for v, g in zip(s.vars, g1): v.gone |= g
            return f'(if {c} {a} else {b})'
        if s.p(.12):
            # overloaded operators
            u = r.choice(s.types()); c = r.randrange(4)
            if c == 0: a = e(u); return f'(Op({a}) << {e(t)})'
            if c == 1 and t in COPY: a = e(t); return f'(Op({a})[{e(u)}])'
            if c == 2: a, o = e(t), s.new(); return f'{{ let mut {o} = Op({a}); {o} += {e(u)}; {o}.0 }}'
            a = e(t); return f'(Op({a}) + {e(u)})'
        if s.p(.08): return s.block(t, d - 1) if s.p(.5) else f'({s.block(t, d - 1)})'
        if s.p(.08) and t not in ('D', 'P'):
            f, x = s.freeze(lambda: (e('Option<i32>'), s.expr(t, d - 1))); m = s.new(); s.vars.append(Var(m, 'i32', False)); y = s.freeze(lambda: s.expr(t, d - 1)); s.vars.pop()
            return f'(match {f} {{ Some({m}) if {m} > 9 => {y}, _ => {x} }})'
        if t == 'i32':
            c = r.randrange(10)
            if c < 3: return f'({e(t)} {r.choice(["^", "|", "&"])} {e(t)})'
            if c == 3: return f'{e(t)}.wrapping_mul({e(t)})'
            if c == 4: return f'{e("S")}.get({e(t)})'
            if c == 5:
                p = s.place('S')
                if p: return f'{p}.get({e(t)})'
            if c == 6: return f'{e("[i32; 4]")}[at({e(t)})]'
            if c == 7:
                p = s.place('[i32; 4]')
                if p: return f'{p}[at({e(t)})]'
            if c == 8: return f'({e("u8")} as i32)'
            return f'({e(t)} ^ {e(t)})'
        if t == 'u8': return f'({e("i32")} as u8)' if s.p(.5) else f'{e("(u8, u64)")}.0'
        if t == 'u64':
            c = r.randrange(5)
            if c == 0: return f'two({e(r.choice(s.types()))}, {e(r.choice(s.types()))})'
            if c == 1:
                u = r.choice(COPY); p = s.place(u)
                if p: return f'refs(&{p}, {e(r.choice(s.types()))})'
            if c == 2: return f'refs(&{s.expr(r.choice(s.types()), d - 1)}, {e(r.choice(COPY))})'
            if c == 3: return f'{e(r.choice(s.types()))}.say()'
            return f'({e(t)} ^ {e(t)})'
        if t == 'bool':
            c = r.randrange(4)
            if c == 0: a = e(t); return f'({a} {r.choice(["&&", "||"])} {s.freeze(lambda: e(t))})'
            if c == 1: return f'!{e(t)}'
            return f'({e("i32")} {r.choice(["<", "==", ">="])} {e("i32")})'
        if t == 'u128': return f'({e(t)} ^ {e(t)})' if s.p(.6) else f'({e("u64")} as u128)'
        if t in ('f64', 'f32'): return f'({e(t)} {r.choice("+-*")} {e(t)})' if s.p(.6) else f'({e("i32")} as {t})'
        if t in WIDES: return f'(if {e("bool")} {{ {s.lit(t)} }} else {{ {s.lit(t)} }})'
        if t == '&str': return f'(if {e("bool")} {{ "one" }} else {{ "three" }})'
        if t == '[i32; 4]': return f'[{e("i32")}, {e("i32")}, {e("i32")}, {e("i32")}]' if s.p(.8) else f'[{e("i32")}; 4]'
        if t == '(u8, u64)': return f'({e("u8")}, {e("u64")})'
        if t == 'Option<i32>': return f'Some({e("i32")})' if s.p(.7) else 'None::<i32>'
        if t == 'Result<i32, u8>': return f'Ok::<i32, u8>({e("i32")})' if s.p(.6) else f'Err::<i32, u8>({e("u8")})'
        if t == 'S':
            f = FIELDS['S'][:]; r.shuffle(f); k = r.randrange(1, 6) if s.p(.4) else 5
            l = [f'{a}: {e(b)}' for a, b in f[:k]]
            if k < 5: l.append(f'..{e("S")}')
            return f'(S {{ {", ".join(l)} }})'
        if t == 'D': return f'D({e("i32")})'
        if t == 'P': f = [f'a: {e("D")}', f'n: {e("u64")}', f'b: {e("D")}']; r.shuffle(f); return f'(P {{ {", ".join(f)} }})'
        raise Exception(t)
    def freeze(s, f):
        """Runs f where nothing from outside may be moved: it may run not at all, or again."""
        k, s.frozen = s.frozen, len(s.vars); r = f(); s.frozen = k; return r
    def block(s, t, d, fresh=False):
        n = len(s.vars); k = s.frozen
        if fresh: s.frozen = n # else the block captures it by value
        l = [s.stmt(d) for _ in range(s.r.randrange(0, 4))]; x = s.expr(t, d)
        del s.vars[n:]; s.frozen = k
        return '{ ' + ' '.join(l + [x]) + ' }'
    def stmt(s, d):
        r = s.r; c = r.randrange(20); e = lambda u: s.expr(u, d - 1)
        if c < 4:
            t = r.choice(s.types()); x = e(t); n = s.new(); m = s.p(.6); s.vars.append(Var(n, t, m)); return f'let {"mut " if m else ""}{n}: {t} = {x};'
        if c == 4:
            p = s.place('i32', True)
            if p: return f'{p} {r.choice(["=", "^=", "|=", "&="])} {e("i32")};'
        if c == 5:
            p = s.place('[i32; 4]', True)
            if p: return f'{p}[at({e("i32")})] {r.choice(["=", "^="])} {e("i32")};'
        if c == 6:
            t = r.choice(COPY); p = s.place(t, True)
            if p: return f'{p} = {e(t)};'
        if c == 7 and d > 0:
            i = s.new(); s.loops.append(None); b = s.freeze(lambda: s.block('u64', d - 1)); s.loops.pop(); return f'for {i} in 0..{r.randrange(1, 4)} {{ {b}.say(); }}'
        if c == 8 and d > 0:
            i = s.new(); s.loops.append(None); q = s.freeze(lambda: (s.expr('bool', d - 1), s.block('u64', d - 1))); s.loops.pop(); return f'let mut {i} = 0; while {{ {i} += 1; {i} < {r.randrange(2, 5)} }} && {q[0]} {{ {q[1]}.say(); }}'
        if c == 9 and s.loops: x = s.freeze(lambda: s.expr('bool', d - 1)); return f'if {x} {{ {r.choice(["break", "continue"])}; }}'
        if c == 10 and d > 0: x = s.freeze(lambda: (s.expr('bool', d - 1), s.expr(s.ret, d - 1))); return f'if {x[0]} {{ return {x[1]}; }}'
        if c == 11: x = e('Option<i32>'); z = s.freeze(lambda: s.expr(s.ret, 0)); n = s.new(); s.vars.append(Var(n, 'i32', False)); return f'let Some({n}) = ({x}) else {{ return {z}; }};'
        if c == 12:
            t = r.choice(COPY); p = s.place(t)
            if p: n = s.new(); return f'{{ let {n} = &{p}; {e(r.choice(COPY))}.say(); {n}.say(); }}'
        if c == 13:
            p = s.place('S', True)
            if p: n = s.new(); return f'{{ let {n} = &mut {p}; {n}.a ^= {s.freeze(lambda: "y(1, 5).await")}; {n}.set(3); }}'
        if c == 14 and d > 0:
            a, b = s.new(), s.new(); x = e('(u8, u64)'); s.vars += [Var(a, 'u8', False), Var(b, 'u64', True)]; return f'let ({a}, mut {b}) = {x};'
        if c == 15: # temporaries of the statement, across an await
            t, n = r.choice(s.types()), s.new(); x = e(t); return r.choice([f'match &{x} {{ {n} => {{ {e("i32")}.say(); {n}.say(); }} }}', f'if let {n} @ 0..=50 = refs(&{x}, {e("u8")}) {{ {n}.say(); }}'])
        if c == 16: t, n = r.choice(s.types()), s.new(); x = e(t); return f'{{ let {n} = &{x}; {e(r.choice(s.types()))}.say(); {n}.say(); }}'
        if c == 17: t, n = r.choice(s.types()), s.new(); return f'{{ let ({n}, _) = &({e(t)}, {e(r.choice(s.types()))}); y(1, ()).await; {n}.say(); }}'
        if c == 18: return s.longer(e)
        t = r.choice(s.types()); return f'{e(t)}.say();' if s.p(.6) else f'let _ = {e(t)};'
    def longer(s, e):
        """Temporaries that live longer than the block, the arm or the macro they are in, over whatever comes before their use."""
        t, n = s.r.choice(s.types()), s.new()
        x = e(t)
        then = f'{e(s.r.choice(s.types()))}.say(); y(1, ()).await; {n}.say();'
        form = s.r.randrange(6)
        if form == 0: return f'refs(&*std::pin::pin!({x}), {e(s.r.choice(COPY))}).say();'
        if form == 1: return f'match std::pin::pin!({x}) {{ {n} => {{ {then} }} }}'
        if form == 2: let = f'let {n} = std::pin::pin!({x});'
        elif form == 3: let = f'let ({n}, _) = (std::pin::pin!({x}), &1);'
        elif form == 4: let = f"let {n} = {{ ch(b'l'); &{x} }};"
        else:
            t = s.r.choice(COPY)
            let = f'let {n} = if k & 1 == 0 {{ std::pin::pin!({s.lit(t)}) }} else {{ std::pin::pin!({s.lit(t)}) }};'
        # In a block of its own, or up to the end of the one that it is in.
        return f'{{ {let} {then} }}' if s.p(.3) else f'{let} {then}'
    def fn(s, name, ret, args, d):
        s.vars = [Var('k', 'i32', False)]; l = []
        for t in args: n = s.new(); m = s.p(.5); s.vars.append(Var(n, t, m)); l.append(f'{"mut " if m else ""}{n}: {t}')
        s.ret = ret
        l = [x for x in l]; s.frozen = 0; b = s.block(ret, d)
        return f'async fn {name}({", ".join(["k: i32"] + l)}) -> {ret} {b}\n'
def unwinding(p):
    """As in dropfuzz.py: again and again, each time with a panic after one more of the things it says."""
    a = 'fn ch(c: u8) { unsafe { putchar(c as i32); } }'; assert p.count(a) == 1 and p.count('fn main() {') == 1
    p = p.replace(a, 'static mut EV: i32 = 0; fn ch(c: u8) { unsafe { putchar(c as i32); if EV > 0 && (c < 48 || c > 57) { EV -= 1; if EV == 0 { std::panic::resume_unwind(Box::new(c)); } } } }')
    return p.replace('fn main() {', 'fn main() { let mut n = 1; loop { unsafe { EV = n; } let r = std::panic::catch_unwind(run); let over = unsafe { let e = EV; EV = 0; e > 0 }; ch(if r.is_ok() { b\'+\' } else { b\'/\' }); ch(10); if over || r.is_ok() || n > 3000 { return; } n += 1 + n / 32; } }\nfn run() {')
# For --coroutines: what stands for the futures.
COHEAD = '''#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
use std::{ops::{Coroutine, CoroutineState::*}, pin::Pin};
macro_rules! aw { ($e:expr) => { match Co::co($e) { mut f => { let mut a = D(1); loop { match unsafe { Pin::new_unchecked(&mut f) }.resume(a) { Yielded(x) => a = yield x, Complete(r) => break r } } } } } }
trait Co { type G: Coroutine<D, Yield = D, Return = Self::R>; type R; fn co(self) -> Self::G; }
impl<G: Coroutine<D, Yield = D>> Co for G { type G = G; type R = G::Return; fn co(self) -> G { self } }
impl<T> Co for I<T> { type G = Y<T>; type R = T; fn co(self) -> Y<T> { ch(b'i'); y(1, self.0) } }
impl<T> Coroutine<D> for Y<T> { type Yield = D; type Return = T; fn resume(mut self: Pin<&mut Self>, a: D) -> std::ops::CoroutineState<D, T> { a.say(); if self.0 == 0 { ch(b'r'); return Complete(self.1.take().unwrap()); } self.0 -= 1; ch(b'p'); Yielded(D(self.0 as i32 + 100)) } }
'''
def opening(p, i):
    """Where the operand of the `.await` at i begins."""
    while True:
        c = p[i - 1]
        if c in ')]}':
            depth = 0
            while True:
                i -= 1
                depth += (p[i] in ')]}') - (p[i] in '([{')
                if depth == 0: break
            m = re.search(r'async (move )?$', p[:i])
            if m and p[i] == '{': return m.start()
        elif c.isalnum() or c in '_.:!': i -= 1
        else: return i
def coroutines(p):
    """The same program with coroutines."""
    names = p[p.index('extern "C"'):p.index('impl<T> Future for Y<T>')]
    rest = p[p.index('trait V {'):]
    p = COHEAD + names + p[p.index('fn y<T>('):p.index('struct I<T>(T);')] + 'struct I<T>(T);' + '\n' + rest
    # `async` closures are another matter.
    p = '\n'.join(l for l in p.split('\n') if 'AsyncFn' not in l and 'fn plain<' not in l)
    while '.await' in p:
        i = p.index('.await'); b = opening(p, i); p = p[:b] + 'aw!(' + p[b:i] + ')' + p[i + 6:]
    p = re.sub(r'async fn (\w+)([^{]*?) -> ([^{]*?) \{', r'fn \1\2 -> impl Coroutine<D, Yield = D, Return = \3> { #[coroutine] static move |given: D| { given.say(); ', p)
    # Each of these fns ends its line.
    p = '\n'.join(l + ' }' if '#[coroutine] static move |given: D| { given.say(); ' in l and l.startswith('fn ') else l for l in p.split('\n'))
    p = re.sub(r'async (move )?\{', lambda m: f'#[coroutine] static {m.group(1) or ""}|_: D| {{', p)
    p = p.replace('<F: Future>', '<F: Coroutine<D, Yield = D>>').replace('F::Output', 'F::Return')
    p = re.sub(r'(impl|dyn) Future<Output = T>', r'\1 Coroutine<D, Yield = D, Return = T>', p)
    p = p.replace('let mut cx = Context::from_waker(Waker::noop()); ', '').replace('if let Poll::Ready(x) = f.as_mut().poll(&mut cx) {', 'if let Complete(x) = f.as_mut().resume(D(2)) {')
    return p
def program(seed):
    g = Gen(random.Random(seed)); out = HEAD + dropfuzz.ALLOC
    fns = []
    for i in range(g.r.randrange(0, 4)):
        t = g.r.choice(g.types()); a = [g.r.choice(g.types()) for _ in range(g.r.randrange(0, 4))]
        out += g.fn(f'f{i}', t, a, 2); g.fns.append((f'f{i}', t, ['i32'] + a))
    if PARTS: out += NEST
    if WIDE: out += WIDE_HEAD
    if MACROS: out = out.replace('fn main() { ', 'fn main() { dbg!(1); ')
    turn = coroutines if CORO else lambda p: p
    return turn(out.replace('Option<&str>', "Option<&'static str>").replace('&str, ', "&'static str, ").replace(': &str', ": &'static str").replace('-> &str', "-> &'static str") + g.fn('test', 'u64', [], 3))
if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cc', required=True); p.add_argument('-n', type=int, default=100); p.add_argument('-s', type=int, default=0); p.add_argument('-j', type=int, default=3)
    p.add_argument('--tmp', default='/tmp/asyncfuzz'); p.add_argument('--keep', action='store_true'); p.add_argument('-v', action='store_true'); p.add_argument('--drops', action='store_true', help='with values that have a `drop`'); p.add_argument('--closures', action='store_true', help='with `async` closures')
    p.add_argument('--macros', action='store_true', help='with `assert_eq!`, `format!`, `dbg!` and others around `.await`')
    p.add_argument('--parts', action='store_true', help='with closures and blocks that use parts of a variable')
    p.add_argument('--wide', action='store_true', help='with slices, trait objects, fn pointers and Options of them, and large arrays')
    p.add_argument('--unwind', action='store_true', help='with a panic in every place in turn, which is caught')
    p.add_argument('--coroutines', action='store_true', help='with coroutines in place of futures, for the real std and edition 2024')
    p.add_argument('--edition', default='2021'); p.add_argument('--target', default='', help='for rustc and COMPILER; default: the host')
    a = p.parse_args()
    if a.coroutines: a.edition, a.real = '2024', ['--std', 'real']; os.environ['RUSTC_BOOTSTRAP'] = '1'
    dropfuzz.setup(a); DROPS = a.drops; CLOS = a.closures; MACROS = a.macros; PARTS = a.parts; WIDE = a.wide; CORO = a.coroutines; dropfuzz.program = program; dropfuzz.UNWIND = a.unwind; dropfuzz.EVENT = unwinding if a.unwind else None; os.makedirs(a.tmp, exist_ok=True); a.cc = os.path.abspath(a.cc)
    count = {}
    with ThreadPoolExecutor(a.j) as ex:
        for seed, (k, msg) in ex.map(lambda s: dropfuzz.one(a, s), range(a.s, a.s + a.n)):
            count[k] = count.get(k, 0) + 1
            if k not in ('ok', 'rejected') or k == 'rejected' and a.v: print(seed, k, '\n'.join(msg.split('\n')[:4]), flush=True)
    print(count); sys.exit(any(k in count for k in ('DIFF', 'COMPILE', 'HANG')) or not count.get('ok'))
