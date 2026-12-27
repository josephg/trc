#!/usr/bin/env python3
"""opaquefuzz.py CC [-n N] [-s SEED] [-j JOBS] [--split] [-- OPTIONS]: programs with `impl Trait + ?Sized` behind Box, Rc,
Arc and references, which go through several fns, structs and lists. Whether such a pointer has a length or a vtable only the
body tells that defines the type. What a program prints must be what it prints with rustc; with --split once more as a library
with a `main` on top. `-n 1 -s SEED --keep DIR` makes one program again and leaves it there."""
import argparse
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import rustversion  # rustc of the version that we follow

HEAD = """#![allow(unused, dead_code)]
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::Arc;
struct Noisy(u8);
impl Debug for Noisy { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Noisy {}", self.0) } }
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0); } }
struct Held<P> { before: u8, pointer: P, behind: u16 }
fn show<T: Debug + ?Sized>(what: &str, x: &T) { println!("{what} {:?} {} {}", x, std::mem::size_of_val(x), std::mem::align_of_val(x)); }
"""
# The types behind, and how to make a Box of one.
KINDS = [
    ("str", '"text".into()'),
    ("[u16]", "vec![1u16, 2, 3].into()"),
    ("[Noisy]", "vec![Noisy(1), Noisy(2)].into()"),
    ("[String]", 'vec![String::from("a")].into()'),
    ("dyn Debug", "Box::new(Noisy(3))"),
    ("dyn Debug + Send + Sync", "Box::new((7u8, 8u64))"),
    ("u64", "Box::new(9u64)"),
    ("()", "Box::new(())"),
]
OWNERS = ["Box", "Rc", "Arc"]
BOUNDS = "Debug + ?Sized"


