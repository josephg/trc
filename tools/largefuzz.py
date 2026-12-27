#!/usr/bin/env python3
"""largefuzz.py --cc COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [-t TARGET] [--show SEED]
Random programs that pass arrays of a few hundred bytes around: filled with one value, copied, changed after or before, from a constant, in structs, unions and boxes,
through fns by value that change what they get, in loops and branches. An optimiser that saves copies must not be seen. What is expected is what rustc's program prints."""
import argparse, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow

HEAD = '''#![allow(warnings)]
use std::{mem::{self, MaybeUninit, ManuallyDrop}, rc::Rc};
type A = [u8; 400]; type B = [u32; 100];
#[derive(Clone, Copy)] struct W { n: u32, a: A, m: u32 }
#[derive(Clone, Copy)] struct O { a: A }
union U { a: A, b: B }
const C: A = { let mut a = [7; 400]; a[3] = 1; a[399] = 9; a }; static S: A = [5; 400]; const D: B = [0x01020304; 100];
fn h(a: &A) -> u64 { let mut x = 7u64; for b in a { x = x.wrapping_mul(1099511628211) ^ *b as u64; } x }
fn hb(b: &B) -> u64 { h(unsafe { &*(b as *const B as *const A) }) }
#[inline] fn inc(mut a: A, i: usize) -> A { a[i % 400] = a[i % 400].wrapping_add(1); a }
#[inline(never)] fn far(mut a: A, i: usize) -> A { a[i % 400] ^= 3; a }
#[inline] fn both(mut a: A, b: A, i: usize) -> A { a[i % 400] = b[0].wrapping_add(1); a }
#[inline] fn wrap(a: A, n: u32) -> W { W { n, a, m: n + 1 } }
#[inline] fn put(p: &mut A, a: A) { *p = a; }
#[inline(never)] fn puts(p: &mut A, a: A) { unsafe { (p as *mut A).write(a) } }
#[inline] fn one(a: A) -> O { let o = O { a }; let q = o; q }
#[inline] fn seen(a: A, l: &mut Vec<u64>) -> A { let b = a; l.push(h(&b)); let mut c = b; c[1] = 2; l.push(h(&c)); b }
#[inline] fn maybe(a: A, k: usize) -> Option<A> { if k % 3 == 0 { None } else { let b = a; Some(b) } }
#[inline] fn upto(a: A, k: usize) -> A { let mut t = a; let mut i = 0; loop { if i >= k % 5 { return t; } t[i] = t[i].wrapping_add(4); i += 1; } }
'''


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)

    def value(self):
        """Something of type A."""
        r = self.r
        x, y, c = self.array(), self.array(), r.choice([0, 0, 1, 255, r.randint(2, 90)])
        return r.choice([
            f'[{c}; 400]', f'[{c}; 400]', x, x, x, 'C', 'S', f'inc({x}, k)', f'far({x}, k)', f'both({x}, {y}, k)', f'one({x}).a', f'wrap({x}, 3).a',
            'w.a', 'unsafe { mem::zeroed() }', 'unsafe { mem::transmute::<B, A>(b) }', 'unsafe { U { b }.a }', f'*Box::new({x})', f'Rc::new({x}).clone().as_ref().clone()',
            f'seen({x}, &mut l)', f'maybe({x}, k).unwrap_or({y})', f'upto({x}, k)', f'{{ let t = {x}; t }}', f'{{ let mut t = {x}; t[k % 9] = {c}; t }}',
            f'mem::replace(&mut {x}, [{c}; 400])', f'ManuallyDrop::into_inner(ManuallyDrop::new({x}))', f'(|| {x})()', f'(move |q: A| if k > 2 {{ q }} else {{ {x} }})({y})',
            f'{{ let mut u = MaybeUninit::<A>::uninit(); u.write({x}); unsafe {{ u.assume_init() }} }}',
            f'{{ let mut u = MaybeUninit::<A>::uninit(); unsafe {{ u.as_mut_ptr().write_bytes({c}, 1); u.assume_init() }} }}',
            f'{{ let mut v = vec![{x}]; v.push({y}); v[k % 2] }}'])

    def array(self):
        return self.r.choice(['x', 'y', 'z'])

    def stmt(self, deep):
        r = self.r
        x, c, i = self.array(), r.randint(0, 200), r.choice(['0', '399', 'k % 400', '(k * 7) % 400'])
        k = r.random()
        if k < .45:
            return f'{x} = {self.value()};'
        if k < .55:
            return f'{x}[{i}] = {c};'
        if k < .75:
            return r.choice([
                f'l.push(h(&{x}));', f'l.push({x}[{i}] as u64);', f'w = wrap({self.value()}, {c});', f'w.a = {self.value()};', 'l.push(h(&w.a) + w.n as u64 + w.m as u64);', f'b = unsafe {{ mem::transmute({x}) }};',
                f'b = [{c}; 100];', 'b = D;', f'b[k % 100] = {c};', 'l.push(hb(&b));', f'{{ let t = {self.value()}; put(&mut {x}, t); }}', f'{{ let t = {self.value()}; puts(&mut {x}, t); }}', 'let v = w; w.n += 1; l.push(h(&v.a) + v.n as u64);',
                f'let t = {x}; {x}[{i}] = {c}; l.push(h(&t));', f'let t = {self.value()}; l.push(h(&t));', f'let t = Box::new({self.value()}); l.push(h(&t));', 'mem::swap(&mut x, &mut y);', f'let p = &mut {x} as *mut A; y = z; unsafe {{ (*p)[{i}] = {c}; }}',
                f'{{ let t = {self.array()}; {x}[..200].copy_from_slice(&t[200..]); }}'])
        if deep:
            return f'l.push(h(&{x}));'
        body = ' '.join(self.stmt(deep + 1) for _ in range(r.randint(1, 4)))
        return r.choice([f'if k % {r.randint(2, 3)} == 0 {{ {body} }}', f'for i in 0..k % 4 {{ {body} {x}[i] = 1; }}', f'loop {{ {body} k += 1; if k % 3 == 0 {{ break; }} {self.stmt(deep + 1)} }}'])

    def program(self):
        out = [HEAD]
        for f in range(6):
            body = '\n    '.join(self.stmt(0) for _ in range(self.r.randint(3, 14)))
            # Nothing else is there yet.
            first = self.value()
            for name, other in [(r'\by\b', 'x'), (r'w\.a\b', 'x'), (r'\(b\)', '(D)'), (r'\{ b \}', '{ b: D }')]:
                first = re.sub(name, other, first)
            out.append(f'#[inline(never)] fn f{f}(mut k: usize, mut x: A, mut z: A) -> Vec<u64> {{\n    let mut l = vec![]; let mut y: A = {first};\n'
                       f'    let mut w = W {{ n: 1, a: x, m: 2 }}; let mut b: B = [3; 100];\n    {body}\n    l.extend([h(&x), h(&y), h(&z), h(&w.a), hb(&b)]); l\n}}')
        calls = '\n'.join(f'    for k in 0..5 {{ println!("{f} {{k}} {{:x?}}", f{f}(k, C, [k as u8; 400])); }}' for f in range(6))
        return '\n'.join(out) + f'\nfn main() {{\n{calls}\n}}\n'


