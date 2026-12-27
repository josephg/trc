#!/usr/bin/env python3
"""capfuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--tmp DIR] [--keep] [-v] [-t TARGET]
What closures and `async` blocks capture of references to types that may have no size. Each program has some generic fns with
`T: ?Sized`, as fns, as methods that a trait gives (`T` is `Self`) and with an associated type for `T`. Each takes references to
`T` in some shape (alone, `&mut`, in tuples, structs, arrays, options, behind another reference, in a box), and makes a closure,
an iterator or a future that uses them, which it calls or gives back: as `impl Trait`, in a box, in a struct. `main` calls them
with sized types, `str`, slices, `dyn` and structs that end in these, writes over the stack, and only then uses what it got. Some values say when they are dropped.

Fns that rustc rejects are taken out. What is left runs with rustc and with COMPILER, and must say the same."""
import argparse
import collections
import concurrent.futures
import os
import random
import re
import subprocess
import sys

import rustversion

HEAD = """\
#![allow(warnings)]
use std::{future::Future, mem::size_of_val, pin::Pin, rc::Rc, task::{Context, Poll, Waker}};
pub trait Say { fn say(&self) -> u64; fn poke(&mut self, n: u64); }
impl Say for u8 { fn say(&self) -> u64 { *self as u64 + 100 } fn poke(&mut self, n: u64) { *self = self.wrapping_add(n as u8); } }
impl Say for u32 { fn say(&self) -> u64 { *self as u64 + 200 } fn poke(&mut self, n: u64) { *self = self.wrapping_mul(3).wrapping_add(n as u32); } }
impl Say for (u8, u64) { fn say(&self) -> u64 { self.0 as u64 ^ self.1 << 3 } fn poke(&mut self, n: u64) { self.0 ^= n as u8; self.1 = self.1.wrapping_add(n) & 0xffff; } }
pub struct D(u8);
impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
impl Say for D { fn say(&self) -> u64 { self.0 as u64 + 300 } fn poke(&mut self, n: u64) { self.0 = self.0.wrapping_add(n as u8); } }
impl Say for () { fn say(&self) -> u64 { 77 } fn poke(&mut self, _: u64) {} }
impl Say for String { fn say(&self) -> u64 { self[..].say() } fn poke(&mut self, n: u64) { self.push((n % 26) as u8 as char); } }
impl Say for str { fn say(&self) -> u64 { self.as_bytes().say() } fn poke(&mut self, n: u64) { if n % 2 == 0 { self.make_ascii_uppercase() } else { self.make_ascii_lowercase() } } }
impl<X: Say> Say for [X] { fn say(&self) -> u64 { self.iter().fold(self.len() as u64, |n, x| n.wrapping_mul(31).wrapping_add(x.say()) & 0xffff_ffff) } fn poke(&mut self, n: u64) { let l = self.len(); if l > 0 { self[n as usize % l].poke(n); } } }
impl<X: Say, const N: usize> Say for [X; N] { fn say(&self) -> u64 { self[..].say() } fn poke(&mut self, n: u64) { self[..].poke(n) } }
#[derive(Debug)] pub struct S<X: ?Sized> { hd: u8, tl: X }
impl<X: ?Sized + Say> Say for S<X> { fn say(&self) -> u64 { self.tl.say() + self.hd as u64 } fn poke(&mut self, n: u64) { self.hd = self.hd.wrapping_add(1); self.tl.poke(n) } }
pub struct Q<'a, X: ?Sized> { n: u64, r: &'a X, o: Option<&'a X>, l: [&'a X; 2] }
pub struct M<'a, X: ?Sized> { n: u64, w: &'a mut X, r: &'a X }
pub struct V1<'a, X: ?Sized> { f: &'a X, n: u64 }
pub struct V2<'a, X: ?Sized> { f: &'a mut X, n: u64 }
pub struct H<F>(u8, F);
pub trait Has { type Out: ?Sized + Say; }
fn help<X: ?Sized + Say>(x: &X) -> u64 { x.say() ^ size_of_val(x) as u64 }
fn change<X: ?Sized + Say>(x: &mut X, n: u64) -> u64 { x.poke(n); x.say() }
fn same<X: ?Sized>(x: &X) -> &X { x }
struct Y(u8);
impl Future for Y { type Output = (); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> { if self.0 == 0 { return Poll::Ready(()); } self.0 -= 1; Poll::Pending } }
fn run<F: Future>(f: F) -> F::Output { let mut f = Box::pin(f); clobber(9); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return x; } clobber(3); } }
#[inline(never)] fn clobber(n: usize) -> usize { let a = [n.wrapping_mul(0x0101_0101_0101u64 as usize); 300]; std::hint::black_box(&a).iter().fold(0, |x, y| x ^ y) }
"""

