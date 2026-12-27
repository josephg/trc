#!/usr/bin/env python3
"""loopfuzz.py --cc COMPILER [--flags=OPTIONS_FOR_IT] [-n PROGRAMS] [-s SEED] [-j JOBS] [-t TARGET,..] [--show SEED]
Random loops in which checks fail: what an optimiser moves out of a loop, or past a check, must not be seen. There are raw pointers that are only valid if a certain check before them did not fail
(else they point nowhere), checked arithmetic and bounds checks on values that are the same in each round, loops of no rounds, `continue` and `break`, writes through other pointers to what is read, and
output between, so that the order counts. Half of the programs also get `&T` of random types, with and without a cell somewhere in them (in arrays, enums, unions, closures, ..), that are written in
the loop through another reference, a raw pointer out of the cell or a call, and read next to their parts that never change. What is expected is what rustc's program prints, with and without optimisations, and if it panics.
20 programs go into one file, with 8 sets of arguments each; which one is run comes through stdin, as a panic ends the process. (`regfuzz.py` has all in one process, so nothing panics there.)"""
import argparse, os, random, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
PER = 20; SETS = 8
class Gen:
    """`ok`: checks that did not fail if we get here."""
    def __init__(s, seed):
        s.r = random.Random(seed); s.n = 0; s.calm = s.r.random() < .5 # calm: no writes, calls and jumps
        # Parameters `&T`: their types, how one is made, what can be read (`E`: the parameter), and what leads to a `*mut u32` in a cell.
        s.h = [s.shape() for _ in range(2)] if s.r.random() < .5 else []; s.reads = [x.replace('E', f'(*h{i})') for i, t in enumerate(s.h) for x in t[2]]; s.ways = [x.replace('E', f'(*h{i})') for i, t in enumerate(s.h) for x in t[3]]
        if s.h: s.reads += [x.replace('E', '(*h2)') for x in s.h[0][2]] + ['cl(0)', 'dy(0)']; s.ways += [x.replace('E', '(*h2)') for x in s.h[0][3]]
    def shape(s, d=3):
        r = s.r; k = r.random()
        if d == 0 or k < .1:
            v = f'{r.randint(1, 60)}'
            return r.choice([('u32', v, ['E'], []), ('Cell<u32>', f'Cell::new({v})', ['E.get()'], ['E.as_ptr()']), ('Cell<u32>', f'Cell::new({v})', ['E.get()'], ['E.as_ptr()']), ('UnsafeCell<u32>', f'UnsafeCell::new({v})', ['(unsafe { *E.get() })'], ['E.get()']),
                ('AtomicU32', f'AtomicU32::new({v})', ['E.load(Relaxed)'], ['E.as_ptr()']), ('MaybeUninit<Cell<u32>>', f'MaybeUninit::new(Cell::new({v}))', ['(unsafe { (*E.as_ptr()).get() })'], ['(unsafe { (*E.as_ptr()).as_ptr() })']),
                ('RefCell<u32>', f'RefCell::new({v})', ['*E.borrow()'], ['E.as_ptr()'])])
        t, i, rd, wr = s.shape(d - 1); at = lambda p: ([x.replace('E', p) for x in rd], [x.replace('E', p) for x in wr]); n = str(r.randint(1, 60))
        c = r.choice(['tup', 'tup', 'arr', 'st', 'st', 'opt', 'en', 'un', 'md', 'box', 'rc', 'ref', 'mu'])
        if c == 'tup': a, b = at('E.1'); return f'(u32, {t}, u8)', f'({n}, {i}, 3)', a + ['E.0', '(E.2 as u32)'], b
        if c == 'arr': (a, b), (e, g) = at('E[1]'), at('E[0]'); return f'[{t}; 2]', f'[{i}, {i}]', a + e, b + g
        if c == 'st': a, b = at('E.b'); return f'St<{t}>', f'St {{ a: {n}, b: {i}, c: [{n}, 4] }}', a + ['E.a', 'E.c[1]', 'E.c[i & 1]'], b
        # Only parts that are read with `match`: what comes out is a `&`.
        if c in ('opt', 'en'): q = 'E.as_ref().unwrap()' if c == 'opt' else 'E.a()'; a, b = at('(*' + q + ')'); return (f'Option<{t}>', f'Some({i})', a + ['(E.is_some() as u32)'], b) if c == 'opt' else (f'En<{t}>', f'En::A({n}, {i})', a + ['E.n()'], b)
        if c == 'un': a, b = at('(*(unsafe { &*E.v }))'); return f'Un<{t}>', f'Un {{ v: ManuallyDrop::new({i}) }}', a, b
        if c == 'mu': a, b = at('(*(unsafe { &*E.as_ptr() }))'); return f'MaybeUninit<{t}>', f'MaybeUninit::new({i})', a, b
        w = {'md': 'ManuallyDrop', 'box': 'Box', 'rc': 'Rc', 'ref': ''}[c]; a, b = at('(*E)')
        return (f"&'static {t}", f'&*Box::leak(Box::new({i}))', a, b) if c == 'ref' else (f'{w}<{t}>', f'{w}::new({i})', a, b)
    def id(s, p): s.n += 1; return f'{p}{s.n}'
    # Each guard: its value, and the pointer that is valid behind it.
    G = {'i': ('v[i]', 'pi'), 'j': ('v[j]', 'pj'), 'sub': ('(a - b)', 'ps'), 'mul': ('(a * c)', 'pm'), 'add': ('(b + d)', 'pa'), 'div': ('(a / e)', 'pd'), 'opt': ('o.unwrap()', 'po')}
    def val(s, ok, ix):
        r = s.r; k = r.random()
        if s.calm and k > .5: k = r.random() * .5 if r.random() < .6 else k
        if s.h and r.random() < .35: return r.choice(s.reads)
        valid = sorted(g for g in ok if g in s.G or g == 'n')
        if k < .35 and valid: g = r.choice(valid); return 'unsafe { *pn }' if g == 'n' else f'unsafe {{ *{s.G[g][1]} }}'
        if k < .5: return r.choice(['*y', 'unsafe { *q }', 'cell.get()', 'unsafe { *w.add(1) }', 'unsafe { *q.add(1) }'])
        if k < .65 and ix: return r.choice([f'({r.choice(ix)} as u32)', f'v[{r.choice(ix)} % 4]', f'v[{r.choice(ix)}]' if r.random() < .3 else f'*v.get({r.choice(ix)}).unwrap_or(&9)'])
        if k < .75: return r.choice(['a.wrapping_mul(c)', '(a ^ b)', '(d >> 3)', '(v.len() as u32)', 'a.wrapping_sub(b)', '(i.wrapping_add(j) as u32)'])
        if k < .85: g = r.choice(list(s.G)); ok.add(g); return s.G[g][0]
        return r.choice(['a', 'b', 'd', 's', '3'])
    def cond(s, ok, ix): return f'{s.val(ok, ix)} {r_op(s.r)} {s.val(ok, ix)}' if s.r.random() < .5 else f'{s.val(ok, ix)} % {s.r.randint(2, 4)} == {s.r.randint(0, 1)}'
    def stmt(s, d, ok, ix, lab):
        r = s.r; k = r.random() * (.47 if s.calm and r.random() < .9 else 1)
        if s.h and r.random() < (.05 if s.calm else .25):
            p = r.choice(s.ways + ['zz', 'zz'])
            if r.random() < .5: x, y = r.choice(s.reads), r.choice(s.reads); return f's = s.wrapping_mul(31) ^ {x}; ' + r.choice([f'unsafe {{ *{p} ^= 9; }} ', f'poke({p}); ', f's ^= cl(1); ', f'unsafe {{ *{p} = (s & 255) + 1; }} ']) + f's = s.wrapping_mul(31) ^ {x} ^ {y}; '
            o = set(ok); x = s.val(o, ix); t = r.choice([f'unsafe {{ *{p} = {x}; }} ', f'poke({p}); ', f'unsafe {{ *{p} ^= 9; }} ', f's ^= cl({r.randint(0, 3)}); ', f's ^= dy({r.randint(0, 3)}); ', f'{{ let x_ = {x}; unsafe {{ *zz = x_; }} }} '])
            if x in t: ok |= o # else the check in it is not in the program
            return t
        if k < .22: g = r.choice(list(s.G)); ok.add(g); return f's ^= {s.G[g][0]}; '
        if k < .47: return f's = s.wrapping_mul(31) ^ {s.val(ok, ix)}; '
        if k < .52: return f's = s {r.choice("+-")} {s.val(ok, ix)}; ' if r.random() < .3 else f'if s > 1 << 30 {{ s = 1; }} s = s + ({s.val(ok, ix)} & 7); '
        if k < .6: return f'put({s.val(ok, ix)}); '
        if k < .63: x = s.val(ok, ix); return f'unsafe {{ *w.add(({s.val(ok, ix)} & 1) as usize) = {x}; }} ' # the value comes first
        if k < .68: return r.choice(['unsafe { *w = s; } ', 'cell.set(s & 63); ', 'unsafe { *w.add(1) ^= 5; } '])
        if k < .76: c = s.cond(ok, ix); o = set(ok); x = s.stmt(d - 1, o, ix, lab); return f'if {c} {{ {x}}} ' + (f'else {{ {s.stmt(d - 1, set(ok), ix, lab)}}} ' if r.random() < .3 else '')
        if k < .83 and lab: c = s.cond(ok, ix); return f'if {c} {{ {r.choice(["continue", "continue", "break"])} {r.choice(lab)}; }} '
        if d > 0: return s.loop(d - 1, ok, ix, lab)
        return f'let {s.id("t")} = {s.val(ok, ix)}; '
    def loop(s, d, ok, ix, lab):
        r = s.r; l = s.id("'l"); k = r.random(); i = s.id('k'); o = set(ok); n = r.choice(['n', 'n', 'n', 'm', '3', 'v.len()'])
        inside = lambda: ''.join(s.stmt(d, o, ix + [i], lab + [l]) for _ in range(r.randint(1, 4)))
        if n == 'n': o.add('n')
        if k < .4: return f'{l}: for {i} in 0..{n} {{ {inside()}}} '
        if k < .6: return f'let mut {i} = 0; {l}: while {i} < {n} {{ {i} += 1; {inside()}}} '
        if k < .7: x = inside(); return f'let mut {i} = {n}; {l}: while {i} > 0 {{ {i} -= 1; {x}}} '
        if k < .8: o.discard('n'); return f'{l}: for ({i}, e_) in v.iter().enumerate() {{ s ^= *e_; {inside()}}} '
        if k < .9: o.discard('n'); return f'let mut {i} = 0; {l}: while {i} < 3 && {s.cond(o, ix)} {{ {i} += 1; {inside()}}} '
        o.discard('n'); return f'let mut {i} = 0; {l}: loop {{ {i} += 1; if {i} > {r.randint(0, 4)} {{ break; }} {inside()}}} '
    def text(s):
        ok = set(); b = s.loop(2, ok, [], []); b += s.stmt(1, ok, [], []) if s.r.random() < .5 else ''
        if s.h:
            (a, i, _, w), (e, g, _, u) = s.h; T = 'n: usize, m: usize, i: usize, j: usize, a: u32, b: u32, c: u32, d: u32, e: u32, o: Option<u32>, v: &[u32], y: &u32, cell: &Cell<u32>, q: *const u32, w: *mut u32, p: &P'; N = 'n, m, i, j, a, b, c, d, e, o, v, y, cell, q, w, p'
            z = s.r.choice([x.replace('E', 'x0') for x in w] + [x.replace('E', 'x1') for x in u] or ['cell.as_ptr()'])
            return (f'#[inline(never)] fn f({T}) -> u32 {{ let x0: {a} = {i}; let x1: {e} = {g}; let zz: *mut u32 = {z}; let k = Cell::new(b); let cl = move |x: u32| {{ k.set(k.get() ^ x); k.get() ^ (x + c) }}; let t = Cell::new(3u32); let dy = |x: u32| {{ t.set(t.get() ^ x); t.get() ^ d }}; '
                f'let r = g({N}, &x0, &x1, {s.r.choice(["&x0", "&x0", "&" + i])}, zz, &cl, &dy); std::mem::forget((x0, x1)); r }}\n#[inline(never)] fn g<C: Fn(u32) -> u32>({T}, h0: &{a}, h1: &{e}, h2: &{a}, zz: *mut u32, cl: &C, dy: &dyn Fn(u32) -> u32) -> u32 {{ let P {{ pn, pi, pj, ps, pm, pa, pd, po }} = *p; let mut s = 1u32; {b}s }}\n')
        return ('#[inline(never)] fn f(n: usize, m: usize, i: usize, j: usize, a: u32, b: u32, c: u32, d: u32, e: u32, o: Option<u32>, v: &[u32], y: &u32, cell: &Cell<u32>, q: *const u32, w: *mut u32, p: &P) -> u32 { '
            'let P { pn, pi, pj, ps, pm, pa, pd, po } = *p; let mut s = 1u32; ' + b + 's }\n')