class Program:
    def __init__(self, seed):
        self.rng = random.Random(seed)
        self.items = []
        self.body = []
        self.count = 0

    def name(self, start):
        self.count += 1
        return f"{start}{self.count}"

    def pick(self, *what):
        return self.rng.choice(what)

    def origin(self, owner, kind, make):
        """A fn that gives such a pointer, and a call of it."""
        name = self.name("give")
        value = f"let x: {owner}<{kind}> = {'' if owner == 'Box' else owner + '::from('}{self.boxed(kind, make, owner)}{'' if owner == 'Box' else ')'}; x"
        result = f"{owner}<impl {BOUNDS}>"
        how = self.rng.randrange(7)
        if how == 6:
            return self.circle(owner, name, value)
        if how == 0:
            self.items.append(f"fn {name}() -> {result} {{ {value} }}")
            return f"{name}()"
        if how == 1:
            self.items.append(
                f"fn {name}(n: u8) -> {result} {{ if n > 0 {{ let y = {name}(n - 1); show(\"inside\", &*y); let z = &*y; show(\"again\", z); }} {value} }}"
            )
            return f"{name}({self.rng.randrange(3)})"
        if how == 2:
            self.items.append(
                f"trait T{name} {{ fn {name}(&self) -> {result}; }} impl T{name} for u8 {{ fn {name}(&self) -> {result} {{ {value} }} }}"
            )
            return f"5u8.{name}()"
        if how == 3:
            self.items.append(
                f"trait T{name} {{ fn {name}(&self) -> {result} {{ {value} }} }} impl T{name} for u8 {{}} fn by{name}<T: T{name}>(x: &T) -> {result} {{ x.{name}() }}"
            )
            return f"by{name}(&1u8)"
        if how == 4:
            self.items.append(f"struct S{name}; impl S{name} {{ fn {name}(&self) -> {result} {{ {value} }} }}")
            return f"S{name}.{name}()"
        self.items.append(f"fn {name}(yes: bool) -> Option<{result}> {{ {value.replace('; x', '; yes.then_some(x)')} }}")
        return f"{name}(true).unwrap()"

    def circle(self, owner, name, value):
        """Fns that call each other in a circle: each body needs to know what the result of the next one is."""
        length = self.rng.randrange(2, 5)
        generic, args = self.pick(("<A: Debug + Clone>", "a.clone()"), ("", ""))
        parameter = ", a: A" if generic else ""
        for i in range(length):
            if i > 0:
                kind, make = self.pick(*KINDS)
                start = "" if owner == "Box" else f"{owner}::from("
                value = f"let x: {owner}<{kind}> = {start}{self.boxed(kind, make, owner)}{')' if start else ''}; x"
            call = f"{name}n{(i + 1) % length}(n - 1{', ' + args if args else ''})"
            self.items.append(
                f"fn {name}n{i}{generic}(n: u8{parameter}) -> {owner}<impl {BOUNDS}{' + use<A>' if generic else ''}> "
                f"{{ if n > 0 {{ let y = {call}; show(\"next\", &*y); }} {value} }}"
            )
        return f"{name}n0({self.rng.randrange(6)}{', 7u8' if generic else ''})"

    def boxed(self, kind, make, owner):
        if owner == "Box":
            return make
        return f"{{ let b: Box<{kind}> = {make}; b }}"

    def passed(self, owner, value):
        """The same through another fn."""
        name = self.name("pass")
        result = f"{owner}<impl {BOUNDS}>"
        how = self.rng.randrange(6)
        if how == 0:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: {owner}<T>) -> {result} {{ x }}")
        elif how == 1:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: {owner}<T>) -> {result} {{ show(\"{name}\", &*x); let y = &*x; show(\"y\", y); x }}")
        elif how == 2:
            self.items.append(f"fn {name}(x: {owner}<impl {BOUNDS}>) -> {result} {{ let h = Held {{ before: 1, pointer: x, behind: 2 }}; h.pointer }}")
        elif how == 3:
            raw = f"{owner}::from_raw(p as *mut _)" if owner == "Box" else f"{owner}::from_raw(p)"
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: {owner}<T>) -> {result} {{ let p = {owner}::into_raw(x); unsafe {{ {raw} }} }}")
        elif how == 4:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: {owner}<T>) -> {result} {{ let f = |y: {owner}<T>| y; f(x) }}")
        else:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: {owner}<T>) -> {result} {{ let mut l = vec![x]; l.pop().unwrap() }}")
        return f"{name}({value})"

    def lent(self, value):
        """The reference `value` through a fn."""
        name = self.name("lend")
        how = self.rng.randrange(4)
        result = f"&(impl {BOUNDS} + use<'_, T>)"
        if how == 0:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: &T) -> {result} {{ x }}")
        elif how == 1:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: &T) -> {result} {{ show(\"{name}\", x); &*x }}")
        elif how == 2:
            self.items.append(f"trait T{name} {{ fn {name}(&self) -> &(impl {BOUNDS}); }} impl<T: {BOUNDS}> T{name} for T {{ fn {name}(&self) -> &(impl {BOUNDS}) {{ self }} }} fn by{name}<T: {BOUNDS}>(x: &T) -> {result} {{ x.{name}() }}")
            return f"by{name}({value})"
        else:
            self.items.append(f"fn {name}<T: {BOUNDS}>(x: &T) -> {result} {{ let p = x as *const T; let q = p as *const _; unsafe {{ &*q }} }}")
        return f"{name}({value})"

    def use(self, owner, x):
        """What is done with the pointer in variable `x`. Some of it uses it up."""
        how = self.rng.randrange(10)
        lent = f"&*{x}"
        for _ in range(self.rng.randrange(3)):
            lent = self.lent(lent)
        say = self.body.append
        if how == 0:
            say(f'show("{x}", {lent});')
        elif how == 1:
            say(f'let r = {lent}; let s = r; show("{x}", s); println!("{{:?}}", (r, 1u8, s));')
        elif how == 2:
            say(f'println!("{{:?}} {{}}", {x}, std::mem::size_of_val(&{x}));')
        elif how == 3:
            say(f'let h = Held {{ before: 3, pointer: {x}, behind: 4 }}; show("held", &*h.pointer); println!("{{}} {{}}", h.before, h.behind);')
        elif how == 4:
            say(f'let l = [{lent}, {lent}]; for y in l {{ show("list", y); }}')
        elif how == 5:
            say(f'let c = RefCell::new(Some({x})); let y = c.take().unwrap(); show("cell", &*y);')
        elif how == 6:
            say(f'let f = move || {{ show("moved", &*{x}); }}; f();')
        elif how == 7:
            say(f'let p = {lent} as *const _; let q = p as *const _; show("raw", unsafe {{ &*q }});')
        elif how == 8 and owner != "Box":
            say(f'let y = {x}.clone(); drop({x}); show("clone", &*y); println!("{{}}", {owner}::strong_count(&y));')
        elif how == 9:
            say(f'let y = std::hint::black_box({x}); match &y {{ z => show("match", &**z) }}')
        else:
            say(f'show("{x}", {lent});')

    def text(self):
        for _ in range(self.rng.randrange(1, 5)):
            owner = self.pick(*OWNERS)
            kind, make = self.pick(*KINDS)
            value = self.origin(owner, kind, make)
            for _ in range(self.rng.randrange(4)):
                value = self.passed(owner, value)
            x = self.name("x")
            self.body.append(f"let {x} = {value};")
            self.use(owner, x)
        lines = "\n".join(f"    {line}" for line in self.body)
        return HEAD + "\n".join(self.items) + "\nfn main() {\n" + lines + "\n}\n"


def run(command, folder, seconds=60):
    try:
        done = subprocess.run(command, cwd=folder, capture_output=True, timeout=seconds)
    except subprocess.TimeoutExpired:
        return None, b"", b"hangs"
    return done.returncode, done.stdout, done.stderr


def one(job):
    seed, args, folder = job
    name = f"o{seed}"
    text = Program(seed).text()
    with open(f"{folder}/{name}.rs", "w") as f:
        f.write(text)
    code, _, said = run([args.rustc, "-A", "warnings", "--edition", "2024", name + ".rs", "-o", name + ".theirs"], folder)
    if code != 0:
        return "rejected by rustc", said.decode()[:300] if args.keep else None
    want = run([f"./{name}.theirs"], folder, 20)[:2]
    outcomes = [([args.cc, "--edition", "2024", *args.options, name + ".rs", "-o", name + ".ours"], name + ".ours")]
    if args.split:
        with open(f"{folder}/l{seed}.rs", "w") as f:
            f.write(text.replace("\nfn main()", "\npub fn main()"))
        with open(f"{folder}/m{seed}.rs", "w") as f:
            f.write(f"fn main() {{ l{seed}::main() }}\n")
        code, _, said = run([args.cc, "--edition", "2024", *args.options, "--crate-type", "lib", f"l{seed}.rs", "-o", f"libl{seed}.rlib"], folder)
        if code != 0:
            return "BAD", f"seed {seed}: library: {code} {said.decode(errors='replace')[:300]}"
        outcomes.append(([args.cc, "--edition", "2024", *args.options, f"m{seed}.rs", "--extern", f"l{seed}=libl{seed}.rlib", "-o", name + ".split"], name + ".split"))
    for command, program in outcomes:
        code, _, said = run(command, folder)
        if code != 0:
            return "BAD", f"seed {seed}: {program}: exit {code}: {said.decode(errors='replace')[:300]}"
        got = run([f"./{program}"], folder, 20)
        if got[:2] != want:
            return "BAD", f"seed {seed}: {program}: ends with {got[0]}, not {want[0]}, or prints something else"
    for file in (name + ".theirs", name + ".ours", name + ".split", f"l{seed}.rs", f"m{seed}.rs", f"libl{seed}.rlib"):
        if not args.keep and os.path.exists(f"{folder}/{file}"):
            os.unlink(f"{folder}/{file}")
    return "same", None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cc")
    parser.add_argument("-n", type=int, default=200)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--split", action="store_true")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--keep", default="")
    known, options = (sys.argv[1:], []) if "--" not in sys.argv else (sys.argv[1 : sys.argv.index("--")], sys.argv[sys.argv.index("--") + 1 :])
    args = parser.parse_args(known)
    args.options = options
    args.cc = os.path.abspath(args.cc)
    counts = {}
    with tempfile.TemporaryDirectory() as scratch:
        folder = os.path.abspath(args.keep) if args.keep else scratch
        os.makedirs(folder, exist_ok=True)
        with ThreadPoolExecutor(args.j) as pool:
            for kind, text in pool.map(one, [(seed, args, folder) for seed in range(args.s, args.s + args.n)]):
                counts[kind] = counts.get(kind, 0) + 1
                if text:
                    print(kind, text, flush=True)
    print(", ".join(f"{n} {kind}" for kind, n in counts.items()))
    sys.exit("BAD" in counts or "same" not in counts)


main()