# The type, a value of a type with a size that a reference to can become one to it, and whether it is `str`, which is in no struct.
TYPES = [
    ("u8", "{n}u8", False), ("u32", "{n}u32", False), ("(u8, u64)", "({n}u8, {n}u64)", False), ("()", "()", False),
    ("String", 'String::from("s{n}")', False), ("[u32; 3]", "[{n}u32, 1, 2]", False), ("S<u32>", "S {{ hd: 1, tl: {n}u32 }}", False),
    ("D", "D({n})", False),
    ("str", 'String::from("abc{n}")', True), ("[u8]", "[{n}u8, 2, 3]", False), ("[u32]", "[{n}u32, 5]", False),
    ("[String]", '[String::from("x{n}")]', False), ("dyn Say", "{n}u32", False), ("dyn Say", "({n}u8, 7u64)", False),
    ("S<[u32]>", "S {{ hd: 3, tl: [{n}u32, 1] }}", False), ("S<dyn Say>", "S {{ hd: 3, tl: {n}u8 }}", False),
    ("[D]", "[D({n}), D(20)]", False), ("dyn Say", "D({n})", False), ("S<dyn Say>", "S {{ hd: 1, tl: D({n}) }}", False),
]
SIZED = 8


class Shape:
    """A parameter: its type, where it holds `&T` and `&mut T` and numbers, and how `main` makes it of the values `v0 ..`."""

    def __init__(self, ty, refs, muts, numbers, make, changes=False):
        self.ty, self.refs, self.muts, self.numbers, self.make, self.changes = ty, refs, muts, numbers, make, changes


