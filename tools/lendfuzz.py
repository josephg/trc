#!/usr/bin/env python3
"""lendfuzz.py COMPILER [-n FNS] [-s SEED] [-j JOBS] [--tmp DIR] [--only KIND] : random fns for the borrow checker, of four kinds.

Pointers to the values of expressions, whose operands change while the pointer lives; the expressions are made of all operators, casts, blocks, calls
and places. And assignments to elements of a `Vec`, a slice, an array or a map, whose right side uses the same.
And closures that use a reference or a raw pointer, and outlive the variable or live while that is changed.
And borrows that leave a fn or a closure: through `?`, in an `impl Trait` or a closure given back; and those that arguments of a format string or branches hold. rustc says which fns are wrong. The right ones must compile together,
and each wrong one must be rejected by itself. Prints how many fns were what:
  valid, wrong   rustc and derust agree
  FALSE          only derust rejects it
  MISSED         only rustc rejects it
  other          rustc has an error that is not of its borrow checker
Each FALSE and MISSED is kept in DIR.
"""
import argparse
import collections
import json
import multiprocessing
import os
import random
import re
import subprocess
import tempfile

import borrowcheck
import rustversion  # rustc of the version that we follow

FNS = 40
WITHOUT_CODE = re.compile("lifetime may not live long enough|captured variable cannot escape|borrowed data escapes")
HEAD = """#![allow(warnings, arithmetic_overflow, unconditional_panic)]
use std::ops::*;
trait Pick: Sized { fn pick(&self) -> &Self { self } fn me(self) -> Self { self } }
impl<T> Pick for T {}
fn both<A, B>(a: A, b: B) -> (A, B) { (a, b) }
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct N(i32);
impl Add for N { type Output = N; fn add(self, o: N) -> N { o } }
impl<'a> Mul<&'a N> for &'a N { type Output = &'a N; fn mul(self, o: &'a N) -> &'a N { o } }
impl<'a> Sub<&'a N> for &'a N { type Output = N; fn sub(self, o: &'a N) -> N { *o } }
impl BitOr for N { type Output = N; fn bitor(self, o: N) -> N { o } }
impl Shl<i32> for N { type Output = i32; fn shl(self, o: i32) -> i32 { o } }
impl Neg for N { type Output = N; fn neg(self) -> N { self } }
impl<'a> Not for &'a N { type Output = &'a N; fn not(self) -> &'a N { self } }
impl AddAssign for N { fn add_assign(&mut self, o: N) { *self = o; } }
struct Own([usize; 4]);
impl Index<usize> for Own { type Output = usize; fn index(&self, i: usize) -> &usize { &self.0[i] } }
impl IndexMut<usize> for Own { fn index_mut(&mut self, i: usize) -> &mut usize { &mut self.0[i] } }
struct S { v: Vec<usize>, r: [usize; 4], w: Vec<Vec<usize>>, m: std::collections::HashMap<usize, usize>, o: Own, b: Box<Vec<usize>>, n: usize }
impl S {
    fn look(&self) -> usize { self.n } fn next(&mut self) -> usize { self.n += 1; self.n } fn with(&mut self, n: usize) -> usize { n }
    fn at(&mut self, i: usize) -> &mut usize { &mut self.v[i] } fn all(&mut self) -> &mut Vec<usize> { &mut self.v }
}
fn len(l: &[usize]) -> usize { l.len() }
trait Show { fn show(&self) -> usize { 1 } } impl<T: ?Sized> Show for T {}
struct Wrap<'a, T: ?Sized>(&'a T); struct Named<'a, T: ?Sized> { x: &'a T }
struct Loud(String); impl Drop for Loud { fn drop(&mut self) {} }
struct Bad<'a>(&'a str); impl<'a> From<&'a str> for Bad<'a> { fn from(s: &'a str) -> Self { Bad(s) } } struct Kept(String); impl From<&str> for Kept { fn from(s: &str) -> Self { Kept(s.into()) } }
fn check(s: &str) -> Result<usize, &str> { if s.len() == 1 { Err(s) } else { Ok(1) } } fn found(s: &str) -> Option<&str> { Some(s) } fn fails(s: &str) -> Result<&str, Kept> { Ok(s) }
fn take<T: ?Sized>(t: &T) -> usize { 1 } fn id<T>(t: T) -> T { t } fn raw<T>(t: *const T) -> usize { 1 } fn txt(t: &str) -> usize { 1 } fn list(t: &[u8]) -> usize { 1 }
"""
VARIABLES = """    let (mut i, mut j, mut w, mut f, mut b, mut c) = (1i32, 2i32, 3u128, 4.0f64, true, false);
    let (mut n, mut m, mut a, mut p) = (N(1), N(2), [1i32, 2, 3], (1i32, true));
    let (mut e, mut g, mut h) = (5i32, 6i32, 7u128); let (q, u, mut x, o) = (&raw mut e, &mut g, Box::new(8i32), &raw mut h);
"""
NAMES = {
    "i32": ["i", "j", "a[1]", "p.0", "n.0", "(*q)", "(*u)", "(*x)"],
    "u128": ["w", "(*o)"],
    "f64": ["f"],
    "bool": ["b", "c", "p.1"],
    "N": ["n", "m"],
}
LITERALS = {"i32": ["1", "7"], "u128": ["1", "9"], "f64": ["1.0", "2.5"], "bool": ["true", "false"], "N": ["N(3)"]}
ARITHMETIC = ["+", "-", "*", "/", "%"]
BITS = ["&", "|", "^"]
OPERATORS = {
    "i32": ARITHMETIC + BITS + ["<<", ">>"],
    "u128": ARITHMETIC + BITS + ["<<", ">>"],
    "f64": ARITHMETIC,
    "bool": BITS + ["&&", "||"],
    "N": ["+", "|"],
}
SIGNS = {"i32": ["-", "!"], "u128": ["!"], "f64": ["-"], "bool": ["!"], "N": ["-"]}


