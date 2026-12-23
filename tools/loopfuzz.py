#!/usr/bin/env python3
"""loopfuzz.py --cc COMPILER [--flags=OPTIONS_FOR_IT] [-n PROGRAMS] [-s SEED] [-j JOBS] [-t TARGET,..] [--show SEED]
Random loops in which checks fail: what an optimiser moves out of a loop, or past a check, must not be seen. There are raw pointers that are only valid if a certain check before them did not fail
(else they point nowhere), checked arithmetic and bounds checks on values that are the same in each round, loops of no rounds, `continue` and `break`, writes through other pointers to what is read, and
output between, so that the order counts. What is expected is what rustc's program prints, with and without optimisations, and if it panics.
20 programs go into one file, with 8 sets of arguments each; which one is run comes through stdin, as a panic ends the process. (`regfuzz.py` has all in one process, so nothing panics there.)"""
import argparse, os, random, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
PER = 20; SETS = 8
class Gen:
    """`ok`: checks that did not fail if we get here."""
    def __init__(s, seed): s.r = random.Random(seed); s.n = 0; s.calm = s.r.random() < .5 # calm: no writes, calls and jumps
    def id(s, p): s.n += 1; return f'{p}{s.n}'
    # Each guard: its value, and the pointer that is valid behind it.
    G = {'i': ('v[i]', 'pi'), 'j': ('v[j]', 'pj'), 'sub': ('(a - b)', 'ps'), 'mul': ('(a * c)', 'pm'), 'add': ('(b + d)', 'pa'), 'div': ('(a / e)', 'pd'), 'opt': ('o.unwrap()', 'po')}
    def val(s, ok, ix):
        r = s.r; k = r.random()
        if s.calm and k > .5: k = r.random() * .5 if r.random() < .6 else k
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
        return ('#[inline(never)] fn f(n: usize, m: usize, i: usize, j: usize, a: u32, b: u32, c: u32, d: u32, e: u32, o: Option<u32>, v: &[u32], y: &u32, cell: &Cell<u32>, q: *const u32, w: *mut u32, p: &P) -> u32 { '
            'let P { pn, pi, pj, ps, pm, pa, pd, po } = *p; let mut s = 1u32; ' + b + 's }\n')
def r_op(r): return r.choice(['<', '==', '>', '!='])
PRE = '''#![allow(warnings)]
use std::cell::Cell;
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
def text(seeds): return PRE + ''.join(f'mod p{k} {{ use super::*;\npub {Gen(x).text().replace("#[inline(never)] ", "", 1)}}}\n' for k, x in enumerate(seeds)) + \
    'fn main() { let (k, i) = unsafe { (getchar() - 65, getchar() - 48) }; let l: [F; %d] = [%s]; run(l[k as usize], i); }\n' % (len(seeds), ', '.join(f'p{k}::f' for k in range(len(seeds))))
def go(cmd, inp):
    try: p = subprocess.run(['bash', '-c', 'ulimit -t 5 -c 0; exec "$@"', 'sh', *cmd], input=inp, capture_output=True, timeout=60)
    except subprocess.TimeoutExpired: return 'timeout'
    end = 'ok' if p.returncode == 0 else 'fault' if p.returncode in (-11, -10, 138, 139) or b'out of bounds memory' in p.stderr else 'timeout' if p.returncode in (-9, -24, 137, 152) else 'panic'
    return p.stdout.decode('latin1') + ' ' + end
def one(first):
    seeds = list(range(first, min(first + PER, a.s + a.n))); d = tempfile.mkdtemp(prefix='lf'); f = f'{d}/x.rs'; open(f, 'w').write(text(seeds)); bad = []
    try:
        for m, o in (('debug', []), ('release', ['-O', '-C', 'overflow-checks=on'])):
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
    a = p.parse_args()
    if a.show is not None: print(text([a.show])); sys.exit()
    with ThreadPoolExecutor(a.j) as ex: L = list(ex.map(one, range(a.s, a.s + a.n, PER)))
    bad = [x for l in L for x in l[0]]
    for x in bad[:40]: print(x)
    n = sum(not x.startswith('note') for x in bad)
    print(f'{sum(l[1] for l in L)} runs of {a.n} programs compared, {sum(l[2] for l in L)} of them panic, {n} differences'); sys.exit(n > 0)