SHAPES = [
    Shape("&'a T", ["P"], [], [], "{r}"),
    Shape("&'a mut T", [], ["P"], [], "{m}"),
    Shape("(u8, &'a T, &'a T)", ["P.1", "P.2"], [], ["P.0"], "({n}, {r}, {r})"),
    Shape("(&'a T, String)", ["P.0"], [], ["P.1.len()"], '({r}, "ab".into())'),
    Shape("Q<'a, T>", ["P.r", "P.l[1]", "P.o.unwrap()"], [], ["P.n"], "Q {{ n: {n}, r: {r}, o: Some({r}), l: [{r}, {r}] }}", True),
    Shape("&'a Q<'a, T>", ["P.r", "P.l[1]", "P.o.unwrap()"], [], ["P.n"], "&Q {{ n: {n}, r: {r}, o: Some({r}), l: [{r}, {r}] }}"),
    Shape("&'a mut Q<'a, T>", ["P.r", "P.l[0]"], [], ["P.n"], "&mut Q {{ n: {n}, r: {r}, o: Some({r}), l: [{r}, {r}] }}", True),
    Shape("M<'a, T>", ["P.r"], ["P.w"], ["P.n"], "M {{ n: {n}, w: {m}, r: {r} }}", True),
    Shape("[&'a T; 2]", ["P[0]", "P[1]"], [], ["P.len()"], "[{r}, {r}]"),
    Shape("&'a &'a T", ["*P", "&**P"], [], [], "&{r}"),
    Shape("Option<&'a T>", ["P.unwrap()"], [], [], "Some({r})"),
    Shape("Vec<&'a T>", ["P[0]", "P[1]"], [], ["P.len()"], "vec![{r}, {r}]"),
    Shape("Box<T>", ["&*P"], ["&mut *P"], [], "{b}"),
    Shape("Rc<T>", ["&*P"], [], [], "{c}"),
    Shape("(u8, Box<T>)", ["&*P.1"], ["&mut *P.1"], ["P.0"], "({n}, {b})"),
    Shape("&'a S<T>", ["&P.tl"], [], ["P.hd"], "{s}"),
    Shape("&'a mut S<T>", ["&P.tl"], ["&mut P.tl"], ["P.hd"], "{sm}", True),
    Shape("&'a (u8, T)", ["&P.1"], [], ["P.0"], "{t}"),
]
READS = [
    "R.say()", "(*R).say()", "help(R)", "help(&*R)", "{ let x = R; x.say() }", "{ let x = &R; x.say() }", "size_of_val(R) as u64",
    "{ let x = &*R; help(x) }", "match R { x => x.say() }", "same(R).say()", "{ let x = same(R); help(x) + x.say() }",
    "{ let x = Some(R); x.map_or(0, |x| x.say()) }", "{ let x = (R, 1u8); x.0.say() + x.1 as u64 }", "(|| R.say())()",
    "{ let f = move || R.say(); f() ^ f() }", "[R, R].iter().map(|x| x.say()).sum::<u64>()", "T::say(R)", "<T as Say>::say(&*R)",
    "{ let x: &T = R; x.say() }", "{ let x: &T = &*R; help(x) }", "{ let x: &T; x = R; x.say() }", "{ let x: (&T, u8) = (R, 2); x.0.say() }",
    "V1 { f: R, n: 1 }.f.say()", "{ let x = V1::<T> { f: R, n: k }; help(x.f) + x.n }", "{ let V1 { f, n } = V1 { f: R, n: 2 }; f.say() ^ n }",
    "{ let g = || R; g().say() }", "{ let g = || -> &T { R }; help(g()) }", "{ let g = || { let x: &T = R; x.say() }; g() + g() }",
    "{ let g = |x: &T| x.say() ^ R.say(); g(R) }", "match (R, k) { (x, 1) => x.say(), (x, n) => help(x) ^ n }", "match R { x if x.say() > 3 => help(x), x => x.say() }",
    "{ let x: Option<&T> = Some(R); if let Some(x) = x { x.say() } else { 0 } }", "{ let x: [&T; 1] = [R]; x[0].say() }", "(if k == 1 { R } else { same(R) }).say()",
    "{ let x: &T = R; size_of_val(x) as u64 }", "{ let x: &T = R; LEN(x) }", "LEN(R)", "{ let x = &*R; LEN(x) }", "{ let x = V1 { f: R, n: 1 }; LEN(x.f) }",
    "match R { x => LEN(x) }", "{ let g = || { let x: &T = R; LEN(x) }; g() }", "{ let x: (&T, u8) = (R, 2); LEN(x.0) }",
    "{ let x: &&T = &R; x.say() }", "{ let ref x = *R; x.say() }", "{ let x: Box<&T> = Box::new(R); x.say() }", "{ let mut x: &T = same(R); x = R; x.say() }",
]
WRITES = [
    "{ W.poke(k); W.say() }", "change(W, 2)", "change(&mut *W, k)", "{ let x = &mut *W; x.poke(3); x.say() }", "W.say()", "help(W)", "help(&*W)",
    "{ (*W).poke(1); size_of_val(W) as u64 }", "{ let mut f = || W.poke(5); f(); f(); W.say() }", "{ let x = &*W; x.say() + help(x) }", "T::say(W)",
    "{ let mut f = |n| { W.poke(n); W.say() }; f(1) ^ f(k) }",
    "{ let x: &mut T = W; x.poke(1); x.say() }", "{ let x: &mut T = &mut *W; change(x, k) }", "{ let x: &T = W; help(x) }",
    "{ let x = V2 { f: &mut *W, n: k }; x.f.poke(x.n); x.f.say() }", "{ let x: V2<T> = V2 { f: W, n: k }; change(x.f, 2) }",
    "{ let x: &mut T = W; LEN(x) }", "LEN(W)", "{ let x: &T = W; LEN(x) }",
    "{ let mut g = || { let x: &mut T = W; x.poke(2); x.say() }; g() ^ g() }", "match &mut *W { x => { x.poke(1); x.say() } }", "{ let ref mut x = *W; x.poke(6); x.say() }",
]
AWAITS = ["{ let x = R; Y(1).await; x.say() }", "{ Y(1).await; R.say() }", "later(R).await", "{ let x: &T = R; Y(1).await; x.say() }", "{ let x = V1 { f: R, n: 1 }; Y(1).await; x.f.say() }", "async { let x: &T = R; Y(1).await; help(x) }.await", "async { Y(1).await; R.say() }.await", "{ let x = &R; Y(2).await; help(*x) }"]
AWAITS_MUT = ["{ let x = &mut *W; Y(1).await; x.poke(4); x.say() }", "{ let x: &mut T = W; Y(1).await; x.poke(1); x.say() }", "{ W.poke(1); Y(1).await; W.poke(2); W.say() }", "async { Y(1).await; W.poke(k); W.say() }.await"]
LATER = "async fn later<X: ?Sized + Say>(x: &X) -> u64 { let n = x.say(); Y(1).await; n ^ x.say() }\n"