class Maker:
    """Writes one fn. No constant is 0 or large: rustc finds what overflows only after its borrow checker, which is where it is stopped."""

    def __init__(self, rng):
        self.rng = rng

    def leaf(self, ty):
        return self.rng.choice(NAMES[ty] * 3 + LITERALS[ty])

    def value(self, ty, deep):
        """An expression of type `ty`, in parentheses if it needs them."""
        if deep == 0 or self.rng.random() < 0.15:
            return self.leaf(ty)
        kinds = [self.operator] * 6 + [self.sign] * 2 + [self.wrapped] * 3 + [self.other_type] * 2
        return self.rng.choice(kinds)(ty, deep - 1)

    def operator(self, ty, deep):
        op = self.rng.choice(OPERATORS[ty])
        return f"({self.value(ty, deep)} {op} {self.value(ty, deep)})"

    def sign(self, ty, deep):
        return f"({self.rng.choice(SIGNS[ty])}{self.value(ty, deep)})"

    def wrapped(self, ty, deep):
        """The same value by way of a block, a pointer, a call and so on."""
        value = self.value(ty, deep)
        forms = [
            "({V})", "{ {V} }", "(*&{V})", "({V}, 1).0", "[{V}][0]", "{V}.me()", "(*{V}.pick())", "{V}.clone()", "(unsafe { {V} })",
            "(if b { {V} } else { {W} })", "(match {V} { x => x })", "(loop { break {V} })", "(|| {V})()", "Some({V}).unwrap()", "{ let x = {V}; x }",
        ]
        return self.rng.choice(forms).replace("{V}", value).replace("{W}", self.value(ty, deep))

    def other_type(self, ty, deep):
        """A value made of ones of another type."""
        if ty == "bool":
            of = self.rng.choice(["i32", "u128", "f64", "N"])
            return f"({self.value(of, deep)} {self.rng.choice(['==', '!=', '<', '>='])} {self.value(of, deep)})"
        if ty == "N":
            left, right = self.value("N", deep), self.value("N", deep)
            return self.rng.choice([f"N({self.value('i32', deep)})", f"(&{left} - &{right})", f"(*(&{left} * &{right}))", f"(*!&{left})"])
        if ty == "i32" and self.rng.random() < 0.3:
            return f"({self.value('N', deep)} << {self.value('i32', deep)})"
        of = self.rng.choice(["i32", "u128", "bool"] if ty != "f64" else ["i32", "u128"])
        return f"({self.value(of, deep)} as {ty})"

    def pointer(self):
        """A pointer to a value."""
        ty = self.rng.choice(list(NAMES))
        value = self.value(ty, self.rng.randint(1, 3))
        forms = ["&{V}"] * 4 + ["{V}.pick()"] * 2 + ["&&{V}", "&mut {V}", "Some(&{V})", "(&{V}, 1)", "{ &{V} }"]
        if ty == "N":
            forms += ["(&{V} * &n)", "(!&{V})", "&(&{V} - &m)"]
        return self.rng.choice(forms).replace("{V}", value)

    def change(self):
        """A statement that changes a variable."""
        ty = self.rng.choice(list(NAMES))
        name = self.rng.choice(NAMES[ty])
        ops = {"bool": ["=", "|=", "^=", "&="], "N": ["=", "+="], "f64": ["=", "+=", "*="]}.get(ty, ["=", "+=", "<<=", "|=", "%="])
        return f"{name} {self.rng.choice(ops)} {self.leaf(ty)};"

    def fn(self):
        """A whole fn on one line; `@` is its number."""
        if self.rng.random() < 0.5:
            return f"unsafe fn f@() {{ {VARIABLES.replace(chr(10), ' ')} {self.body()} }}"
        return self.rng.choice([Elements, Elements, Captured, Leaving, Leaving])(self.rng).fn()

    def body(self):
        pointer, change = self.pointer(), self.change()
        forms = [
            f"let r = {pointer}; {change} both(r, 0);",
            f"both({pointer}, {{ {change} 0 }});",
            f"both(both(1, {pointer}), {{ {change} i }});",
            f"let r; r = {pointer}; {change} both(r, 0);",
            f"for _ in 0..2 {{ both({pointer}, {{ {change} 0 }}); }}",
            f"let mut k = || {{ both({pointer}, {{ {change} 0 }}); }}; k();",
            f"match {pointer} {{ r => {{ {change} both(r, 0); }} }}",
            f"let mut k = || {{ {change} }}; both({pointer}, 0); k();",
            f"let mut k = || {{ {change} }}; let mut l = || {{ both({pointer}, 0); }}; k(); l();",
            f"let r = {pointer}; {{ macro_rules! m {{ () => {{ {change} }} }} m!(); }} both(r, 0);",
        ]
        return self.rng.choice(forms)