def r_op(r): return r.choice(['<', '==', '>', '!='])
PRE = '''#![allow(warnings)]
use std::{cell::{Cell, RefCell, UnsafeCell}, mem::{ManuallyDrop, MaybeUninit}, rc::Rc, sync::atomic::{AtomicU32, Ordering::Relaxed}};
pub struct St<T> { a: u32, b: T, c: [u32; 2] } pub enum En<T> { N, A(u32, T) } pub union Un<T> { v: ManuallyDrop<T>, b: u8 }
impl<T> En<T> { fn a(&self) -> &T { match self { En::A(_, x) => x, En::N => panic!() } } fn n(&self) -> u32 { match self { En::A(n, _) => *n, En::N => 0 } } }
#[inline(never)] fn poke(p: *mut u32) { unsafe { *p = (*p).wrapping_mul(5) & 1023; } }
extern "C" { fn putchar(c: i32) -> i32; }
#[cfg(not(target_family = "wasm"))] extern "C" { fn getchar() -> i32; fn fflush(f: *const u8) -> i32; }
#[cfg(target_family = "wasm")] #[link(wasm_import_module = "wasi_snapshot_preview1")] extern "C" { fn fd_read(f: i32, v: *const (*mut u8, usize), n: usize, got: *mut usize) -> i32; }
#[cfg(target_family = "wasm")] unsafe fn getchar() -> i32 { let (mut c, mut got) = (0u8, 0); fd_read(0, &(&mut c as *mut u8, 1), 1, &mut got); c as i32 }
#[cfg(target_family = "wasm")] unsafe fn fflush(f: *const u8) -> i32 { 0 }
fn put(v: u32) { unsafe { putchar(97 + (v % 26) as i32); putchar(97 + (v / 26 % 26) as i32); fflush(0 as *const u8); } }
#[derive(Clone, Copy)] struct P { pn: *const u32, pi: *const u32, pj: *const u32, ps: *const u32, pm: *const u32, pa: *const u32, pd: *const u32, po: *const u32 }
type F = fn(usize, usize, usize, usize, u32, u32, u32, u32, u32, Option<u32>, &[u32], &u32, &Cell<u32>, *const u32, *mut u32, &P) -> u32;
fn run(f: F, k: i32) {
    let g = [11u32, 22, 33, 44, 55, 66]; let mut x = [7u32, 8, 9]; let w = &raw mut x as *mut u32; let cell = Cell::new(5);
    let z = |b: bool, at: usize| if b { &g[at] as *const u32 } else { (usize::MAX - 255 & !3) as *const u32 };
    // What fails: nothing in 0 and 1, then one or two things each.
    let (n, m) = [(3, 2), (0, 1), (2, 0), (4, 3), (1, 1), (0, 4), (2, 2), (5, 0)][k as usize];
    let len = [5, 4, 2, 0, 5, 1, 5, 3][k as usize]; let (i, j) = [(1, 4), (0, 3), (2, 1), (0, 0), (4, 5), (1, 0), (4, 1), (2, 3)][k as usize];
    let (a, b) = [(9u32, 4u32), (5, 5), (8, 1), (7, 2), (3, 1), (1, 2), (0, 1), (9, 9)][k as usize]; let c = if k == 4 { 1u32 << 31 } else { 3 }; let d = if k == 7 { u32::MAX } else { 6 }; let e = if k == 3 || k == 5 { 0 } else { 2 };
    let o = if k == 6 || k == 2 { None } else { Some(17) };
    let p = P { pn: z(n > 0, 0), pi: z(i < len, 1), pj: z(j < len, 2), ps: z(a >= b, 3), pm: z(a.checked_mul(c).is_some(), 4), pa: z(b.checked_add(d).is_some(), 5), pd: z(e != 0, 0), po: z(o.is_some(), 1) };
    let r = f(n, m, i, j, a, b, c, d, e, o, &g[..len], &g[5], &cell, w, w, &p); put(r); put(r / 676); put(unsafe { *w }); put(cell.get());
}
'''
PLAIN = []
# `-O` alone has no checks, and then rustc must not have them either.
def plain(f): return ['-C', 'overflow-checks=off', '-C', 'debug-assertions=off'] if '-O' in f.split() and not re.search(r'(debug-assertions|overflow-checks)=(on|yes|y)', f) else []
# Without checks for overflow nothing keeps the program from reading what is there only if nothing overflows: then it is always there.
OVER = ('z(a >= b, 3)', 'z(a.checked_mul(c).is_some(), 4)', 'z(b.checked_add(d).is_some(), 5)')
assert all(PRE.count(x) == 1 for x in OVER)
def pre(): r = PRE; return [r := r.replace(x, f'z(true, {x[-2]})') for x in OVER][-1] if PLAIN else r
def text(seeds): return pre() + ''.join(f'mod p{k} {{ use super::*;\npub {Gen(x).text().replace("#[inline(never)] ", "", 1)}}}\n' for k, x in enumerate(seeds)) + \
    'fn main() { let (k, i) = unsafe { (getchar() - 65, getchar() - 48) }; let l: [F; %d] = [%s]; run(l[k as usize], i); }\n' % (len(seeds), ', '.join(f'p{k}::f' for k in range(len(seeds))))
