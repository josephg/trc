#!/usr/bin/env python3
"""Does the time for a program grow about as its size does? Programs of one kind each, at two sizes.

    tools/growth.py DERUST [KIND..] [-- OPTIONS OF DERUST..]
    tools/growth.py DERUST -v          every kind with its numbers

What takes n times n steps is not seen in tests, which are small, and then a table or generated code of a user takes seconds.
Counted are the instructions of the compiler, less those of an empty program: they do not depend on what else the machine does, as even
the time of the processor does. Where there is no `perf` it is that time, the best of some runs. For a program FACTOR times as large
it may be LIMIT times as much (SQUARE_LIMIT where n times n is known); a kind that is fast enough at the larger size (QUICK) passes whatever it does.
"""
import resource
import shutil
import subprocess
import sys
import tempfile
import os
import platform

FACTOR = 4
LIMIT = 8.0
# For those of SQUARE: about n times n is known, n times n times n is not.
SQUARE_LIMIT = 28.0
QUICK = 0.060
RUNS = 3
# Instructions are shown as the time that they take at this rate, that of tight loops: those are what grows.
PER_SECOND = 8e9


def lines(n, f):
    """`f(i)` for each i below n."""
    return "\n".join(f(i) for i in range(n))


def commas(n, f):
    return ", ".join(f(i) for i in range(n))


def main_of(body, before=""):
    return f"#![allow(warnings)]\n{before}\nfn main() {{\n{body}\n}}\n"


def rest_pattern(n):
    return main_of("big(&[0; %d]);" % n, "fn big(x: &[u8; %d]) -> i32 { match x { [1, ..] => 1, [.., 2] => 2, [r @ ..] => r.len() as i32 } }" % n)


def rest_moved(n):
    return main_of("let l: [String; %d] = [const { String::new() }; %d]; let [a, r @ .., b] = l; drop(r); drop(a); drop(b);" % (n, n))


def long_pattern(n):
    return main_of(f"f([1; {n}]);", f"fn f(l: [u32; {n}]) -> u32 {{ let [{commas(n, lambda i: f'a{i}')}] = l; a0 + a{n - 1} }}")


def long_pattern_moved(n):
    values = commas(n, lambda i: "String::new()")
    return main_of(f"let l = [{values}]; let [{commas(n, lambda i: f'a{i}')}] = l; drop(a0);")


def literals_in_pattern(n):
    return main_of(f"f(&[1; {n}]);", f"fn f(l: &[u32; {n}]) -> bool {{ matches!(l, [{commas(n, lambda i: str(i))}]) }}")


def fields(n):
    names = commas(n, lambda i: f"f{i}: String")
    made = commas(n, lambda i: f"f{i}: String::new()")
    body = f"let s = S {{ {made} }};\n" + lines(n, lambda i: f"drop(s.f{i});")
    return main_of(body, f"struct S {{ {names} }}")


def fields_from_base(n):
    names = commas(n, lambda i: f"f{i}: u32")
    return main_of("let a = S::default(); let b = S { f0: 1, ..a }; let c = S { f1: b.f0, ..b };", f"#[derive(Default)] struct S {{ {names} }}")


def fields_borrowed(n):
    names = commas(n, lambda i: f"f{i}: u32")
    return main_of("f(&mut S::default());", f"#[derive(Default)] struct S {{ {names} }}\nfn f(s: &mut S) {{ {lines(n, lambda i: f's.f{i} += 1;')} }}")


def variables(n):
    return main_of(lines(n, lambda i: f"let v{i} = String::new();") + "\n" + lines(n, lambda i: f"drop(v{i});"))


def set_later(n):
    return main_of("let b = std::env::args().count() > 1;\n" + lines(n, lambda i: f"let v{i}; if b {{ v{i} = 1u32; }} else {{ v{i} = 2; }}"))


def changed(n):
    return main_of("let mut s = 0u32;\n" + lines(n, lambda i: f"let mut v{i} = s; v{i} += {i}; s ^= v{i};"))