class Elements:
    """Writes one fn that sets elements of what it also reads."""

    LISTS = ["a", "s", "r", "l", "self.v", "self.v", "self.r", "self.w[{I}]", "self.b", "self.o.0", "o.v", "o.r", "self.all()"]

    def __init__(self, rng):
        self.rng = rng

    def index(self, deep):
        return self.rng.choice(["i", "j", "0"]) if deep == 0 or self.rng.random() < 0.7 else self.value(deep - 1)

    def list(self, deep):
        return self.rng.choice(self.LISTS).replace("{I}", self.index(deep))

    def place(self, deep):
        """What can be set."""
        if self.rng.random() < 0.7:
            return f"{self.list(deep)}[{self.index(deep)}]"
        forms = ["self.o[{I}]", "o.o[{I}]", "*self.m.get_mut(&{I}).unwrap()", "*self.m.entry({I}).or_insert({I})", "*self.at({I})", "*{L}.last_mut().unwrap()", "self.n", "o.n"]
        return self.filled(self.rng.choice(forms), deep)

    def filled(self, form, deep):
        while "{I}" in form:
            form = form.replace("{I}", self.index(deep), 1)
        return form.replace("{L}", self.list(deep))

    def value(self, deep):
        """A `usize`, which no operator overflows at compile time."""
        if deep == 0:
            return self.rng.choice(["i", "j", "1", "self.n", "a.len()", "self.v.len()", "self.look()"])
        forms = ["{L}.len()"] * 3 + ["len(&{L}[..])", "self.look()", "self.next()", "self.with({I})", "o.next()", "self.m[&{I}]", "self.m.len()", "self.w.len()"]
        forms += ["{L}.iter().filter(|x| **x != {I}).count()", "{ let t = {I}; t }", "{L}.first().copied().unwrap_or_default()", "(if {I} == 1 { {I} } else { {I} })"]
        kind = self.rng.random()
        if kind < 0.35:
            return f"({self.place(deep - 1)})"
        if kind < 0.55:
            return f"({self.value(deep - 1)} {self.rng.choice(['+', '^', '|'])} {self.value(deep - 1)})"
        return self.filled(self.rng.choice(forms), deep - 1)

    def statement(self):
        deep = self.rng.choice([0, 1, 1, 2])
        place, value = self.place(self.rng.choice([0, 0, 1])), self.value(deep)
        if self.rng.random() < 0.7:
            return f"{place} {self.rng.choice(['=', '=', '+=', '|=', '^='])} {value};"
        forms = ["{L}.swap({V}, {I});", "a.push({V});", "self.v.insert({I}, {V});", "std::mem::swap(&mut {P}, &mut {V});", "let t = &mut {P}; *t = {V};", "self.with({V});"]
        forms += ["let t = {V}; {P} = t;", "self.w[{I}] = self.w[{I}].clone();", "self.m.insert({I}, {V});", "({P}, {P}) = ({V}, {I});", "let t = &{L}; {P} = t.len();"]
        return self.filled(self.rng.choice(forms).replace("{V}", value).replace("{P}", place), 1)

    def fn(self):
        body = " ".join(self.statement() for _ in range(self.rng.randint(1, 3)))
        forms = ["{B}"] * 6 + ["for i in 0..{V} { {B} }", "while {V} == 7 { {B} }", "if let Some(i) = self.v.iter().find(|x| **x == j).copied() { {B} }"]
        forms += ["let mut k = |i: usize| { {B} }; k(1);", "match {V} { 1 => { {B} } i => {} }", "for i in self.v.clone() { if i == {V} { continue; } {B} }"]
        body = self.rng.choice(forms).replace("{V}", self.value(1)).replace("{B}", body)
        return "impl S { fn f@(&mut self, o: &mut S, a: &mut Vec<usize>, s: &mut [usize], mut r: [usize; 4], i: usize, j: usize) { let mut l = vec![i, j]; " + body + " } }"