class Case:
    """One fn: its text, on one line, and the calls of it."""

    def __init__(self, rng, number):
        self.rng, self.name = rng, f"f{number}"
        self.shapes = [rng.choice(SHAPES) for _ in range(rng.choice((1, 1, 2, 3)))]
        self.names = ["pa", "pb", "pc"][: len(self.shapes)]
        self.form = rng.choice(("fn", "fn", "trait", "assoc", "plain", "plain", "plain"))
        if self.form == "trait":
            self.shapes[0] = rng.choice(SHAPES[:2])
        self.asy = rng.random() < 0.25
        self.types = rng.sample(TYPES[:SIZED], 1) + rng.sample(TYPES[SIZED:], 2)
        if self.form == "plain":
            self.types = rng.sample(self.types, 1)
        self.locals = ""
        self.places()
        self.text = self.build()

    def places(self):
        """The places of all parameters, and of some variables that hold them again."""
        r = self.rng
        self.refs, self.muts, self.numbers, self.changed = [], [], ["k"], []
        for name, shape in zip(self.names, self.shapes):
            use = lambda places: [p.replace("P", name) for p in places]
            self.refs += use(shape.refs)
            self.muts += use(shape.muts)
            self.numbers += use(shape.numbers)
            if shape.changes:
                self.changed += use(p for p in shape.numbers if "(" not in p)
        if self.refs and r.random() < 0.3:
            self.locals += f"let mut la = {r.choice(self.refs)}; "
            self.refs += ["la"] * 2
        if self.refs and r.random() < 0.2:
            self.locals += f"let lb = (1u8, {r.choice(self.refs)}); "
            self.refs += ["lb.1"] * 2

    @staticmethod
    def put(template, letter, place):
        return re.sub(rf"\b{letter}\b", lambda _: f"({place})" if place[0] in "&*" else place, template)

    def value(self, later=False):
        r = self.rng
        if self.muts and (not self.refs or r.random() < 0.5):
            return self.put(r.choice(AWAITS_MUT if later and r.random() < 0.5 else WRITES), "W", r.choice(self.muts))
        if self.refs and r.random() < 0.9:
            return self.put(r.choice(AWAITS if later and r.random() < 0.5 else READS), "R", r.choice(self.refs))
        return f"{r.choice(self.numbers)} as u64"

    def body(self, later=False):
        r, parts = self.rng, []
        for _ in range(r.choice((0, 0, 1, 2))):
            kind = r.randrange(7)
            if kind == 0:
                parts.append(f"if k % 2 == 0 {{ n ^= {self.value(later)}; }} ")
            elif kind == 1 and self.changed:
                parts.append(f"{r.choice(self.changed)} += 1; ")
            elif kind == 2:
                parts.append(f"if k > 1 {{ return n.wrapping_add({self.value(later)}); }} ")
            elif kind == 3 and self.refs and "la" in self.refs:
                parts.append(f"la = {r.choice(self.refs)}; ")
            elif kind == 5 and self.refs:
                parts.append(f"if k > 1 {{ let x: &T = {r.choice(self.refs)}; return x.say(); }} ")
            elif kind == 4:
                parts.append(f"for i in 0..2 {{ n = n.wrapping_mul(5).wrapping_add({self.value(later)}); }} ")
            else:
                parts.append(f"n = n.wrapping_mul(7) ^ {self.value(later)}; ")
        return "{ let mut n = 0u64; " + "".join(parts) + f"n.wrapping_mul(3).wrapping_add({self.value(later)}) }}"

    def maker(self):
        """(the type that comes back without `use<..>`, whether that is an opaque one, the value, how `main` uses it)"""
        r = self.rng
        move = r.choice(("", "", "move "))
        if self.asy:
            if r.random() < 0.3:
                value = f"{{ let mut f = async {move}|k: u64| {self.body(True)}; async move {{ f(1).await ^ f(2).await }} }}"
            else:
                value = f"async {move}{{ let k = 2u64; let r: u64 = {self.body(True)}; r }}"
            if r.random() < 0.25:
                return "Pin<Box<dyn Future<Output = u64> + 'a>>", False, f"Box::pin({value})", "run(x)"
            return "impl Future<Output = u64>", True, value, "run(x)"
        closure = f"{move}|k: u64| {self.body()}"
        if r.random() < 0.2:
            closure = f"{move}|k: u64| {{ let mut g = {r.choice(('', 'move '))}|k: u64| {self.body()}; g(k) ^ g(3) }}"
        way = r.randrange(9)
        if way < 3:
            kind = ("Fn", "FnMut", "FnOnce")[way]
            return f"impl {kind}(u64) -> u64", True, closure, "x(1)" if kind == "FnOnce" else "x(1) ^ x(2) << 1"
        if way == 3:
            return "Box<dyn FnMut(u64) -> u64 + 'a>", False, f"Box::new({closure})", "x(1) ^ x(2) << 1"
        if way == 4:
            return "H<impl FnMut(u64) -> u64>", True, f"H(3, {closure})", "x.1(1) ^ x.1(x.0 as u64)"
        if way == 5:
            return "impl Iterator<Item = u64>", True, f"(0..3u64).map({closure})", "x.fold(0, |a, b| a * 3 ^ b)"
        if way == 6:
            closure = f"{move}|k: u64| if k < 3 {{ Some({self.body()}) }} else {{ None }}"
            return "impl Iterator<Item = u64>", True, f"(0..9u64).map_while({closure})", "x.fold(0, |a, b| a * 3 ^ b)"
        if way == 7:
            return "impl Iterator<Item = u64>", True, f"(0..2u64).flat_map({move}|j: u64| (0..2u64).map(move |i| i ^ j)).map({closure})", "x.fold(0, |a, b| a * 3 ^ b)"
        return "u64", False, f"{{ let mut f = {closure}; f(1) ^ f(2) << 1 }}", "x"

    def length(self, text):
        """`LEN(x)`: the length alone, by the method that the type has if it is known."""
        direct = self.form == "plain" and self.types[0][0] in ("str", "[u8]", "[u32]", "[String]", "[D]")
        return re.sub(r"\bLEN\(([^()]*(?:\([^()]*\))?[^()]*)\)", r"(\1).len() as u64" if direct else r"size_of_val(\1) as u64", text)

    def build(self):
        ty, opaque, value, self.use = self.maker()
        value = self.length(value)
        params = ", ".join(f"mut {n}: {s.ty}" for n, s in zip(self.names, self.shapes))
        body = f"{{ {self.locals}let k = 1u64; {value} }}"
        catch = lambda what: " + use<" + what + ">" if opaque and not ty.startswith("H<") else ""
        late = lambda what: ty.replace("u64>", "u64" + (" + use<" + what + ">" if opaque else "") + ">") if ty.startswith("H<") else ty + catch(what)
        if self.form == "trait":
            first = {"&'a T": "&'a self", "&'a mut T": "&'a mut self"}[self.shapes[0].ty]
            params = ", ".join([first] + params.split(", mut p")[1:]).replace(", b:", ", mut pb:").replace(", c:", ", mut pc:")
            text = f"fn {self.name}<'a>({params}) -> {ty} {body}"
            text = re.sub(r"\bpa\b", "self", re.sub(r"\bT\b", "Self", text))
            return f"trait T{self.name}: Say {{ {text} }} impl<X: ?Sized + Say> T{self.name} for X {{}}"
        if self.form == "assoc":
            text = f"fn {self.name}<'a, X: Has>({params}) -> {late(chr(39) + 'a, X')} {body}"
            return re.sub(r"\bT\b", "X::Out", text).replace("X::Out::say", "<X::Out as Say>::say")
        if self.form == "plain":
            text = f"fn {self.name}<'a>({params}) -> {late(chr(39) + 'a')} {body}"
            return re.sub(r"\bT\b", self.types[0][0], text).replace(f"{self.types[0][0]}::say", f"<{self.types[0][0]} as Say>::say")
        return f"fn {self.name}<'a, T: ?Sized + Say + 'a>({params}) -> {late(chr(39) + 'a, T')} {body}"

    def calls(self):
        """The code of `main` for this fn, a block for each type."""
        lines, r = [], self.rng
        for index, (ty, value, is_str) in enumerate(self.types):
            before, after, args, count = [], [], [], 0

            def fresh(template, of):
                nonlocal count
                count += 1
                before.append(f"let mut v{count}{of} = {template.format(v=value.format(n=r.randrange(9)))};")
                return f"v{count}"

            for shape in self.shapes:
                want, make = shape.ty, shape.make
                in_struct = "S<T>" in want
                if is_str and in_struct or "(u8, T)" in want and TYPES.index((ty, value, is_str)) >= SIZED:
                    break
                while "{r}" in make:
                    v = fresh("{v}", "")
                    before.append(f"let r{v}: &{ty} = &{v};")
                    make = make.replace("{r}", "r" + v, 1)
                if "{m}" in make:
                    v = fresh("{v}", "")
                    make = make.replace("{m}", "&mut " + v)
                    after.append(v)
                new = "Box::<str>::from(&*{v})" if is_str else "Box::new({v})"
                if "{b}" in make:
                    make = make.replace("{b}", fresh(new, f": Box<{ty}>"))
                if "{c}" in make:
                    make = make.replace("{c}", fresh(new.replace("Box", "Rc"), f": Rc<{ty}>"))
                if "{s" in make:
                    v = fresh("S {{ hd: 2, tl: {v} }}", "")
                    make = make.replace("{sm}", "&mut " + v).replace("{s}", "&" + v)
                    after.append(v)
                if "{t}" in make:
                    make = make.replace("{t}", "&" + fresh("(4u8, {v})", ""))
                args.append(make.replace("{n}", str(r.randrange(9))).replace("{{", "{").replace("}}", "}"))
            else:
                call = {"fn": f"{self.name}::<{ty}>", "plain": self.name, "assoc": f"{self.name}::<K{index}{self.name}>", "trait": f"<{ty} as T{self.name}>::{self.name}"}[self.form]
                say = " ".join(f"print!(\"{{}} \", {v}.say());" for v in after)
                lines.append(f"{{ {' '.join(before)} match {call}({', '.join(args)}) {{ mut x => {{ clobber({r.randrange(99)}); println!(\"{self.name} {{}}\", {self.use}); }} }} {say} println!(); }}")
        return " ".join(lines)

    def kinds(self):
        if self.form != "assoc":
            return ""
        return " ".join(f"struct K{i}{self.name}; impl Has for K{i}{self.name} {{ type Out = {t[0]}; }}" for i, t in enumerate(self.types))