def arms(n):
    return main_of("f(3);", f"fn f(x: u32) -> u32 {{ match x {{ {lines(n, lambda i: f'{i} => {i * 7 % 1000},')} _ => 0 }} }}")


def arms_with_guards(n):
    return main_of("f(3, 4);", f"fn f(x: u32, y: u32) -> u32 {{ match x {{ {lines(n, lambda i: f'a if a + y == {i} => a,')} _ => 0 }} }}")


def arms_that_move(n):
    variants = commas(n, lambda i: f"V{i}(String)")
    return main_of("f(E::V0(String::new()));", f"enum E {{ {variants} }}\nfn f(e: E) -> String {{ match e {{ {lines(n, lambda i: f'E::V{i}(s) => s,')} }} }}")


def alternatives(n):
    return main_of("f(Some(3));", f"fn f(x: Option<u32>) -> bool {{ match x {{ {' | '.join(f'Some({i})' for i in range(0, 2 * n, 2))} => true, _ => false }} }}")


def conditions(n):
    return main_of("f(3);", f"fn f(x: u32) -> bool {{ {' || '.join(f'x == {i}' for i in range(n))} }}\nfn g(x: u32) -> u32 {{ if {' && '.join(f'x != {i}' for i in range(n))} {{ 1 }} else {{ 2 }} }}")


def captures(n):
    body = lines(n, lambda i: f"let v{i} = String::new();") + "\nlet f = move || { let mut n = 0;\n" + lines(n, lambda i: f"n += v{i}.len();") + "\nn }; f();"
    return main_of(body)


def closures(n):
    return main_of("let a = String::new();\n" + lines(n, lambda i: f"let f{i} = |x: usize| x + a.len() + {i}; f{i}(1);"))


def blocks_in_blocks(n):
    n //= 8
    return main_of("let mut s = String::new();\n" + "if s.len() < 9 { s.push('a');\n" * n + "}" * n)


def loops(n):
    return main_of("let l = vec![String::new()];\n" + lines(n, lambda i: f"for x in &l {{ let y = x.clone(); if y.len() == {i} {{ break; }} drop(y); }}"))


def calls(n):
    return main_of("let mut v: Vec<usize> = Vec::new();\n" + lines(n, lambda i: f"v.push({i}); let n = v.len(); v.insert(n, {i});"))


def static_table(n):
    return main_of("T.len();", f"static A: u32 = 1; static T: [(&str, &u32, Option<&'static [u8]>); {n}] = [{commas(n, lambda i: f'({chr(34)}a{i}{chr(34)}, &A, Some(&[{i % 256}]))')}];")


def tuple_pattern(n):
    half = n // 40
    row = "(" + commas(40, lambda i: "String::new()") + ")"
    names = commas(half, lambda j: "(" + commas(40, lambda i: f"a{j}_{i}") + ")")
    return main_of(f"let [{names}] = [{commas(half, lambda j: row)}]; drop(a0_0);")


def questions(n):
    body = lines(n, lambda i: f"let v{i} = g({i})?;")
    return main_of("f();", f"fn g(x: u32) -> Option<String> {{ None }}\nfn f() -> Option<u32> {{ {body} None }}")


def moves_in_ways(n):
    return main_of("let c = std::env::args().count();\nlet mut s = String::new();\n" + lines(n, lambda i: f"if c == {i} {{ drop(s); s = String::new(); }}"))


def refs_in_struct(n):
    return main_of("let mut v = (0u32, 0u32);\n" + lines(n, lambda i: f"{{ let r = &mut v.0; *r += 1; let q = &v.1; v.0 += *q; }}"))


def macro_made(n):
    return main_of("m!(" + " ".join(f"x{i}" for i in range(n)) + ");", "macro_rules! m { ($($x:ident)*) => { $(let mut $x = String::new(); $x.push('a'); let $x = $x;)* } }")


def items_cut_out(n):
    """The lints step over these; see LINTED."""
    return lines(n, lambda i: f'#[cfg(feature = "no{i % 7}")]\npub fn f{i}(a: u32, b: &str) -> u32 {{ a }}') + "\nfn main() {}\n"