class Captured:
    """Writes one fn with a closure that uses `x`, `y` and the raw pointer `p`."""

    ALL = ["take({X})", "id({X}).show()", "{X}.show()", "Show::show({X})", "Show::show(&{X})", "take(Wrap({X}).0)", "take(Named { x: {X} }.x)", "({ let t = {X}; take(t) })"]
    ALL += ["({ let t: &{T} = {X}; take(t) })", "take(&*{X})", "take(&{X})", "(std::ptr::eq({X}, {X}) as usize)", "take(({X}, 1).0)", "[{X}][0].show()", "take(if n == 1 { {X} } else { {X} })"]
    ALL += ["(|| take({X}))()", "Some({X}).map_or(0, |t| take(t))", "(match {X} { t => take(t) })", "({ let t; t = {X}; take(t) })", "take({ {X} })"]
    MORE = {"str": ["txt({X})", "{X}.len()"], "String": ["txt({X})", "{X}.len()", "raw({X})"], "[u8; 3]": ["list({X})", "raw({X})", "{X}.len()", "({X}[0] as usize)"], "u8": ["raw({X})", "(*{X} as usize)"], "T": []}
    POINTER = ["(unsafe { (*p).0 })", "({ let q = unsafe { &(*p).1 }; *q })", "({ let r = &p; unsafe { *p = (4, 2); } unsafe { (**r).0 } })", "({ unsafe { (*p).0 = 1; } 1 })"]
    CHANGES = ["x = y;", "y = x;", "p = &raw mut m;", "unsafe { *p = (1, 2); }", "n += 1;", "m = (3, 3);", "take(x);"]

    def __init__(self, rng):
        self.rng = rng

    def fn(self):
        ty = self.rng.choice(list(self.MORE))
        uses = [self.rng.choice(self.ALL + self.MORE[ty] * 4 + self.POINTER * (self.rng.random() < 0.3)) for _ in range(self.rng.choice([1, 1, 2]))]
        body = " + ".join(uses).replace("{X}", self.rng.choice(["x", "x", "x", "y"])).replace("{T}", ty)
        if self.rng.random() < 0.15:
            body = f"{{ {self.rng.choice(self.CHANGES)} {body} }}"
        closure = f"{self.rng.choice(['', '', '', 'move '])}|| {body}"
        change = self.rng.choice(self.CHANGES)
        forms = [f"return Box::new({closure});"] * 3 + [f"let mut c = {closure}; {change} c();"] * 4
        forms += [f"let mut c = {closure}; c(); {change}", f"let mut c = {closure}; (c(), {{ {change} 0 }}, c());", f"let mut c = {{ let x = x; {closure} }}; c();"]
        head = "mut x: &'a {T}, mut y: &'a {T}, mut m: (usize, usize), mut n: usize".replace("{T}", ty)
        return f"fn f@<'a, T: ?Sized>({head}) -> Box<dyn FnMut() -> usize + 'a> {{ let mut p = &raw mut m; {self.rng.choice(forms)} Box::new(|| 1) }}"