def go(cmd, inp):
    try: p = subprocess.run(['bash', '-c', 'ulimit -t 5; exec "$@"', 'sh', *cmd], input=inp, capture_output=True, timeout=60)
    except subprocess.TimeoutExpired: return 'timeout'
    end = 'ok' if p.returncode == 0 else 'fault' if p.returncode in (-11, -10, 138, 139) or b'out of bounds memory' in p.stderr else 'timeout' if p.returncode in (-9, -24, 137, 152) else 'panic'
    return p.stdout.decode('latin1') + ' ' + end
def one(first):
    seeds = list(range(first, min(first + PER, a.s + a.n))); d = tempfile.mkdtemp(prefix='lf'); f = f'{d}/x.rs'; open(f, 'w').write(text(seeds)); bad = []
    try:
        for m, o in (('debug', PLAIN), ('release', ['-O', *(PLAIN or ['-C', 'overflow-checks=on'])])):
            p = subprocess.run(['rustc', '--edition', '2021', *o, f, '-o', f'{d}/{m}'], capture_output=True, text=True)
            if p.returncode: return [f'{first}: rustc: ' + p.stderr[:600]], 0, 0
        ours = []
        for t in a.t.split(','):
            p = subprocess.run([a.cc, *a.flags.split(), *(['--target', t] if t else []), f, '-o', f'{d}/o{len(ours)}'], capture_output=True, text=True)
            if p.returncode: bad.append(f'{first} {t}: does not compile: {p.stderr[:300]}'); continue
            ours.append((t, (['wasmtime'] if 'wasm' in t else []) + [f'{d}/o{len(ours)}']))
        n = failed = 0
        for k, x in enumerate(seeds):
            for i in range(SETS):
                inp = f'{chr(65 + k)}{i}'.encode(); want = go([f'{d}/debug'], inp)
                if want != go([f'{d}/release'], inp) or want.endswith(('fault', 'timeout')): bad.append(f'note: rustc about {x}:{i}: {want[:60]}'); continue
                n += 1; failed += want.endswith('panic')
                for t, c in ours:
                    got = go(c, inp)
                    if got != want: bad.append(f'DIFF {x}:{i} {t}: {got[-60:]!r}, rustc: {want[-60:]!r}')
        return bad, n, failed
    finally: shutil.rmtree(d, ignore_errors=True)
if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--cc'); p.add_argument('--flags', default=''); p.add_argument('-n', type=int, default=200); p.add_argument('-s', type=int, default=0); p.add_argument('-j', type=int, default=4); p.add_argument('-t', default=''); p.add_argument('--show', type=int)
    a = p.parse_args(); PLAIN = plain(a.flags)
    if a.show is not None: print(text([a.show])); sys.exit()
    with ThreadPoolExecutor(a.j) as ex: L = list(ex.map(one, range(a.s, a.s + a.n, PER)))
    bad = [x for l in L for x in l[0]]
    for x in bad[:40]: print(x)
    n = sum(not x.startswith('note') for x in bad)
    print(f'{sum(l[1] for l in L)} runs of {a.n} programs compared, {sum(l[2] for l in L)} of them panic, {n} differences'); sys.exit(n > 0 or not sum(l[1] for l in L))