def shared_imports(n):
    """Imports with `pub(crate)`: each may be used by a path or a `*` anywhere in the crate."""
    named = "\n".join(f"pub fn f{i}() {{}}" for i in range(n))
    shared = "\n".join(f"pub(crate) use crate::a::f{i};" for i in range(n))
    calls = "\n".join(f"crate::b::f{i}();" for i in range(0, n, 2))
    return f"mod a {{ {named} }}\nmod b {{ {shared} }}\nmod c {{ use crate::b::*; }}\nfn main() {{ {calls} }}\n"


def parts_cut_out(n):
    """Fields, arms, statements and items of a body."""
    cut = lambda text: lines(n, lambda i: f'#[cfg(feature = "no{i % 7}")] ' + text.replace("#", str(i)))
    return (f"pub struct S {{ {cut('pub f#: u32,')} pub last: u32 }}\npub fn arms(x: u32) -> u32 {{ match x {{ {cut('# => 1,')} _ => 0 }} }}\n"
            f"pub fn body() {{ {cut('let x = #;')} {cut('fn f#() {}')} {cut('arms(#);')} }}\nfn main() {{ body(); arms(S {{ {cut('f#: 1,')} last: 1 }}.last); }}\n")


# Each with its smaller size: at FACTOR times that it takes some tens of milliseconds.
def bounds_that_follow(n):
    """Each fn has a bound from which about n others follow, as all of faer's have."""
    traits = lines(n, lambda i: f"trait T{i + 1}: T{i} {{ type A{i + 1}: T0; }}")
    fns = lines(n, lambda i: f"fn f{i}<T: T{n}>(x: T, y: &T::A{i + 1}) {{ let z = x; }}")
    return main_of("", f"trait T0 {{}}\n{traits}\n{fns}")


def bounds_that_wait(n):
    """Which numbers these are is not known before the end of the fn, and each call asks whether that may be told now.

    Still squared, as each call goes through the list of all that wait, but 20 ms for a thousand; 100 when each was tried again."""
    impls = lines(3, lambda i: "impl Num for %s { fn get(self) -> u64 { self as u64 } }" % ("u8", "i32", "u64")[i])
    of = "trait Of<T> { fn of(t: T) -> Self; } impl<T: Num> Of<T> for u64 { fn of(t: T) -> u64 { t.get() } } impl<T: Num> Of<T> for String { fn of(t: T) -> String { t.get().to_string() } }"
    return main_of("let mut s = 0;" + lines(n, lambda i: "let y = made(1); let z: u64 = y; s += z;"),
                   f"trait Num {{ fn get(self) -> u64; }}\n{impls}\n{of}\nfn made<R: Of<T>, T>(t: T) -> R {{ R::of(t) }}")


def strings_as_arms(n):
    """Each arm is a number whose type is only known behind the `match`: a variable for each."""
    arms = lines(n, lambda i: f'"key{i}" => {i},')
    return main_of("let x = std::env::args().next().unwrap(); let y = match &x[..] { %s _ => 0 }; println!(\"{y}\");" % arms)


def else_ifs(n):
    chain = " else ".join(f"if x == {i} {{ {i} }}" for i in range(n))
    return main_of("let x = std::env::args().count(); let y = %s else { 0 }; println!(\"{y}\");" % chain)


def structs_in_vec(n):
    made = commas(n, lambda i: f'S {{ a: {i}, b: "x{i}", c: Some({i}) }}')
    return main_of(f"let v = vec![{made}]; v.len();", "struct S { a: u32, b: &'static str, c: Option<u32> }")


def adapters(n):
    """Each `.map(..)` asks whether all that is before it is an iterator."""
    return main_of("let x: Vec<i32> = (0..9)" + "".join(f".map(|x| x + {i})" for i in range(n)) + ".collect();")