class Leaving:
    """Writes one fn out of which a borrow goes, of a parameter `'a`, `o` or `n`, or of the variable `v`."""

    TEXTS = ["a", "a", "&o", "o.as_str()", "&v", "v.as_str()", "v.trim()", "&a[1..]", "&a.to_string()", "found(a).unwrap()", "found(&v).unwrap()", "(if n == 1 { a } else { &v })"]
    TRIED = ["check({X})?", "check({X}).map_err(|e| e)?", "check({X}).map_err(|e| e.len()).unwrap_or(1)", "fails({X})?.len()", "{ let t = check({X}); t? }", "check({X}).or_else(|e| check(e))?"]
    ERRORS = ["&'a str", "&'a str", "&'static str", "Bad<'a>", "Bad<'static>", "Kept", "Box<dyn std::error::Error + 'a>", "Box<dyn std::error::Error>"]
    INNER = ["n + 1", "{X}.len()", "take({X})", "a.len() + n", "{ let k = n; k }", "v.len()", "o.len() + n"]
    CLOSURES = ["|| {B}", "move || {B}", "{ let n = 2; || {B} }", "{ let n = 2; move || {B} }", "{ let c = || {B}; c }", "{ let v = v.clone(); move || {B} }"]
    PARTS = ["v", "v.len()", "v.as_str()", "v.trim()", "v.pop()", "{ v.push('a'); 1 }", "{ v = String::new(); 2 }", "v.clone()", "drop(v)", "take(&v)", "a", "v.chars().next()", "&mut v", "n", "{ n += 1; n }"]
    BRANCHES = ["[&Loud(o.clone())]", "Some(&Loud(o.clone()))", "&Loud(o.clone())", "Loud(o.clone()).0.len()", "[Loud(o.clone()).0.as_str()]", "vec![{X}]", "Some({X})", "o.clone().as_str().len()"]

    def __init__(self, rng):
        self.rng = rng

    def filled(self, form):
        while "{B}" in form:
            form = form.replace("{B}", self.rng.choice(self.INNER), 1)
        while "{X}" in form:
            form = form.replace("{X}", self.rng.choice(self.TEXTS), 1)
        return form

    def tried(self):
        error = self.rng.choice(self.ERRORS)
        body = " + ".join(self.filled(self.rng.choice(self.TRIED)) for _ in range(self.rng.choice([1, 1, 2])))
        forms = ["Ok({B})"] * 3 + ["let c = |n: usize| -> Result<usize, {E}> { Ok({B}) }; c(1)", "for i in 0..n { {B}; } Ok(1)", "let r = {B}; drop(v); Ok(r)"]
        return f"Result<usize, {error}>", self.rng.choice(forms).replace("{E}", error).replace("{B}", body)

    def hidden(self):
        kind = self.rng.random()
        if kind < 0.5:
            closure = self.filled(self.rng.choice(self.CLOSURES))
            return self.rng.choice(["impl Fn() -> usize", "impl FnOnce() -> usize", "Box<dyn Fn() -> usize + 'a>"]), closure
        forms = ["a.chars().map(|c| c as usize + n)", "a.chars().map(move |c| c as usize + n)", "a.chars().filter(|c| v.contains(*c)).map(|c| 1)", "v.chars().map(|c| 1)", "o.chars().map(|c| 1)"]
        return "impl Iterator<Item = usize>", self.rng.choice(forms)

    def nested(self):
        closure = self.filled(self.rng.choice(self.CLOSURES))
        call = self.rng.choice(["c()();", "let d = c(); d();", "let (d, e) = (c(), c()); d();", "", "let d = c(); drop(v); d();"])
        body = f"let mut c = {self.rng.choice(['', 'move '])}|| {closure}; {call} 1"
        return "usize", body

    def printed(self):
        parts = [self.rng.choice(self.PARTS) for _ in range(self.rng.choice([2, 2, 3]))]
        head = self.rng.choice(["let s = format!", "println!", "assert!(n == 1, "])
        holes = " ".join(["{:?}"] * len(parts))
        text = f'"{holes}", {", ".join(parts)});'
        return "usize", f"{head}{'' if head.endswith(' ') else '('}{text} 1"

    def branches(self):
        one, two = self.filled(self.rng.choice(self.BRANCHES)), self.filled(self.rng.choice(self.BRANCHES))
        other = one if self.rng.random() < 0.8 else two
        whole = self.rng.choice(["if n == 1 { {A} } else { {B} }", "match n { 1 => { {A} } _ => { {B} } }", "match n { 1 => {A}, _ => {B} }", "{ {A} }"])
        whole = whole.replace("{A}", one).replace("{B}", other)
        return "usize", self.rng.choice(["{W};", "let t = {W};", "let t = {W}; take(&t);", "let t; t = {W};", "let _ = {W};"]).replace("{W}", whole) + " 1"

    def fn(self):
        ret, body = self.rng.choice([self.tried, self.hidden, self.nested, self.printed, self.branches])()
        asked = "+ use<'a>" if ret.startswith("impl") and self.rng.random() < 0.1 else ""
        return f"fn f@<'a>(a: &'a str, o: String, mut n: usize) -> {ret} {asked} {{ let mut v = String::from(\"ab\"); {body} }}"