def run(command, seconds=60):
    try:
        r = subprocess.run(command, capture_output=True, timeout=seconds)
        return r.returncode, r.stdout, r.stderr.decode(errors='replace')
    except subprocess.TimeoutExpired:
        return -1, b'', 'it takes too long'


def one(a, seed):
    with tempfile.TemporaryDirectory(prefix='largefuzz') as tmp:
        src = f'{tmp}/a.rs'
        with open(src, 'w') as f:
            f.write(Gen(seed).program())
        target = ['--target', a.t] if a.t else []
        start = ['wasmtime'] if 'wasm' in a.t else []
        if (r := run(['rustc', '--edition', '2021', '-O', *target, src, '-o', f'{tmp}/r'])) and r[0]:
            return 'bad', r[2][:600]
        want = run([*start, f'{tmp}/r'], 20)
        for flags in [['-O'], []]:
            if (r := run([a.cc, *flags, *target, src, '-o', f'{tmp}/o'])) and r[0]:
                return 'FAIL', f'{flags}: rejected: {r[2][:600]}'
            got = run([*start, f'{tmp}/o'], 20)
            if got[:2] != want[:2]:
                lines = [f'{x} != {y}' for x, y in zip(got[1].decode().split('\n'), want[1].decode().split('\n')) if x != y]
                return 'FAIL', f'{flags}: exit {got[0]}, not {want[0]}; {got[2][:200]} {lines[:2]}'
    return 'ok', ''


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--cc'); p.add_argument('-n', type=int, default=100); p.add_argument('-s', type=int, default=0); p.add_argument('-j', type=int, default=os.cpu_count())
    p.add_argument('-t', default=''); p.add_argument('--show', type=int)
    a = p.parse_args()
    if a.show is not None:
        return print(Gen(a.show).program())
    count = dict(ok=0, bad=0, FAIL=0)
    with ThreadPoolExecutor(a.j) as pool:
        for seed, (kind, text) in zip(range(a.s, a.s + a.n), pool.map(lambda s: one(a, s), range(a.s, a.s + a.n))):
            count[kind] += 1
            if kind != 'ok' and (kind == 'FAIL' or count['bad'] <= 2):
                print(f'{kind} {seed}: {text}', flush=True)
    print(count)
    sys.exit(count['FAIL'] != 0 or not count['ok'])


main()