def unmet_bound(n):
    """The error names those types of a library that have the trait, and only what can be named: each is looked for."""
    module = lambda i: f"pub mod m{i} {{ pub struct S{i}; impl crate::Rare for S{i} {{}} }}"
    return "pub trait Rare {}\n" + lines(n, module), main_of("need::<Mine>();", "struct Mine; fn need<T: library::Rare>() {}")


def addresses_that_wait(n):
    """An address in what a variable points to waits until it is needed, and the variable changes after each."""
    return main_of("f(&(1, 2), &(3, 4));", "#[inline(never)] fn g(x: &u32) -> u32 { *x }\n"
                   f"fn f<'a>(mut r: &'a (u32, u32), q: &'a (u32, u32)) -> u32 {{ let mut s = 0u32; {lines(n, lambda i: 's = s.wrapping_add(g(&r.1)); r = q;')} s }}")


def values_in_far_locals(n):
    """Each value that waits for a call has a local, whose number is too large for the instruction after some thousands."""
    return main_of("f(1);", "#[inline(never)] fn g(x: u32) -> u32 { x }\n"
                   f"fn f(x: u32) -> u32 {{ let mut s = 0u32; {lines(n, lambda i: 's ^= (g(x) ^ 1) & (g(s) ^ 2);')} s }}")


def calls_beside_vectors(n):
    """One vector operation, and many ordinary calls."""
    if platform.machine() == "x86_64":
        of, ty, add, made, first = "x86_64", "__m128i", "_mm_add_epi32", "_mm_set1_epi32(x as i32)", "_mm_cvtsi128_si32(v) as u32"
    else:
        of, ty, add, made, first = "aarch64", "uint32x4_t", "vaddq_u32", "vdupq_n_u32(x)", "vgetq_lane_u32::<0>(v)"
    return main_of("f(1);", f"use std::arch::{of}::*; #[inline(never)] fn g(x: u32, y: u32) -> u32 {{ x ^ y }}\n"
                   f"fn f(x: u32) -> u32 {{ unsafe {{ let v: {ty} = {made}; let v = {add}(v, v); let mut s: u32 = {first}; {lines(n, lambda i: 's = g(s, x);')} s }} }}")


KINDS = {addresses_that_wait: 3000, values_in_far_locals: 9000, calls_beside_vectors: 12000, rest_pattern: 10000, rest_moved: 5000, long_pattern: 1000, long_pattern_moved: 500, literals_in_pattern: 1000, fields: 500, fields_from_base: 1000, fields_borrowed: 1000, variables: 750,
         set_later: 600, changed: 2000, arms: 2000, arms_with_guards: 1000, arms_that_move: 500, alternatives: 1000, conditions: 1000, captures: 750, closures: 500, blocks_in_blocks: 800,
         loops: 500, calls: 1500, static_table: 2000, tuple_pattern: 400, questions: 500, moves_in_ways: 1000, refs_in_struct: 1500, macro_made: 750, items_cut_out: 2000, parts_cut_out: 1000, shared_imports: 1000, bounds_that_follow: 200, bounds_that_wait: 250, strings_as_arms: 800, else_ifs: 800, structs_in_vec: 3000, unmet_bound: 1500}
# `adapters` comes back with what makes it fast: 48 maps in a row take a second.
# After each arm other values are left to be dropped; at each `?` a temporary is due below the variables, and their list is gone through again.
# The next three go through a set of all variables for each block or capture: ten to twenty milliseconds of time for thousands in one fn.
# For each closure the borrow checker goes through all that the fn knows of the others: to be mended with loans-fast.
SQUARE = {arms_that_move, questions, captures, set_later, bounds_that_follow}
# In the last one the lists of bounds have to be copied for each fn.
# With `-O`, and by time: what copies much memory takes few instructions.
TIMED = {calls_beside_vectors}
# With the warnings that rustc gives without being asked.
LINTED = {items_cut_out, parts_cut_out, shared_imports}
# A kind that gives two texts, a library and a program, is one with an error: what is said of it takes the time.


def has_perf():
    if not shutil.which("perf"):
        return False
    return subprocess.run(["perf", "stat", "-e", "instructions:u", "true"], capture_output=True).returncode == 0