KINDS = {"all": Maker, "elements": Elements, "captured": Captured, "leaving": Leaving}


def program(bodies):
    """A program with one line for each fn, and the line of the first."""
    lines = [body.replace("@", str(k)) for k, body in enumerate(bodies)]
    return HEAD + "\n".join(lines) + "\nfn main() {}\n", HEAD.count("\n") + 1


def run(command):
    try:
        return subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=120)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(command, 124, "", "error: no end")


def line_of(span, path):
    """The line of our program that this span is on or, in a macro of the library, whose expansion it is in."""
    while span and span["file_name"] != path:
        span = (span["expansion"] or {}).get("span")
    return span["line_start"] if span else 0


def ask_rustc(bodies, tmp):
    """For each body `valid`, `wrong` or `other`."""
    text, first = program(bodies)
    path = f"{tmp}/r.rs"
    open(path, "w").write(text)
    r = run(["rustc", "--edition", "2024", "--emit=metadata", "--error-format=json", "-o", f"{tmp}/r.rmeta", path])
    said = ["valid"] * len(bodies)
    for line in r.stderr.splitlines():
        error = json.loads(line) if line.startswith("{") else {"level": ""}
        if error["level"] != "error" or not error["spans"]:
            continue
        code = (error["code"] or {}).get("code") or ""
        k = max(line_of(span, path) for span in error["spans"]) - first
        if 0 <= k < len(bodies) and said[k] != "other":
            said[k] = "wrong" if WITHOUT_CODE.match(error["message"]) or re.fullmatch("E0(38[124]|49[69]|50[0-9]|510|515|59[467]|71[36]|52[14]|373)", code) else "other"
    return said, r.returncode


