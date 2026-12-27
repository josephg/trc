#!/usr/bin/env python3
"""placefuzz.py --cc COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [-t TARGET] [--show SEED]
Random fns that hold two to four large values at once (arrays, structs, tuples, enums, some with a `Drop`) and give one of them back on several ways: from
branches and loops, while a guard still points at another, by value through fns that change what they get, and after a panic in the middle of a new value.
An optimiser that gives two values one place must be sure that they are never in use at once. What is expected is what rustc's program prints.
Each program is tried with -O and without. On wasm nothing panics, since a panic ends the program there."""
import argparse, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow

HEAD = '''#![allow(warnings)]
use std::{cell::Cell, hint::black_box as bb, mem, panic::{self, AssertUnwindSafe}};
const N: usize = @N@; const PANICS: bool = @PANICS@;
type Arr = [u64; N]; type Tup = (u64, Arr); type Opt = Option<Arr>;
#[derive(Clone, Copy)] struct Rec { a: Arr, k: u64 }
#[derive(Clone, Copy)] struct Nest { r: Rec, few: [u32; 3], t: (u8, Arr) }
#[derive(Clone, Copy)] enum Var { Full(Arr), Part(u32, [u32; 6]), Nothing }
#[derive(Clone)] struct Own { a: Arr, name: String }
thread_local!(static LOG: Cell<u64> = Cell::new(0));
fn log(x: u64) { LOG.with(|l| l.set(l.get().wrapping_mul(31).wrapping_add(x))) }
impl Drop for Own { fn drop(&mut self) { log(self.sum() ^ self.name.len() as u64); } }
/// Panics for some `k`, when only a part of the new array is written.
#[inline] fn risky(k: u64) -> usize { if k & 8 == 0 { return (60 / if PANICS && k % 7 == 3 { 0 } else { k % 4 + 1 }) as usize; } let short = [1u64; 4]; let i = if PANICS && k % 7 == 3 { 4 + (k % 3) as usize } else { (k % 4) as usize }; short[bb(i)] as usize }
trait Value: Sized + Clone {
    fn make(k: u64) -> Self; fn sum(&self) -> u64; fn arr(&mut self) -> Option<&mut Arr>;
    fn change(&mut self, k: u64) { if let Some(a) = self.arr() { a[k as usize % N] ^= k; } }
    #[inline(never)] fn touch(&mut self, k: u64) { if let Some(a) = self.arr() { for (i, x) in a.iter_mut().enumerate() { *x = x.wrapping_mul(3).wrapping_add(k.wrapping_mul(i as u64)); } } }
    #[inline] fn near(mut self, k: u64) -> Self { self.change(k); self }
    #[inline(never)] fn far(mut self, k: u64) -> Self { self.change(k); self }
    #[inline(never)] fn both(mut self, mut other: Self, k: u64) -> Self { self.change(k); other.change(k ^ 5); if k & 1 == 0 { self } else { other } }
    #[inline] fn pick(self, other: Self, k: u64) -> Self { if k & 1 == 0 { return other; } self }
}
fn sum(a: &Arr) -> u64 { a.iter().fold(7, |s, x| s.wrapping_mul(31) ^ x) }
#[inline] fn fresh(k: u64) -> Arr { let mut a = [k; N]; a[0] = k ^ 1; a[1] = risky(k) as u64; a[N - 1] = k ^ 9; a }
#[inline] fn divided(k: u64) -> Arr { let mut a = [k; N]; a[0] = 5; a[1] = 60 / if PANICS { k % 5 } else { 1 }; a }
#[inline] fn parts(k: u64, b: &Arr) -> Arr { let mut i = 0; [(); N].map(|_| { i += 1; b[(i * 3) % N].wrapping_add(risky(k.wrapping_add(i as u64)) as u64) }) }
impl Value for Arr { fn make(k: u64) -> Self { fresh(k) } fn sum(&self) -> u64 { sum(self) } fn arr(&mut self) -> Option<&mut Arr> { Some(self) } }
impl Value for Tup { fn make(k: u64) -> Self { (k, fresh(k)) } fn sum(&self) -> u64 { sum(&self.1) ^ self.0 } fn arr(&mut self) -> Option<&mut Arr> { self.0 ^= 1; Some(&mut self.1) } }
impl Value for Opt { fn make(k: u64) -> Self { if k % 5 == 0 { None } else { Some(fresh(k)) } } fn sum(&self) -> u64 { self.as_ref().map_or(3, sum) } fn arr(&mut self) -> Option<&mut Arr> { self.as_mut() } }
impl Value for Rec { fn make(k: u64) -> Self { Rec { k, a: fresh(k) } } fn sum(&self) -> u64 { sum(&self.a) ^ self.k } fn arr(&mut self) -> Option<&mut Arr> { self.k ^= 2; Some(&mut self.a) } }
impl Value for Nest { fn make(k: u64) -> Self { Nest { t: (k as u8, [k; N]), few: [k as u32; 3], r: Rec::make(k) } } fn sum(&self) -> u64 { self.r.sum() ^ sum(&self.t.1) ^ self.few[1] as u64 ^ self.t.0 as u64 } fn arr(&mut self) -> Option<&mut Arr> { self.few[1] ^= 1; if self.few[1] & 2 == 0 { Some(&mut self.t.1) } else { self.r.arr() } } }
impl Value for Var { fn make(k: u64) -> Self { match k % 4 { 0 => Var::Nothing, 1 => Var::Part(k as u32, [k as u32; 6]), _ => Var::Full(fresh(k)) } } fn sum(&self) -> u64 { match self { Var::Full(a) => sum(a), Var::Part(k, l) => l.iter().fold(*k as u64, |s, x| s * 7 + *x as u64), Var::Nothing => 5 } } fn arr(&mut self) -> Option<&mut Arr> { match self { Var::Full(a) => Some(a), Var::Part(k, l) => { *k ^= 1; l[*k as usize % 6] ^= 3; None } Var::Nothing => None } } }
impl Value for Own { fn make(k: u64) -> Self { Own { name: "x".repeat(k as usize % 5), a: fresh(k) } } fn sum(&self) -> u64 { sum(&self.a) ^ self.name.len() as u64 } fn arr(&mut self) -> Option<&mut Arr> { if self.name.len() < 9 { self.name.push('y'); } Some(&mut self.a) } }
/// Tells at its end what is there by then.
struct Tell<'a, T: Value>(&'a T); impl<T: Value> Drop for Tell<'_, T> { fn drop(&mut self) { log(self.0.sum()); } }
struct Hold<'a, T: Value>(&'a mut T); impl<T: Value> Drop for Hold<'_, T> { fn drop(&mut self) { log(self.0.sum()); self.0.change(3); } }
struct Peek<'a, T: Value + Copy>(&'a Cell<T>); impl<T: Value + Copy> Drop for Peek<'_, T> { fn drop(&mut self) { log(self.0.get().sum()); } }
fn run<T: Value>(name: &str, f: impl Fn(u64) -> T) {
    for n in 0..12 {
        LOG.set(n); let x = panic::catch_unwind(AssertUnwindSafe(|| f(bb(n)).sum()));
        println!("{name} {n} {:?} {}", x.ok(), LOG.get());
    }
}
'''
TYPES = ['Arr', 'Arr', 'Arr', 'Tup', 'Opt', 'Rec', 'Nest', 'Var', 'Own']