def program(cases):
    """The text, and the case that each line belongs to."""
    lines = (HEAD + LATER).split("\n")
    owner = {}
    for c in cases:
        lines.append(f"{c.kinds()} {c.text}")
        owner[len(lines)] = c
    lines.append("fn main() {")
    for c in cases:
        lines.append(f"    {c.call_text}")
        owner[len(lines)] = c
    return "\n".join(lines + ["}", ""]), owner


def execute(command, limit=20):
    script = f'ulimit -t {limit}; exec "$@"'
    r = subprocess.run(["bash", "-c", script, "sh", *command], capture_output=True, stdin=subprocess.DEVNULL, timeout=300)
    return r.returncode, r.stdout.decode(errors="replace"), r.stderr.decode(errors="replace")


def accepted(args, cases, base, edition):
    """The program without the cases that rustc does not take, or None. rustc tells of errors in stages, so this takes some rounds."""
    for _ in range(8):
        text, owner = program(cases)
        with open(base + ".rs", "w") as f:
            f.write(text)
        code, _, said = execute(["rustc", *args.targeted, "--edition", edition, "-C", "debuginfo=0", base + ".rs", "-o", base + ".ref"], 60)
        if code == 0:
            return cases
        wrong = {id(owner[int(n)]) for n in re.findall(r"^ *--> .*\.rs:(\d+):\d+$", said, re.M) if int(n) in owner}
        if not wrong:
            raise SystemExit(f"capfuzz.py: an error of rustc outside the fns of {base}.rs: {said[:600]}")
        cases = [c for c in cases if id(c) not in wrong]
        if not cases:
            return None
    return None