def takes(cc, bodies, tmp):
    """Does derust compile these? And what does it say?"""
    path = f"{tmp}/d.rs"
    open(path, "w").write(program(bodies)[0])
    r = run([cc, "-j", "1", "--edition", "2024", path, "-o", f"{tmp}/d"])
    return r.returncode == 0, r.stderr.strip()[:300]


def one(work):
    """Makes and judges FNS fns. An error of types hides those of loans, so the ones with another error go first."""
    seed, cc, kind = work
    rng = random.Random(seed)
    maker = KINDS[kind](rng)
    bodies = [maker.fn() for _ in range(FNS)]
    count, found = collections.Counter(), []
    with tempfile.TemporaryDirectory(prefix="lend") as tmp:
        while bodies:
            said, code = ask_rustc(bodies, tmp)
            if "other" not in said:
                break
            count["other"] += said.count("other")
            bodies = [b for b, s in zip(bodies, said) if s != "other"]
        if bodies and code != 0 and "wrong" not in said:
            return seed, collections.Counter(other=len(bodies)), []
        valid = [b for b, s in zip(bodies, said) if s == "valid"]
        together = takes(cc, valid, tmp)[0]
        for body, s in zip(bodies, said):
            good, text = (True, "") if s == "valid" and together else takes(cc, [body], tmp)
            what = s if good == (s == "valid") else "MISSED" if good else "FALSE"
            count[what] += 1
            if what != s:
                found.append((what, body, text))
    return seed, count, found


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cc")
    p.add_argument("-n", type=int, default=4000)
    p.add_argument("-s", type=int, default=0)
    p.add_argument("-j", type=int, default=4)
    p.add_argument("--tmp")
    p.add_argument("--only", choices=list(KINDS), default="all")
    a = p.parse_args()
    borrowcheck.or_not_run()
    keep = a.tmp or tempfile.mkdtemp(prefix="lendfuzz")
    os.makedirs(keep, exist_ok=True)
    count = collections.Counter()
    with multiprocessing.Pool(a.j) as pool:
        for seed, some, found in pool.imap(one, [(a.s + k, a.cc, a.only) for k in range((a.n + FNS - 1) // FNS)]):
            count += some
            for k, (what, body, text) in enumerate(found):
                print(f"{what} {keep}/{seed}_{k}.rs: {body}", flush=True)
                with open(f"{keep}/{seed}_{k}.rs", "w") as f:
                    f.write(program([body])[0] + "// " + text.replace("\n", "\n// ") + "\n")
    print(dict(count))
    return 1 if count["FALSE"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