class Function:
    """`T`: the type of all its variables and of what it gives back."""
    def __init__(self, r, number):
        self.r, self.t = r, r.choice(TYPES)
        self.names = [f'v{i}' for i in range(r.randrange(2, 5))]
        lines = [f'let mut {v} = {self.t}::make(n.wrapping_mul({r.randrange(2, 9)}) + {i});' for i, v in enumerate(self.names)]
        lines += [self.statement(0) for _ in range(r.randrange(2, 7))]
        attribute = r.choice(['#[inline(never)] ', '#[inline] ', ''])
        body = '\n    '.join(lines + [self.value(moved=True)])
        self.text = f'{attribute}fn f{number}(mut n: u64) -> {self.t} {{\n    {body}\n}}\n'

    def copy(self, name):
        return f'{name}.clone()' if self.t == 'Own' else name

    def number(self):
        return self.r.choice(['n', str(self.r.randrange(99)), f'{self.r.choice(self.names)}.sum()'])

    def value(self, moved=False):
        """An expression of type `T`; `moved`: the variables are not used afterwards."""
        r = self.r
        a, b = r.sample(self.names, 2)
        if moved and r.random() < 0.7:
            return a
        a, b = self.copy(a), self.copy(b)
        kinds = [a, a, f'{self.t}::make({self.number()})', f'{a}.near({self.number()})', f'{a}.far({self.number()})', f'{a}.both({b}, {self.number()})', f'{a}.pick({b}, {self.number()})',
                 f'if n & {r.choice([1, 2, 4])} == 0 {{ {a} }} else {{ {b} }}', f'match n % 3 {{ 0 => {a}, 1 => {self.t}::make(n), _ => {b}.near(n) }}']
        if self.t == 'Arr':
            kinds += [f'parts({self.number()}, &{r.choice(self.names)})'] * 2
        if self.t == 'Rec':
            kinds += [f'Rec {{ k: {self.number()}, a: {r.choice(self.names)}.a }}', f'Rec {{ a: parts(n, &{r.choice(self.names)}.a), ..{r.choice(self.names)} }}']
        if self.t == 'Tup':
            kinds += [f'({self.number()}, {r.choice(self.names)}.1)']
        return r.choice(kinds)

    def block(self, depth):
        return ' '.join(self.statement(depth + 1) for _ in range(self.r.randrange(1, 4)))

    def statement(self, depth):
        r = self.r
        a, b = r.sample(self.names, 2)
        plain = [lambda: f'{a}.touch({self.number()});', lambda: f'{{ let k = {self.number()}; {a}.change(k); }}', lambda: f'{a} = {self.value()};', lambda: f'{a} = {self.value()};',
                 lambda: f'n = n.wrapping_add({a}.sum());', lambda: f'log({a}.sum());', lambda: f'mem::swap(&mut {a}, &mut {b});', lambda: f'{{ let x = {self.value()}; log(mem::replace(&mut {a}, x).sum()); }}',
                 # What is passed is what it was before the next argument changed it.
                 lambda: f'{b} = {self.copy(a)}.both({self.copy(b)}, {{ {a}.change(9); n }});',
                 lambda: f'if n & {1 << r.randrange(4)} != 0 {{ return {self.value(moved=True)}; }}', lambda: f'if n % 3 == {r.randrange(3)} {{ return {a}; }}']
        nested = [lambda: f'if n % {r.randrange(2, 5)} == 0 {{ {self.block(depth)} }} else {{ {self.block(depth)} }}',
                  lambda: f'for i in 0..{r.randrange(1, 4)} {{ n = n.wrapping_add(i); {self.block(depth)} }}',
                  # What is in the loop may set `n` back each time, so the rounds are counted.
                  lambda: f'{{ let mut rounds = 0; {a} = loop {{ {self.block(depth)} n = n.wrapping_mul(5).wrapping_add(1); rounds += 1; if n & 3 != 2 || rounds == 5 {{ break {self.value()}; }} }}; }}',
                  lambda: f'{{ let t = Tell(&{a}); if n & {r.choice([1, 2])} == 0 {{ return {self.copy(b)}; }} {b} = {self.t}::make(t.0.sum()); }}',
                  lambda: f'{{ let h = Hold(&mut {a}); *h.0 = {self.held(b)}; if n & 4 == 0 {{ return {self.copy(b)}; }} }}',
                  # The check is the same in each round, but what the first one wrote before it stays written.
                  lambda: f'{{ let list = bb([n; 4]); let k = (n % if PANICS {{ 6 }} else {{ 4 }}) as usize; let h = Hold(&mut {a}); let mut i = 0; loop {{ {r.choice(["h.0.change(i);", "*h.0 = " + self.held(b) + ";"])} n ^= {r.choice(["list[k]", "list[k..].len() as u64"])}; i += 1; if i > {r.randrange(4)} {{ break; }} }} }}',
                  lambda: f'{{ let {a} = {self.value()}; {self.fixed(a, b)} }}']
        if self.t != 'Own':
            new = 'divided(n)' if self.t == 'Arr' else f'{self.t}::make(n)'
            nested.append(lambda: f'{{ let c = Cell::new({a}); let p = Peek(&c); unsafe {{ *c.as_ptr() = {r.choice([new, new, self.value()])}; }} if n & 2 == 0 {{ return {b}; }} drop(p); {a} = c.get(); }}')
        return r.choice(plain + (nested * 2 if depth < 2 else []))()

    def held(self, other):
        """What a guard's value becomes, maybe from what it was."""
        own = 'h.0.clone()' if self.t == 'Own' else '(*h.0)'
        return self.r.choice([f'{self.t}::make(n)', f'{self.copy(other)}.near(n)', f'{own}.near(n)', f'{own}.far(n)', f'{own}.both({self.copy(other)}, n)'] + ([f'parts(n, &{other})'] * 2 if self.t == 'Arr' else []))

    def fixed(self, name, other):
        return f'let k = {name}.sum(); if k & 1 == 0 {{ return {name}; }} {other}.touch(k);'