def behaviour(args, file):
    code, out, said = execute((["wasmtime", "run"] if args.targeted and "wasm" in args.t else []) + [file])
    return code in (-9, -24) and "endless" or code, out


def one(args, seed):
    rng = random.Random(seed)
    base = os.path.join(args.tmp, f"cap{seed}")
    edition = rng.choice(("2021", "2024"))
    cases = [Case(rng, i) for i in range(16)]
    for c in cases:
        c.call_text = c.calls()
    cases = accepted(args, [c for c in cases if c.call_text], base, edition)
    if cases is None:
        return seed, "rejected", 0, ""
    code, _, said = execute([args.cc, *args.targeted, "--edition", edition, base + ".rs", "-o", base + ".out"])
    if code != 0:
        return seed, "COMPILE", len(cases), said[:300]
    want, got = behaviour(args, base + ".ref"), behaviour(args, base + ".out")
    if want == got:
        if not args.keep:
            for end in (".rs", ".ref", ".out"):
                os.remove(base + end)
        return seed, "ok", len(cases), ""
    lines = [x for x in zip(want[1].split("\n") + ["(end)"], got[1].split("\n") + ["(end)"]) if x[0] != x[1]][:3]
    return seed, "DIFF", len(cases), f"exit {want[0]} and {got[0]}: {lines}"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--cc", required=True)
    p.add_argument("-n", type=int, default=50)
    p.add_argument("-s", type=int, default=0)
    p.add_argument("-j", type=int, default=3)
    p.add_argument("-t", default="")
    p.add_argument("--tmp", default="/tmp/capfuzz")
    p.add_argument("--keep", action="store_true")
    p.add_argument("-v", action="store_true")
    args = p.parse_args()
    args.targeted = ["--target", args.t] if args.t else []
    os.makedirs(args.tmp, exist_ok=True)
    subprocess.run([args.cc, "--make-std", *([args.t] if args.t else [])], capture_output=True)
    total, fns = collections.Counter(), 0
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        for seed, result, count, why in pool.map(lambda s: one(args, s), range(args.s, args.s + args.n)):
            total[result] += 1
            fns += count
            if result not in ("ok", "rejected") or args.v:
                print(f"{seed}: {result} {why}", flush=True)
    print(f"{fns} fns that rustc takes")
    print(dict(total))
    sys.exit(any(kind not in ("ok", "rejected") for kind in total) or not total["ok"])


if __name__ == "__main__":
    main()