class Unexpected(Exception):
    """A right program is refused, a wrong one is not, or the compiler crashed."""


def check(r, command, refused):
    if (r.returncode != 0) != refused or r.returncode not in (0, 1):
        raise Unexpected(f"{os.path.basename(command[1])} {'compiles' if refused else 'does not compile'}: {r.stderr[:400]}")


def instructions(command, folder, refused):
    """What it takes, in seconds at PER_SECOND."""
    counted = os.path.join(folder, "counted")
    r = subprocess.run(["perf", "stat", "-x", ",", "-o", counted, "-e", "instructions:u", *command], capture_output=True, text=True, timeout=120)
    check(r, command, refused)
    with open(counted) as f:
        return next(int(line.split(",")[0]) for line in f if "instructions" in line) / PER_SECOND


def seconds(command, refused):
    """The time that the processor needs for it: the best of some runs."""
    best = None
    for _ in range(RUNS):
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        r = subprocess.run(command, capture_output=True, text=True, timeout=120)
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        check(r, command, refused)
        used = after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime
        best = used if best is None else min(best, used)
    return best


class Meter:
    def __init__(self, compiler, options, folder):
        self.compiler, self.options, self.folder = compiler, options, folder
        self.counts = has_perf()
        # The first run of a compiler may make the library, which would hide what all others take.
        self.time("empty", "fn main() {}")
        self.empty = self.time("empty", "fn main() {}")

    def time(self, name, text, options=(), timed=False):
        refused = isinstance(text, tuple)
        if refused:
            library, text = text
            options = [*options, "--extern", "library=" + self.library(library)]
        path = os.path.join(self.folder, name + ".rs")
        with open(path, "w") as f:
            f.write(text)
        command = [self.compiler, path, "-o", os.path.join(self.folder, "out"), "-j", "1", *self.options, *options]
        return instructions(command, self.folder, refused) if self.counts and not timed else seconds(command, refused)

    def library(self, text):
        path, out = os.path.join(self.folder, "library.rs"), os.path.join(self.folder, "liblibrary.rlib")
        with open(path, "w") as f:
            f.write(text)
        subprocess.run([self.compiler, path, "--crate-type", "lib", "-o", out], check=True)
        return out

    def grows(self, kind, small):
        """The time at both sizes."""
        options = ["--warnings"] if kind in LINTED else ["-O"] if kind in TIMED else []
        a, b = (max(0.0005, self.time(kind.__name__, kind(n), options, kind in TIMED) - self.empty) for n in (small, small * FACTOR))
        return a, b


def main():
    # The strict compiler does again what it may leave out, to compare.
    os.environ.pop("DERUST_STRICT", None)
    words, options = sys.argv[1:], []
    if "--" in words:
        words, options = words[:words.index("--")], words[words.index("--") + 1:]
    shows = "-v" in words
    compiler, *names = [w for w in words if w != "-v"]
    bad = failed = 0
    with tempfile.TemporaryDirectory(prefix="growth") as folder:
        meter = Meter(compiler, options, folder)
        for kind, small in KINDS.items():
            if names and kind.__name__ not in names:
                continue
            try:
                a, b = meter.grows(kind, small)
            except Unexpected as error:
                failed += 1
                print(f"FAILED {kind.__name__}: {error}", flush=True)
                continue
            wrong = b > QUICK and b > (SQUARE_LIMIT if kind in SQUARE else LIMIT) * a
            bad += wrong
            if wrong or shows:
                print(f"{'GROWS' if wrong else 'ok':6}{kind.__name__:20} {small:6}: {a * 1000:7.1f} ms   {small * FACTOR:6}: {b * 1000:7.1f} ms   {b / a:5.1f} times", flush=True)
    count = len(names) or len(KINDS)
    if failed:
        print(f"growth: {failed} of {count} kinds of programs were not measured")
    if bad:
        print(f"growth: {bad} of {count} kinds of programs take much longer than their size says")
    if not bad and not failed:
        print("growth: ok")
    return 1 if bad or failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