def program(seed, panics=True):
    r = random.Random(seed)
    text = HEAD.replace('@N@', str(r.choice([2, 5, 9, 12, 40]))).replace('@PANICS@', str(panics).lower())
    text += ''.join(Function(r, i).text for i in range(25))
    return text + 'fn main() {\n    panic::set_hook(Box::new(|_| {}));\n' + ''.join(f'    run("f{i}", f{i});\n' for i in range(25)) + '}\n'


# As the exit code of a program that was stopped. Signals are -1 and below.
TOO_LONG = 1000


def run(command, seconds=60):
    try:
        r = subprocess.run(command, capture_output=True, timeout=seconds)
        return r.returncode, r.stdout.decode(errors='replace'), r.stderr.decode(errors='replace')
    except subprocess.TimeoutExpired:
        return TOO_LONG, '', 'it takes too long'


def one(a, seed):
    wasm = 'wasm' in a.t
    with tempfile.TemporaryDirectory(prefix='placefuzz') as tmp:
        src = f'{tmp}/a.rs'
        with open(src, 'w') as f:
            f.write(program(seed, not wasm))
        target, start = ['--target', a.t] if a.t else [], ['wasmtime'] if wasm else []
        # Not with -O: rustc 1.100.1 itself gets some of these wrong then (enums given back on several ways), and right with `-Z mir-opt-level=0`.
        made = run(['rustc', '--edition', '2021', '-C', 'overflow-checks=off', *target, src, '-o', f'{tmp}/r'])
        if made[0]:
            return 'bad', made[2][:600]
        want = run([*start, f'{tmp}/r'], 10)
        if want[0] == TOO_LONG:
            # Programs take milliseconds, so there is nothing to compare.
            return 'endless', ''
        for flags in (['-O'], ['-C', 'overflow-checks=off']):
            made = run([a.cc, '--edition', '2021', *flags, *target, src, '-o', f'{tmp}/o'])
            if made[0]:
                return 'FAIL', f'{flags}: rejected: {made[2][:600]}'
            got = run([*start, f'{tmp}/o'], 20)
            if got[:2] != want[:2]:
                lines = [f'{x} != {y}' for x, y in zip(got[1].split('\n'), want[1].split('\n')) if x != y]
                names = sorted({x.split()[0] for x in lines})
                return 'FAIL', f'{flags}: exit {got[0]}, not {want[0]}; {got[2][:200]} in {names}: {lines[:2]}'
    return 'ok', ''


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--cc'); p.add_argument('-n', type=int, default=100); p.add_argument('-s', type=int, default=0); p.add_argument('-j', type=int, default=os.cpu_count())
    p.add_argument('-t', default=''); p.add_argument('--show', type=int)
    a = p.parse_args()
    if a.show is not None:
        return print(program(a.show))
    count = dict(ok=0, bad=0, endless=0, FAIL=0)
    with ThreadPoolExecutor(a.j) as pool:
        for seed, (kind, text) in zip(range(a.s, a.s + a.n), pool.map(lambda s: one(a, s), range(a.s, a.s + a.n))):
            count[kind] += 1
            if kind == 'FAIL' or kind == 'bad' and count['bad'] <= 2:
                print(f'{kind} {seed}: {text}', flush=True)
    print(count)
    sys.exit(count['FAIL'] != 0 or not count['ok'])


main()
